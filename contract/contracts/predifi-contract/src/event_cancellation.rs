//! # On-chain event cancellation and automatic mass refund execution (Issue #2299)
//!
//! When an event organizer (or a privileged admin/operator) cancels an active
//! pool/event on-chain via [`PredifiContract::cancel_event_on_chain`], the
//! contract transitions the pool to [`MarketState::Canceled`] and immediately
//! executes automatic token refunds for all recorded ticket holders /
//! participants without requiring each participant to claim manually.
//!
//! ## Chunked execution & idempotency
//!
//! * For typical events (up to [`DEFAULT_MASS_REFUND_BATCH_SIZE`] participants),
//!   [`PredifiContract::cancel_event_on_chain`] completes 100% of refunds inside
//!   the cancellation transaction itself.
//! * For very large events that exceed a single transaction's resource budget,
//!   remaining participants are refunded in subsequent batches via
//!   [`PredifiContract::execute_mass_refund`].
//! * Every refund marks `DataKey::Claimed(user, pool_id)` **before** executing
//!   the token transfer (Checks-Effects-Interactions, INV-3), so mass refunds
//!   and individual `claim_refund` calls are mutually idempotent and can never
//!   double-refund a participant.
//! * Anyone can independently verify completion on-chain via
//!   [`PredifiContract::verify_refund_completion`].

use soroban_sdk::{contractimpl, contracttype, token, Address, Env, String, Symbol, Vec};

use crate::{
    DataKey, ExtKey, MarketState, Pool, PoolCanceledEvent, Prediction, PredifiContract,
    PredifiContractArgs, PredifiContractClient, PredifiError, RefundClaimedEvent,
    RewardClaimedEvent, SafeMath,
};

/// Default number of participants refunded per mass-refund batch.
pub const DEFAULT_MASS_REFUND_BATCH_SIZE: u32 = 50;

/// Maximum allowed `max_batch` parameter for [`PredifiContract::execute_mass_refund`].
pub const MAX_MASS_REFUND_BATCH_SIZE: u32 = 100;

/// Maximum length in bytes of a cancellation reason string.
pub const MAX_CANCEL_REASON_LEN: u32 = 256;

/// Persistent record tracking an event cancellation and its mass-refund progress.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EventCancellationRecord {
    /// Identifier of the canceled pool / event.
    pub pool_id: u64,
    /// Address that triggered the cancellation.
    pub canceled_by: Address,
    /// Human-readable cancellation reason.
    pub reason: String,
    /// Ledger timestamp when the event was canceled.
    pub canceled_at: u64,
    /// Index of the next participant in `ExtKey::PoolParticipants(pool_id)` to process.
    pub next_cursor: u32,
    /// Cumulative number of participants refunded via mass-refund execution.
    pub refunded_count: u32,
    /// Cumulative token amount refunded via mass-refund execution.
    pub total_refunded: i128,
    /// True once every participant entry up to the end of the participant list
    /// has been processed.
    pub completed: bool,
}

/// Summary returned by [`PredifiContract::cancel_event_on_chain`] and
/// [`PredifiContract::execute_mass_refund`].
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundExecutionResult {
    /// Identifier of the canceled pool / event.
    pub pool_id: u64,
    /// Number of participants refunded during this call.
    pub refunded_count: u32,
    /// Total token amount transferred during this call.
    pub refunded_amount: i128,
    /// Number of participant entries skipped (already refunded or zero stake).
    pub skipped_count: u32,
    /// Number of participant entries still remaining in the queue.
    pub remaining_count: u32,
    /// True when no unprocessed participant entries remain.
    pub completed: bool,
}

/// On-chain verification report returned by [`PredifiContract::verify_refund_completion`].
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RefundCompletionStatus {
    /// Identifier of the inspected pool / event.
    pub pool_id: u64,
    /// Whether the pool is in [`MarketState::Canceled`].
    pub is_canceled: bool,
    /// Total number of unique participants with a positive stake in the pool.
    pub total_participants: u32,
    /// Number of staked participants whose refund is recorded as claimed/refunded.
    pub refunded_participants: u32,
    /// Number of staked participants still awaiting refund.
    pub pending_participants: u32,
    /// Total token amount accounted for as refunded across all refunded participants.
    pub total_refunded: i128,
    /// True iff the pool is canceled and zero staked participants remain pending.
    pub is_complete: bool,
}

impl PredifiContract {
    /// Record a first-time participant for `pool_id` so automatic mass refunds
    /// can enumerate all ticket holders / stakers on-chain.
    pub(crate) fn record_pool_participant(env: &Env, pool_id: u64, user: &Address) {
        let key = DataKey::Ext(ExtKey::PoolParticipants(pool_id));
        let mut participants: Vec<Address> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| Vec::new(env));
        participants.push_back(user.clone());
        env.storage().persistent().set(&key, &participants);
        Self::extend_persistent(env, &key);
    }

    /// Load the ordered list of recorded participants for `pool_id`.
    fn load_pool_participants(env: &Env, pool_id: u64) -> Vec<Address> {
        let key = DataKey::Ext(ExtKey::PoolParticipants(pool_id));
        let participants: Vec<Address> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| Vec::new(env));
        if env.storage().persistent().has(&key) {
            Self::extend_persistent(env, &key);
        }
        participants
    }

    /// Execute up to `batch_limit` pending participant refunds for a canceled pool.
    ///
    /// Caller MUST already hold the re-entrancy guard and have verified that
    /// `pool.state == MarketState::Canceled`.
    fn run_mass_refund_batch(
        env: &Env,
        pool_id: u64,
        pool: &Pool,
        caller: &Address,
        batch_limit: u32,
    ) -> Result<RefundExecutionResult, PredifiError> {
        let participants = Self::load_pool_participants(env, pool_id);
        let total_participants = participants.len();

        let state_key = DataKey::Ext(ExtKey::CancelRefundState(pool_id));
        let mut record: EventCancellationRecord = env
            .storage()
            .persistent()
            .get(&state_key)
            .unwrap_or_else(|| EventCancellationRecord {
                pool_id,
                canceled_by: caller.clone(),
                reason: String::from_str(env, "canceled"),
                canceled_at: env.ledger().timestamp(),
                next_cursor: 0,
                refunded_count: 0,
                total_refunded: 0,
                completed: false,
            });

        let contract_addr = env.current_contract_address();
        let token_client = token::Client::new(env, &pool.token);

        let mut idx = record.next_cursor;
        let mut processed: u32 = 0;
        let mut batch_refunded_count: u32 = 0;
        let mut batch_refunded_amount: i128 = 0;
        let mut skipped_count: u32 = 0;

        while idx < total_participants && processed < batch_limit {
            let user = participants.get_unchecked(idx);
            idx = idx.saturating_add(1);
            processed = processed.saturating_add(1);

            let claimed_key = DataKey::Claimed(user.clone(), pool_id);
            if env.storage().persistent().has(&claimed_key) {
                skipped_count = skipped_count.saturating_add(1);
                continue;
            }

            let pred_key = DataKey::Pred(user.clone(), pool_id);
            let prediction: Option<Prediction> = env.storage().persistent().get(&pred_key);
            let refund_amount = match prediction {
                Some(p) if p.amount > 0 => {
                    Self::extend_persistent(env, &pred_key);
                    p.amount
                }
                _ => {
                    skipped_count = skipped_count.saturating_add(1);
                    continue;
                }
            };

            // --- EFFECTS (CEI, INV-3): mark claimed before transferring tokens ---
            env.storage().persistent().set(&claimed_key, &true);
            Self::bump_ttl(env, &claimed_key);

            // --- INTERACTIONS ---
            Self::validate_token_transfer(env, &pool.token, &contract_addr, &user, refund_amount)?;
            token_client.transfer(&contract_addr, &user, &refund_amount);

            RefundClaimedEvent {
                pool_id,
                user: user.clone(),
                amount: refund_amount,
            }
            .publish(env);

            RewardClaimedEvent {
                pool_id,
                user: user.clone(),
                amount: refund_amount,
                claim_type: String::from_str(env, "refund"),
            }
            .publish(env);

            batch_refunded_count = batch_refunded_count.saturating_add(1);
            batch_refunded_amount = SafeMath::safe_add(batch_refunded_amount, refund_amount)
                .map_err(|_| PredifiError::ArithmeticError)?;
        }

        let remaining_count = total_participants.saturating_sub(idx);
        let completed = remaining_count == 0;

        record.next_cursor = idx;
        record.refunded_count = record.refunded_count.saturating_add(batch_refunded_count);
        record.total_refunded = SafeMath::safe_add(record.total_refunded, batch_refunded_amount)
            .map_err(|_| PredifiError::ArithmeticError)?;
        record.completed = completed;

        env.storage().persistent().set(&state_key, &record);
        Self::extend_persistent(env, &state_key);

        Ok(RefundExecutionResult {
            pool_id,
            refunded_count: batch_refunded_count,
            refunded_amount: batch_refunded_amount,
            skipped_count,
            remaining_count,
            completed,
        })
    }
}

#[contractimpl]
impl PredifiContract {
    /// Cancel an active event/pool on-chain and automatically execute refunds to
    /// ticket holders / participants without manual claim intervention.
    ///
    /// # Authorization
    /// Callable by the event organizer (`pool.creator`), an Admin (role `0`), or
    /// an Operator (role `1`).
    ///
    /// # Errors
    /// * `ContractPaused` — contract is currently paused.
    /// * `InvalidData` — `reason` is empty or exceeds [`MAX_CANCEL_REASON_LEN`].
    /// * `PoolNotFound` — `pool_id` does not exist.
    /// * `Unauthorized` — caller is neither the organizer nor an Admin/Operator.
    /// * `InvalidPoolState` — pool is already resolved, canceled, or disputed.
    pub fn cancel_event_on_chain(
        env: Env,
        organizer: Address,
        pool_id: u64,
        reason: String,
    ) -> Result<RefundExecutionResult, PredifiError> {
        Self::require_not_paused(&env)?;
        organizer.require_auth();

        if reason.is_empty() || reason.len() > MAX_CANCEL_REASON_LEN {
            return Err(PredifiError::InvalidData);
        }

        Self::enter_reentrancy_guard(&env);

        let result: Result<RefundExecutionResult, PredifiError> = (|| {
            let pool_key = DataKey::Pool(pool_id);
            let mut pool: Pool = env
                .storage()
                .persistent()
                .get(&pool_key)
                .ok_or(PredifiError::PoolNotFound)?;
            Self::extend_persistent(&env, &pool_key);

            let is_privileged = organizer == pool.creator
                || Self::require_role(&env, &organizer, 0).is_ok()
                || Self::require_role(&env, &organizer, 1).is_ok();
            if !is_privileged {
                return Err(PredifiError::Unauthorized);
            }

            if !Self::is_pool_active(&pool) {
                return Err(PredifiError::InvalidPoolState);
            }

            // --- Transition pool state before any external token transfers ---
            pool.state = MarketState::Canceled;
            env.storage().persistent().set(&pool_key, &pool);
            Self::bump_ttl(&env, &pool_key);
            Self::remove_from_active_index(&env, pool_id);

            let record = EventCancellationRecord {
                pool_id,
                canceled_by: organizer.clone(),
                reason: reason.clone(),
                canceled_at: env.ledger().timestamp(),
                next_cursor: 0,
                refunded_count: 0,
                total_refunded: 0,
                completed: false,
            };
            let state_key = DataKey::Ext(ExtKey::CancelRefundState(pool_id));
            env.storage().persistent().set(&state_key, &record);
            Self::extend_persistent(&env, &state_key);

            PoolCanceledEvent {
                pool_id,
                caller: organizer.clone(),
                reason,
                operator: organizer.clone(),
            }
            .publish(&env);

            // Automatically execute mass refund immediately for up to
            // DEFAULT_MASS_REFUND_BATCH_SIZE participants.
            let exec = Self::run_mass_refund_batch(
                &env,
                pool_id,
                &pool,
                &organizer,
                DEFAULT_MASS_REFUND_BATCH_SIZE,
            )?;

            env.events().publish(
                (Symbol::new(&env, "event_canceled"), pool_id),
                exec.refunded_count,
            );

            Ok(exec)
        })();

        Self::exit_reentrancy_guard(&env);
        result
    }

    /// Execute automatic refunds for participants of a canceled pool/event.
    ///
    /// This can be invoked repeatedly in chunks for large events whose
    /// participant count exceeds [`DEFAULT_MASS_REFUND_BATCH_SIZE`], or after a
    /// legacy `cancel_pool` call to push refunds without waiting for individual
    /// `claim_refund` calls.
    ///
    /// Pass `max_batch == 0` to use [`DEFAULT_MASS_REFUND_BATCH_SIZE`].
    ///
    /// # Errors
    /// * `ContractPaused` — contract is currently paused.
    /// * `InvalidData` — `max_batch` exceeds [`MAX_MASS_REFUND_BATCH_SIZE`].
    /// * `PoolNotFound` — `pool_id` does not exist.
    /// * `InvalidPoolState` — pool is not in [`MarketState::Canceled`].
    pub fn execute_mass_refund(
        env: Env,
        caller: Address,
        pool_id: u64,
        max_batch: u32,
    ) -> Result<RefundExecutionResult, PredifiError> {
        Self::require_not_paused(&env)?;
        caller.require_auth();

        if max_batch > MAX_MASS_REFUND_BATCH_SIZE {
            return Err(PredifiError::InvalidData);
        }

        let batch_limit = if max_batch == 0 {
            DEFAULT_MASS_REFUND_BATCH_SIZE
        } else {
            max_batch
        };

        Self::enter_reentrancy_guard(&env);

        let result: Result<RefundExecutionResult, PredifiError> = (|| {
            let pool_key = DataKey::Pool(pool_id);
            let pool: Pool = env
                .storage()
                .persistent()
                .get(&pool_key)
                .ok_or(PredifiError::PoolNotFound)?;
            Self::extend_persistent(&env, &pool_key);

            if pool.state != MarketState::Canceled {
                return Err(PredifiError::InvalidPoolState);
            }

            let exec = Self::run_mass_refund_batch(&env, pool_id, &pool, &caller, batch_limit)?;

            env.events().publish(
                (Symbol::new(&env, "mass_refund_exec"), pool_id),
                exec.refunded_count,
            );

            Ok(exec)
        })();

        Self::exit_reentrancy_guard(&env);
        result
    }

    /// Verify directly from on-chain claim and prediction state whether every
    /// staked participant of a canceled pool/event has been refunded.
    ///
    /// # Errors
    /// * `PoolNotFound` — `pool_id` does not exist.
    pub fn verify_refund_completion(
        env: Env,
        pool_id: u64,
    ) -> Result<RefundCompletionStatus, PredifiError> {
        let pool_key = DataKey::Pool(pool_id);
        let pool: Pool = env
            .storage()
            .persistent()
            .get(&pool_key)
            .ok_or(PredifiError::PoolNotFound)?;

        let is_canceled = pool.state == MarketState::Canceled;
        let participants = Self::load_pool_participants(&env, pool_id);

        let mut total_participants: u32 = 0;
        let mut refunded_participants: u32 = 0;
        let mut pending_participants: u32 = 0;
        let mut total_refunded: i128 = 0;

        for user in participants.iter() {
            let pred_key = DataKey::Pred(user.clone(), pool_id);
            let amount = match env.storage().persistent().get::<_, Prediction>(&pred_key) {
                Some(p) if p.amount > 0 => p.amount,
                _ => continue,
            };

            total_participants = total_participants.saturating_add(1);
            let claimed_key = DataKey::Claimed(user, pool_id);
            if env.storage().persistent().has(&claimed_key) {
                refunded_participants = refunded_participants.saturating_add(1);
                total_refunded = SafeMath::safe_add(total_refunded, amount)
                    .map_err(|_| PredifiError::ArithmeticError)?;
            } else {
                pending_participants = pending_participants.saturating_add(1);
            }
        }

        Ok(RefundCompletionStatus {
            pool_id,
            is_canceled,
            total_participants,
            refunded_participants,
            pending_participants,
            total_refunded,
            is_complete: is_canceled && pending_participants == 0,
        })
    }

    /// Read the stored cancellation & mass-refund progress record for a pool.
    pub fn get_event_cancellation_record(
        env: Env,
        pool_id: u64,
    ) -> Option<EventCancellationRecord> {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::CancelRefundState(pool_id)))
    }

    /// Return the ordered list of recorded participants for `pool_id`.
    pub fn get_pool_participants(env: Env, pool_id: u64) -> Vec<Address> {
        Self::load_pool_participants(&env, pool_id)
    }
}
