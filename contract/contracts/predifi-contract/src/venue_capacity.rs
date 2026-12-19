//! Venue capacity and attendance accounting.
//!
//! Each first-time pool participant is treated as a minted ticket / attendee
//! for venue-capacity purposes. `set_venue_capacity` configures the maximum,
//! `reject_over_capacity_mint` is a read-only guard, and
//! `increment_attendance_counter` lets an authorized admin/operator record
//! manual attendance. `place_prediction` enforces the same counter for new
//! participants so capacity cannot be bypassed through the prediction path.
//!
//! `PredifiError` is already at the contract-error variant limit, so an
//! over-capacity mint reuses `InvalidData`; clients can distinguish the
//! sold-out state via `get_venue_capacity` / `get_attendance_counter`.

use soroban_sdk::{contractevent, contractimpl, contracttype, Address, Env};

use crate::{
    DataKey, ExtKey, PredifiContract, PredifiContractArgs, PredifiContractClient, PredifiError,
};

/// Emitted when an admin updates the venue-wide ticket/attendance capacity.
#[contractevent(topics = ["venue_capacity_updated"])]
#[contracttype(export = false)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VenueCapacityUpdatedEvent {
    pub admin: Address,
    pub capacity: u32,
    pub timestamp: u64,
}

#[contractimpl]
impl PredifiContract {
    /// Set the venue-wide ticket/attendance capacity. Caller must have Admin role (0).
    ///
    /// A capacity of `0` disables enforcement (unlimited). Reducing capacity
    /// below the current attendance counter does not rewrite history; it only
    /// blocks new mints until attendance is reconciled off-chain.
    ///
    /// # Errors
    /// - `ContractPaused` if the contract is paused.
    /// - `Unauthorized` if the caller lacks the Admin role (role 0).
    pub fn set_venue_capacity(
        env: Env,
        admin: Address,
        capacity: u32,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        admin.require_auth();
        Self::require_admin_role(&env, &admin, "set_venue_capacity")?;

        Self::write_venue_capacity(&env, capacity);
        VenueCapacityUpdatedEvent {
            admin,
            capacity,
            timestamp: env.ledger().timestamp(),
        }
        .publish(&env);
        Ok(())
    }

    /// Current venue capacity in tickets/attendees. `0` means unlimited.
    pub fn get_venue_capacity(env: Env) -> u32 {
        Self::read_venue_capacity(&env)
    }

    /// Cumulative ticket/attendance mint counter.
    pub fn get_attendance_counter(env: Env) -> u64 {
        Self::read_attendance_counter(&env)
    }

    /// Read-only guard for ticket minting. Returns `Err` when minting `amount`
    /// tickets would exceed the configured venue capacity. Does not mutate
    /// state and does not require authentication.
    pub fn reject_over_capacity_mint(env: Env, amount: u32) -> Result<(), PredifiError> {
        Self::ensure_venue_capacity(&env, amount)
    }

    /// Record one additional ticket/attendance mint. Caller must hold the
    /// Admin (0) or Operator (1) role.
    ///
    /// Returns the new cumulative attendance counter value.
    ///
    /// # Errors
    /// - `ContractPaused` if the contract is paused.
    /// - `Unauthorized` if the caller lacks Admin or Operator role.
    /// - `InvalidData` if the increment would exceed venue capacity.
    pub fn increment_attendance_counter(env: Env, caller: Address) -> Result<u64, PredifiError> {
        Self::require_not_paused(&env)?;
        caller.require_auth();
        Self::require_venue_operator(&env, &caller)?;
        Self::ensure_venue_capacity(&env, 1)?;
        Ok(Self::bump_attendance_counter(&env))
    }
}

impl PredifiContract {
    fn require_venue_operator(env: &Env, caller: &Address) -> Result<(), PredifiError> {
        if Self::require_role(env, caller, 0).is_ok() || Self::require_role(env, caller, 1).is_ok()
        {
            Ok(())
        } else {
            Err(PredifiError::Unauthorized)
        }
    }

    fn venue_capacity_key() -> DataKey {
        DataKey::Ext(ExtKey::VenueCapacity)
    }

    fn attendance_counter_key() -> DataKey {
        DataKey::Ext(ExtKey::AttendanceCounter)
    }

    pub(crate) fn read_venue_capacity(env: &Env) -> u32 {
        let key = Self::venue_capacity_key();
        let value: Option<u32> = env.storage().persistent().get(&key);
        if value.is_some() {
            Self::extend_persistent(env, &key);
        }
        value.unwrap_or(0)
    }

    pub(crate) fn read_attendance_counter(env: &Env) -> u64 {
        let key = Self::attendance_counter_key();
        let value: Option<u64> = env.storage().persistent().get(&key);
        if value.is_some() {
            Self::extend_persistent(env, &key);
        }
        value.unwrap_or(0)
    }

    fn write_venue_capacity(env: &Env, capacity: u32) {
        let key = Self::venue_capacity_key();
        env.storage().persistent().set(&key, &capacity);
        Self::extend_persistent(env, &key);
    }

    /// Returns `Err` when `amount` new mints would push attendance beyond the
    /// configured capacity. Capacity `0` means unlimited.
    pub(crate) fn ensure_venue_capacity(
        env: &Env,
        amount: u32,
    ) -> Result<(), PredifiError> {
        let capacity = Self::read_venue_capacity(env);
        if capacity == 0 || amount == 0 {
            return Ok(());
        }

        let counter = Self::read_attendance_counter(env);
        let projected = counter
            .checked_add(amount as u64)
            .ok_or(PredifiError::ArithmeticError)?;
        if projected > capacity as u64 {
            return Err(PredifiError::InvalidData);
        }
        Ok(())
    }

    /// Increment the cumulative attendance counter by one and return the new value.
    ///
    /// Callers must have already enforced capacity via [`Self::ensure_venue_capacity`].
    pub(crate) fn bump_attendance_counter(env: &Env) -> u64 {
        let key = Self::attendance_counter_key();
        let next = Self::read_attendance_counter(env)
            .checked_add(1)
            .expect("attendance counter overflow");
        env.storage().persistent().set(&key, &next);
        Self::extend_persistent(env, &key);
        next
    }
}
