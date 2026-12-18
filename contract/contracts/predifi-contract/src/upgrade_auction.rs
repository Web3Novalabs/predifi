//! # Real-time bidding system for premium seat upgrades (Issue #2315)
//!
//! Enables eligible participants (ticket / prediction holders in an active pool)
//! to bid on premium upgrades ahead of the event close time via a transparent
//! on-chain English auction with escrowed bids and automatic refunds when
//! outbid.
//!
//! ## Lifecycle
//! 1. An event organizer (`pool.creator`), Admin (role 0), or Operator (role 1)
//!    calls `open_upgrade_auction` for an active pool with a closing time at or
//!    before `pool.end_time`.
//! 2. Existing participants of that pool submit monotonically increasing bids
//!    via `place_upgrade_bid`. Incoming bid funds are escrowed in the contract
//!    and any outbid participant is refunded immediately.
//! 3. Once `end_time` passes, `finalize_winning_bid` settles the auction,
//!    distributing protocol fees to the treasury and net proceeds to the
//!    organizer while recording the winning bidder.

use soroban_sdk::{contractimpl, contracttype, token, Address, Env, String, Symbol, Vec};

use crate::{
    calculate_protocol_fee, DataKey, ExtKey, MarketState, Pool, PredifiContract,
    PredifiContractArgs, PredifiContractClient, PredifiError,
};

/// Maximum byte length for a seat/upgrade tier label.
pub const MAX_SEAT_TIER_LEN: u32 = 64;
/// Maximum stored transparent bid history entries per auction.
pub const MAX_UPGRADE_BID_HISTORY: u32 = 100;

/// Lifecycle state of an upgrade auction.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UpgradeAuctionStatus {
    Open,
    Finalized,
}

/// Transparent record of a single accepted upgrade bid.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeBid {
    pub bidder: Address,
    pub amount: i128,
    pub timestamp: u64,
}

/// Full on-chain state of a premium upgrade auction.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeAuction {
    pub id: u64,
    pub pool_id: u64,
    pub creator: Address,
    pub token: Address,
    pub seat_tier: String,
    pub min_bid: i128,
    pub min_increment: i128,
    pub start_time: u64,
    pub end_time: u64,
    pub highest_bidder: Option<Address>,
    pub highest_bid: i128,
    pub bid_count: u32,
    pub status: UpgradeAuctionStatus,
}

impl PredifiContract {
    fn load_upgrade_auction(env: &Env, auction_id: u64) -> Result<UpgradeAuction, PredifiError> {
        let key = DataKey::Ext(ExtKey::UpgradeAuction(auction_id));
        let auction: UpgradeAuction = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(PredifiError::InvalidData)?;
        Self::extend_persistent(env, &key);
        Ok(auction)
    }

    fn store_upgrade_auction(env: &Env, auction: &UpgradeAuction) {
        let key = DataKey::Ext(ExtKey::UpgradeAuction(auction.id));
        env.storage().persistent().set(&key, auction);
        Self::extend_persistent(env, &key);
    }
}

#[contractimpl]
impl PredifiContract {
    /// Open a transparent premium upgrade auction for an active pool/event.
    ///
    /// Callable by the pool creator, an Admin (role 0), or an Operator (role 1).
    /// Returns the newly assigned `auction_id`.
    ///
    /// # Errors
    /// - `ContractPaused` if the contract or circuit breaker is paused.
    /// - `PoolNotFound` if `pool_id` does not exist.
    /// - `InvalidPoolState` if the pool is not `Active`.
    /// - `Unauthorized` if `caller` is neither the pool creator nor Admin/Operator.
    /// - `InvalidData` if `seat_tier` is empty or longer than `MAX_SEAT_TIER_LEN`.
    /// - `InvalidAmount` if `min_bid <= 0` or `min_increment <= 0`.
    /// - `DeadlineInPast` if `end_time <= now`.
    /// - `InvalidTimestamp` if `end_time > pool.end_time`.
    pub fn open_upgrade_auction(
        env: Env,
        caller: Address,
        pool_id: u64,
        seat_tier: String,
        min_bid: i128,
        min_increment: i128,
        end_time: u64,
    ) -> Result<u64, PredifiError> {
        Self::require_not_paused(&env)?;
        caller.require_auth();

        let pool_key = DataKey::Pool(pool_id);
        let pool: Pool = env
            .storage()
            .persistent()
            .get(&pool_key)
            .ok_or(PredifiError::PoolNotFound)?;
        Self::extend_persistent(&env, &pool_key);

        if pool.state != MarketState::Active {
            return Err(PredifiError::InvalidPoolState);
        }

        let is_authorized = caller == pool.creator
            || Self::require_role(&env, &caller, 0).is_ok()
            || Self::require_role(&env, &caller, 1).is_ok();
        if !is_authorized {
            return Err(PredifiError::Unauthorized);
        }

        if seat_tier.is_empty() || seat_tier.len() > MAX_SEAT_TIER_LEN {
            return Err(PredifiError::InvalidData);
        }
        if min_bid <= 0 || min_increment <= 0 {
            return Err(PredifiError::InvalidAmount);
        }

        let now = env.ledger().timestamp();
        if end_time <= now {
            return Err(PredifiError::DeadlineInPast);
        }
        if end_time > pool.end_time {
            return Err(PredifiError::InvalidTimestamp);
        }

        let ctr_key = DataKey::Ext(ExtKey::UpgradeAuctionCtr);
        let auction_id: u64 = env.storage().persistent().get(&ctr_key).unwrap_or(0);
        let next_id = auction_id
            .checked_add(1)
            .ok_or(PredifiError::ArithmeticError)?;
        env.storage().persistent().set(&ctr_key, &next_id);
        Self::extend_persistent(&env, &ctr_key);

        let auction = UpgradeAuction {
            id: auction_id,
            pool_id,
            creator: pool.creator,
            token: pool.token,
            seat_tier: seat_tier.clone(),
            min_bid,
            min_increment,
            start_time: now,
            end_time,
            highest_bidder: None,
            highest_bid: 0,
            bid_count: 0,
            status: UpgradeAuctionStatus::Open,
        };
        Self::store_upgrade_auction(&env, &auction);

        let bids_key = DataKey::Ext(ExtKey::UpgradeAuctionBids(auction_id));
        env.storage()
            .persistent()
            .set(&bids_key, &Vec::<UpgradeBid>::new(&env));
        Self::extend_persistent(&env, &bids_key);

        env.events().publish(
            (Symbol::new(&env, "upgrade_auction_open"), pool_id),
            (auction_id, seat_tier, min_bid, end_time),
        );
        Ok(auction_id)
    }

    /// Place a bid on an open premium upgrade auction.
    ///
    /// Only existing participants (ticket / prediction holders) in the auction's
    /// pool may bid. The bid amount is escrowed in the contract and any previous
    /// highest bidder is refunded immediately. If the current highest bidder
    /// raises their own bid, only the positive delta is transferred in.
    ///
    /// # Errors
    /// - `ContractPaused` if the contract or circuit breaker is paused.
    /// - `InvalidData` if `auction_id` does not exist.
    /// - `InvalidPoolState` if the auction is already finalized.
    /// - `TimeConstraintError` if `now >= auction.end_time`.
    /// - `Unauthorized` if `bidder` does not hold a prediction/ticket in the pool.
    /// - `InvalidAmount` if `amount` is below `min_bid` (first bid) or below
    ///   `highest_bid + min_increment` (subsequent bids).
    pub fn place_upgrade_bid(
        env: Env,
        bidder: Address,
        auction_id: u64,
        amount: i128,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        bidder.require_auth();
        Self::enter_reentrancy_guard(&env);

        let result = Self::place_upgrade_bid_inner(&env, bidder, auction_id, amount);
        Self::exit_reentrancy_guard(&env);
        result
    }

    /// Finalize an upgrade auction once `end_time` has passed.
    ///
    /// Distributes the protocol fee to the treasury and net winning proceeds to
    /// the pool creator, returning `Some(winner)` when at least one bid was
    /// placed or `None` when no bids were received.
    ///
    /// # Errors
    /// - `ContractPaused` if the contract or circuit breaker is paused.
    /// - `InvalidData` if `auction_id` does not exist.
    /// - `InvalidPoolState` if the auction was already finalized.
    /// - `TimeConstraintError` if `now < auction.end_time`.
    pub fn finalize_winning_bid(
        env: Env,
        caller: Address,
        auction_id: u64,
    ) -> Result<Option<Address>, PredifiError> {
        Self::require_not_paused(&env)?;
        caller.require_auth();
        Self::enter_reentrancy_guard(&env);

        let result = Self::finalize_winning_bid_inner(&env, auction_id);
        Self::exit_reentrancy_guard(&env);
        result
    }

    /// Fetch an upgrade auction by ID.
    pub fn get_upgrade_auction(env: Env, auction_id: u64) -> Result<UpgradeAuction, PredifiError> {
        Self::load_upgrade_auction(&env, auction_id)
    }

    /// Return the transparent bid history recorded for an upgrade auction.
    pub fn get_upgrade_bids(env: Env, auction_id: u64) -> Vec<UpgradeBid> {
        let key = DataKey::Ext(ExtKey::UpgradeAuctionBids(auction_id));
        let bids: Vec<UpgradeBid> = env
            .storage()
            .persistent()
            .get(&key)
            .unwrap_or_else(|| Vec::new(&env));
        if !bids.is_empty() {
            Self::extend_persistent(&env, &key);
        }
        bids
    }
}

impl PredifiContract {
    fn place_upgrade_bid_inner(
        env: &Env,
        bidder: Address,
        auction_id: u64,
        amount: i128,
    ) -> Result<(), PredifiError> {
        let mut auction = Self::load_upgrade_auction(env, auction_id)?;

        if auction.status != UpgradeAuctionStatus::Open {
            return Err(PredifiError::InvalidPoolState);
        }

        let now = env.ledger().timestamp();
        if now >= auction.end_time {
            return Err(PredifiError::TimeConstraintError);
        }

        // Only existing participants (ticket/prediction holders) in the pool may bid.
        if !env
            .storage()
            .persistent()
            .has(&DataKey::Pred(bidder.clone(), auction.pool_id))
        {
            return Err(PredifiError::Unauthorized);
        }

        if amount <= 0 {
            return Err(PredifiError::InvalidAmount);
        }

        let min_required = match auction.highest_bidder {
            None => auction.min_bid,
            Some(_) => auction
                .highest_bid
                .checked_add(auction.min_increment)
                .ok_or(PredifiError::ArithmeticError)?,
        };
        if amount < min_required {
            return Err(PredifiError::InvalidAmount);
        }

        let prev_bidder = auction.highest_bidder.clone();
        let prev_bid = auction.highest_bid;
        let same_bidder = prev_bidder.as_ref() == Some(&bidder);
        let transfer_in = if same_bidder {
            amount
                .checked_sub(prev_bid)
                .ok_or(PredifiError::ArithmeticError)?
        } else {
            amount
        };

        let token_client = token::Client::new(env, &auction.token);
        let contract_addr = env.current_contract_address();

        // Update state before external transfers (checks-effects-interactions).
        auction.highest_bidder = Some(bidder.clone());
        auction.highest_bid = amount;
        auction.bid_count = auction.bid_count.saturating_add(1);
        Self::store_upgrade_auction(env, &auction);

        let bids_key = DataKey::Ext(ExtKey::UpgradeAuctionBids(auction_id));
        let mut bids: Vec<UpgradeBid> = env
            .storage()
            .persistent()
            .get(&bids_key)
            .unwrap_or_else(|| Vec::new(env));
        if bids.len() < MAX_UPGRADE_BID_HISTORY {
            bids.push_back(UpgradeBid {
                bidder: bidder.clone(),
                amount,
                timestamp: now,
            });
            env.storage().persistent().set(&bids_key, &bids);
            Self::extend_persistent(env, &bids_key);
        }

        token_client.transfer(&bidder, &contract_addr, &transfer_in);

        if let Some(previous) = prev_bidder.filter(|_| !same_bidder && prev_bid > 0) {
            token_client.transfer(&contract_addr, &previous, &prev_bid);
        }

        env.events().publish(
            (Symbol::new(env, "upgrade_bid"), auction_id),
            (bidder, amount),
        );
        Ok(())
    }

    fn finalize_winning_bid_inner(
        env: &Env,
        auction_id: u64,
    ) -> Result<Option<Address>, PredifiError> {
        let mut auction = Self::load_upgrade_auction(env, auction_id)?;

        if auction.status != UpgradeAuctionStatus::Open {
            return Err(PredifiError::InvalidPoolState);
        }

        if env.ledger().timestamp() < auction.end_time {
            return Err(PredifiError::TimeConstraintError);
        }

        auction.status = UpgradeAuctionStatus::Finalized;
        Self::store_upgrade_auction(env, &auction);

        let winner = auction.highest_bidder.clone();
        if let Some(ref winning_bidder) = winner {
            let config = Self::get_config(env);
            let fee = calculate_protocol_fee(auction.highest_bid, config.fee_bps as i128)
                .map_err(|_| PredifiError::ArithmeticError)?;
            let creator_payout = auction
                .highest_bid
                .checked_sub(fee)
                .ok_or(PredifiError::ArithmeticError)?;

            let token_client = token::Client::new(env, &auction.token);
            let contract_addr = env.current_contract_address();

            if fee > 0 {
                token_client.transfer(&contract_addr, &config.treasury, &fee);
            }
            if creator_payout > 0 {
                token_client.transfer(&contract_addr, &auction.creator, &creator_payout);
            }

            env.events().publish(
                (Symbol::new(env, "upgrade_finalized"), auction_id),
                (winning_bidder.clone(), auction.highest_bid),
            );
        } else {
            env.events().publish(
                (Symbol::new(env, "upgrade_no_bids"), auction_id),
                auction.pool_id,
            );
        }

        Ok(winner)
    }
}
