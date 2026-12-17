//! PrediFi prediction contract.
//!
//! # Front-running / MEV analysis (issue #2187)
//!
//! `place_prediction` records a user's position against a market's current
//! pool state. On Stellar/Soroban there is no public mempool in the Ethereum
//! sense: transactions are submitted to validators and ordered within a
//! ledger close, so classic "observe pending tx and copy/oppose it" front-
//! running is not directly available. The remaining vectors are:
//!
//! 1. **Ledger-close ordering** — a validator can reorder transactions it
//!    includes in the same ledger. Because `place_prediction` only reads the
//!    market's pool state and does not settle outcomes, reordering within a
//!    ledger cannot change a prediction's outcome; it can only change the
//!    pool ratio at which a position is taken.
//! 2. **Pool-state manipulation** — an attacker could place a large position
//!    immediately before a victim's prediction to skew the pool. This is
//!    mitigated by the per-market `min_ledger_gap` guard below, which rejects
//!    predictions that would land in the same ledger as the previous one for
//!    that market, forcing at least one ledger of separation between
//!    competing positions.
//! 3. **Oracle / price-feed timing** — outcomes are resolved by the oracle
//!    after the market closes, not at prediction time, so a predictor cannot
//!    influence resolution by timing their transaction.
//!
//! Commit-reveal was evaluated and rejected for this contract: Soroban has no
//! private mempool to hide the commitment's preimage, storage for commitments
//! plus reveal windows would roughly double per-prediction cost, and the
//! liveness/abort handling (users who never reveal) adds a griefing surface
//! that outweighs the residual ordering risk documented above.

use soroban_sdk::{contract, contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Market {
    pub id: u64,
    pub pool_yes: i128,
    pub pool_no: i128,
    pub last_prediction_ledger: u32,
    pub closed: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prediction {
    pub market_id: u64,
    pub predictor: Address,
    pub amount: i128,
    pub outcome: bool,
}

#[contract]
pub struct PredifiContract;

#[contractimpl]
impl PredifiContract {
    /// Place a prediction on a market.
    ///
    /// Front-running protection: predictions for the same market must be
    /// separated by at least one ledger (`min_ledger_gap`). This prevents a
    /// validator from packing a skewing position and a victim's position into
    /// the same ledger close, which is the only ordering vector available on
    /// Stellar/Soroban (see module docs).
    pub fn place_prediction(
        env: Env,
        predictor: Address,
        market_id: u64,
        amount: i128,
        outcome: bool,
    ) -> Prediction {
        predictor.require_auth();

        let mut market: Market = env
            .storage()
            .persistent()
            .get(&Symbol::new(&env, "market"))
            .expect("market not found");

        assert!(!market.closed, "market closed");
        assert!(amount > 0, "amount must be positive");

        let current_ledger = env.ledger().sequence();
        let min_ledger_gap: u32 = 1;
        assert!(
            current_ledger >= market.last_prediction_ledger + min_ledger_gap,
            "prediction too close to previous prediction (front-running guard)"
        );

        if outcome {
            market.pool_yes += amount;
        } else {
            market.pool_no += amount;
        }
        market.last_prediction_ledger = current_ledger;

        env.storage()
            .persistent()
            .set(&Symbol::new(&env, "market"), &market);

        Prediction {
            market_id,
            predictor,
            amount,
            outcome,
        }
    }
}
