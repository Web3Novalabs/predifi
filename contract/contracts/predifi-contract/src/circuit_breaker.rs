//! # Smart contract circuit breaker for emergency pauses (Issue #2319)
//!
//! Provides an emergency circuit breaker that halts all state-mutating market
//! operations (predictions, pool creation, claims, and transfers) either when
//! manually activated by an Admin/Operator or automatically when transaction
//! volume or frequency exceeds configured anomaly thresholds within a rolling
//! window.
//!
//! Resuming operations after a circuit breaker trip requires multi-signature
//! approval from distinct Admin addresses (default threshold: 2), preventing a
//! single compromised key from prematurely reopening the protocol.

use soroban_sdk::{contractimpl, contracttype, Address, Env, String, Symbol, Vec};

use crate::{
    ContractPausedAlertEvent, DataKey, ExtKey, PredifiContract, PredifiContractArgs,
    PredifiContractClient, PredifiError, UnpauseEvent,
};

/// Default sliding anomaly detection window in seconds (5 minutes).
pub const DEFAULT_CB_WINDOW_SECS: u64 = 300;
/// Default number of distinct Admin approvals required to resume operations.
pub const DEFAULT_CB_RESUME_THRESHOLD: u32 = 2;
/// Maximum permitted multi-sig resume threshold.
pub const MAX_CB_RESUME_THRESHOLD: u32 = 10;
/// Maximum byte length of a circuit breaker activation reason.
pub const MAX_CB_REASON_LEN: u32 = 256;

/// Threshold and multi-sig configuration for the emergency circuit breaker.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CircuitBreakerConfig {
    /// Duration (in seconds) of the anomaly monitoring window.
    pub window_seconds: u64,
    /// Maximum cumulative volume allowed in a single window (`0` = disabled).
    pub max_volume_per_window: i128,
    /// Maximum number of transactions allowed in a single window (`0` = disabled).
    pub max_tx_per_window: u32,
    /// Distinct Admin approvals required by `resume_operations` to reopen.
    pub resume_threshold: u32,
}

/// Internal tracking state for the current anomaly monitoring window.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnomalyWindow {
    pub window_start: u64,
    pub volume: i128,
    pub tx_count: u32,
}

/// Persisted state of the circuit breaker trip.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CircuitBreakerState {
    pub active: bool,
    pub reason: String,
    pub activated_at: u64,
    pub activated_by: Option<Address>,
}

/// Public snapshot of circuit breaker status and current anomaly metrics.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CircuitBreakerStatus {
    pub active: bool,
    pub reason: String,
    pub activated_at: u64,
    pub activated_by: Option<Address>,
    pub window_start: u64,
    pub window_volume: i128,
    pub window_tx_count: u32,
    pub resume_approvals: Vec<Address>,
}

impl PredifiContract {
    fn load_cb_config(env: &Env) -> CircuitBreakerConfig {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::CircuitBreakerConfig))
            .unwrap_or(CircuitBreakerConfig {
                window_seconds: DEFAULT_CB_WINDOW_SECS,
                max_volume_per_window: 0,
                max_tx_per_window: 0,
                resume_threshold: DEFAULT_CB_RESUME_THRESHOLD,
            })
    }

    fn load_cb_state(env: &Env) -> CircuitBreakerState {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::CircuitBreakerState))
            .unwrap_or(CircuitBreakerState {
                active: false,
                reason: String::from_str(env, ""),
                activated_at: 0,
                activated_by: None,
            })
    }

    fn load_cb_window(env: &Env) -> AnomalyWindow {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::CircuitBreakerWindow))
            .unwrap_or(AnomalyWindow {
                window_start: 0,
                volume: 0,
                tx_count: 0,
            })
    }

    /// Returns `true` when the emergency circuit breaker is currently tripped.
    ///
    /// Used by `admin::unpause` to prevent a single admin from bypassing the
    /// multi-sig `resume_operations` flow while a circuit breaker pause is active.
    pub(crate) fn is_circuit_breaker_active(env: &Env) -> bool {
        Self::load_cb_state(env).active
    }

    fn trip_circuit_breaker(env: &Env, caller: Option<Address>, reason: String) {
        let now = env.ledger().timestamp();

        env.storage().instance().set(&DataKey::Paused, &true);
        Self::extend_instance(env);

        let state = CircuitBreakerState {
            active: true,
            reason: reason.clone(),
            activated_at: now,
            activated_by: caller.clone(),
        };
        let state_key = DataKey::Ext(ExtKey::CircuitBreakerState);
        env.storage().persistent().set(&state_key, &state);
        Self::extend_persistent(env, &state_key);

        // Clear any leftover resume approvals from a prior incident.
        env.storage()
            .persistent()
            .remove(&DataKey::Ext(ExtKey::CircuitBreakerResumeApprovers));

        if let Some(ref actor) = caller {
            ContractPausedAlertEvent {
                admin: actor.clone(),
                timestamp: now,
            }
            .publish(env);
        }

        env.events()
            .publish((Symbol::new(env, "cb_activated"),), (caller, reason, now));
    }
}

#[contractimpl]
impl PredifiContract {
    /// Configure anomaly detection thresholds and multi-sig resume quorum (Admin only).
    ///
    /// # Errors
    /// - `Unauthorized` if `admin` lacks the Admin role (role 0).
    /// - `InvalidData` if `window_seconds == 0`, `max_volume_per_window < 0`,
    ///   or `resume_threshold` is outside `1..=MAX_CB_RESUME_THRESHOLD`.
    pub fn configure_circuit_breaker(
        env: Env,
        admin: Address,
        window_seconds: u64,
        max_volume_per_window: i128,
        max_tx_per_window: u32,
        resume_threshold: u32,
    ) -> Result<(), PredifiError> {
        admin.require_auth();
        Self::require_admin_role(&env, &admin, "config_cb")?;

        if window_seconds == 0
            || max_volume_per_window < 0
            || resume_threshold == 0
            || resume_threshold > MAX_CB_RESUME_THRESHOLD
        {
            return Err(PredifiError::InvalidData);
        }

        let cfg = CircuitBreakerConfig {
            window_seconds,
            max_volume_per_window,
            max_tx_per_window,
            resume_threshold,
        };
        let key = DataKey::Ext(ExtKey::CircuitBreakerConfig);
        env.storage().persistent().set(&key, &cfg);
        Self::extend_persistent(&env, &key);

        env.events().publish(
            (Symbol::new(&env, "cb_configured"),),
            (
                window_seconds,
                max_volume_per_window,
                max_tx_per_window,
                resume_threshold,
            ),
        );
        Ok(())
    }

    /// Manually activate the emergency circuit breaker, immediately halting all
    /// predictions, pool operations, and token transfers guarded by `require_not_paused`.
    ///
    /// Callable by any Admin (role 0) or Operator (role 1).
    ///
    /// # Errors
    /// - `Unauthorized` if `caller` lacks Admin or Operator privileges.
    /// - `InvalidData` if `reason` is empty or exceeds `MAX_CB_REASON_LEN`.
    /// - `ContractPaused` if the circuit breaker is already active.
    pub fn activate_circuit_breaker(
        env: Env,
        caller: Address,
        reason: String,
    ) -> Result<(), PredifiError> {
        caller.require_auth();

        let is_privileged = Self::require_role(&env, &caller, 0).is_ok()
            || Self::require_role(&env, &caller, 1).is_ok();
        if !is_privileged {
            return Err(PredifiError::Unauthorized);
        }

        if reason.is_empty() || reason.len() > MAX_CB_REASON_LEN {
            return Err(PredifiError::InvalidData);
        }

        if Self::is_circuit_breaker_active(&env) {
            return Err(PredifiError::ContractPaused);
        }

        Self::trip_circuit_breaker(&env, Some(caller), reason);
        Ok(())
    }

    /// Record an observed transaction `amount` against the active anomaly window
    /// and automatically activate the circuit breaker if either the volume or
    /// transaction-count threshold is exceeded.
    ///
    /// Returns `Ok(true)` when an anomaly threshold is breached (or the circuit
    /// breaker is already active), and `Ok(false)` when activity is within limits.
    ///
    /// Callable by any Admin (role 0) or Operator (role 1). Without this check
    /// any account could report an arbitrary `amount` and trip the breaker,
    /// pausing the whole protocol.
    ///
    /// # Errors
    /// - `Unauthorized` if `caller` lacks Admin or Operator privileges.
    /// - `InvalidAmount` if `amount < 0`.
    /// - `ArithmeticError` if adding `amount` overflows `i128`.
    pub fn check_anomaly_threshold(
        env: Env,
        caller: Address,
        amount: i128,
    ) -> Result<bool, PredifiError> {
        caller.require_auth();

        let is_privileged = Self::require_role(&env, &caller, 0).is_ok()
            || Self::require_role(&env, &caller, 1).is_ok();
        if !is_privileged {
            return Err(PredifiError::Unauthorized);
        }

        if amount < 0 {
            return Err(PredifiError::InvalidAmount);
        }

        if Self::is_circuit_breaker_active(&env) {
            return Ok(true);
        }

        let cfg = Self::load_cb_config(&env);
        if cfg.max_volume_per_window == 0 && cfg.max_tx_per_window == 0 {
            return Ok(false);
        }

        let now = env.ledger().timestamp();
        let mut window = Self::load_cb_window(&env);
        if window.window_start == 0 || now >= window.window_start.saturating_add(cfg.window_seconds)
        {
            window = AnomalyWindow {
                window_start: now,
                volume: 0,
                tx_count: 0,
            };
        }

        window.volume = window
            .volume
            .checked_add(amount)
            .ok_or(PredifiError::ArithmeticError)?;
        window.tx_count = window.tx_count.saturating_add(1);

        let win_key = DataKey::Ext(ExtKey::CircuitBreakerWindow);
        env.storage().persistent().set(&win_key, &window);
        Self::extend_persistent(&env, &win_key);

        let volume_breached =
            cfg.max_volume_per_window > 0 && window.volume > cfg.max_volume_per_window;
        let tx_breached = cfg.max_tx_per_window > 0 && window.tx_count > cfg.max_tx_per_window;

        if volume_breached || tx_breached {
            Self::trip_circuit_breaker(
                &env,
                None,
                String::from_str(&env, "anomaly_threshold_exceeded"),
            );
            env.events().publish(
                (Symbol::new(&env, "cb_anomaly"),),
                (window.volume, window.tx_count),
            );
            return Ok(true);
        }

        Ok(false)
    }

    /// Cast a multi-sig Admin approval to resume operations after a circuit
    /// breaker pause.
    ///
    /// Once `resume_threshold` distinct Admin addresses have called this
    /// function, the contract unpauses, resets the anomaly window, clears
    /// pending approvals, and returns `Ok(true)`. Earlier approvals persist
    /// and return `Ok(false)`.
    ///
    /// # Errors
    /// - `Unauthorized` if `approver` lacks the Admin role (role 0).
    /// - `InvalidData` if the circuit breaker is not active, or if `approver`
    ///   has already approved the current resume proposal.
    pub fn resume_operations(env: Env, approver: Address) -> Result<bool, PredifiError> {
        approver.require_auth();
        Self::require_admin_role(&env, &approver, "resume_ops")?;

        let mut state = Self::load_cb_state(&env);
        if !state.active {
            return Err(PredifiError::InvalidData);
        }

        let approvers_key = DataKey::Ext(ExtKey::CircuitBreakerResumeApprovers);
        let mut approvers: Vec<Address> = env
            .storage()
            .persistent()
            .get(&approvers_key)
            .unwrap_or_else(|| Vec::new(&env));

        if approvers.contains(&approver) {
            return Err(PredifiError::InvalidData);
        }

        approvers.push_back(approver.clone());
        let cfg = Self::load_cb_config(&env);

        if approvers.len() < cfg.resume_threshold {
            env.storage().persistent().set(&approvers_key, &approvers);
            Self::extend_persistent(&env, &approvers_key);
            env.events().publish(
                (Symbol::new(&env, "cb_resume_vote"),),
                (approver, approvers.len(), cfg.resume_threshold),
            );
            return Ok(false);
        }

        // Multi-sig threshold satisfied — resume protocol operations.
        env.storage().instance().set(&DataKey::Paused, &false);
        Self::extend_instance(&env);

        state.active = false;
        let state_key = DataKey::Ext(ExtKey::CircuitBreakerState);
        env.storage().persistent().set(&state_key, &state);
        Self::extend_persistent(&env, &state_key);

        // Reset the anomaly window so historical burst traffic does not
        // immediately re-trip the breaker upon reopening.
        let win_key = DataKey::Ext(ExtKey::CircuitBreakerWindow);
        env.storage().persistent().set(
            &win_key,
            &AnomalyWindow {
                window_start: env.ledger().timestamp(),
                volume: 0,
                tx_count: 0,
            },
        );
        Self::extend_persistent(&env, &win_key);

        env.storage().persistent().remove(&approvers_key);

        UnpauseEvent {
            admin: approver.clone(),
        }
        .publish(&env);
        env.events().publish(
            (Symbol::new(&env, "cb_resumed"),),
            (approver, approvers.len()),
        );
        Ok(true)
    }

    /// Return the current circuit breaker configuration.
    pub fn get_circuit_breaker_config(env: Env) -> CircuitBreakerConfig {
        Self::load_cb_config(&env)
    }

    /// Return the current circuit breaker status, anomaly window metrics, and
    /// pending multi-sig resume approvals.
    pub fn get_circuit_breaker_status(env: Env) -> CircuitBreakerStatus {
        let state = Self::load_cb_state(&env);
        let window = Self::load_cb_window(&env);
        let resume_approvals: Vec<Address> = env
            .storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::CircuitBreakerResumeApprovers))
            .unwrap_or_else(|| Vec::new(&env));

        CircuitBreakerStatus {
            active: state.active,
            reason: state.reason,
            activated_at: state.activated_at,
            activated_by: state.activated_by,
            window_start: window.window_start,
            window_volume: window.volume,
            window_tx_count: window.tx_count,
            resume_approvals,
        }
    }
}
