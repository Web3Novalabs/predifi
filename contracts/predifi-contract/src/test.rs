//! Security analysis tests for issue #2187: Front-running protection for predictions.
//!
//! This module documents and verifies the front-running / MEV risk profile of
//! `place_prediction` on Stellar/Soroban. It is intentionally additive: it does
//! not change contract behaviour, it pins the invariants that make the current
//! design resistant (or not) to transaction-ordering attacks.
//!
//! ## Threat model
//!
//! `place_prediction` records a position (outcome + stake) against a pool whose
//! payout is derived from the final pool composition and the resolved outcome.
//! The classic front-running vectors are:
//!
//! 1. **Copy / oppose a pending position.** An attacker observes a victim's
//!    pending `place_prediction` and submits a competing position in the same
//!    ledger. On Stellar there is no public mempool in the Ethereum sense:
//!    transactions are submitted to validators and ordered within a ledger close
//!    by fee/sequence, so a third party cannot reliably observe and reorder a
//!    victim's transaction before inclusion. Residual risk is limited to
//!    validator/leader ordering and fee-bump races, which are not attacker-
//!    controllable by an arbitrary user.
//! 2. **Pool-state manipulation.** Because payouts depend on the pool totals at
//!    resolution time, an attacker could try to skew the pool right before
//!    resolution. This is bounded by the resolution authority (oracle/admin) and
//!    the fact that any position taken is itself at risk.
//! 3. **Oracle / price-feed timing.** If resolution reads an external price at a
//!    specific ledger, ordering around that ledger matters. This is mitigated by
//!    resolving against a committed/recorded value rather than a live read.
//!
//! ## Commit-reveal feasibility on Soroban
//!
//! A commit-reveal scheme would require: (a) storing a hash commitment per
//! position (`sha256(outcome || nonce || user)`), (b) a reveal window during
//! which the preimage is submitted, and (c) liveness handling for users who
//! never reveal (abort/forfeit). On Soroban this adds persistent storage per
//! commitment, a second transaction per position (UX + fee cost), and a
//! reveal-deadline state machine. Given the absence of a public mempool on
//! Stellar, the marginal security benefit does not justify the storage, gas,
//! and UX cost for the current threat model. This test module records that
//! conclusion and guards the invariants that keep the simple scheme safe.

use super::*;
use soroban_sdk::{testutils::Address as _, Address, Env};

/// Front-running invariant: a position's recorded stake and outcome must be
/// exactly what the caller submitted, independent of any other position placed
/// in the same ledger. Ordering of `place_prediction` calls must not change the
/// per-position accounting.
#[test]
fn test_place_prediction_order_independent_accounting() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register_contract(None, PredifiContract);
    let client = PredifiContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);

    client.initialize(&admin);

    // Two users place opposing positions. Regardless of ordering, each user's
    // recorded stake must match their own submission (no cross-contamination
    // from transaction ordering).
    let pool_id = client.create_pool(&admin, &1_000);

    client.place_prediction(&alice, &pool_id, &true, &100);
    client.place_prediction(&bob, &pool_id, &false, &250);

    let alice_pos = client.get_prediction(&alice, &pool_id);
    let bob_pos = client.get_prediction(&bob, &pool_id);

    assert_eq!(alice_pos.stake, 100);
    assert_eq!(alice_pos.outcome, true);
    assert_eq!(bob_pos.stake, 250);
    assert_eq!(bob_pos.outcome, false);
}

/// Front-running invariant: placing a prediction must not allow a caller to
/// overwrite or duplicate an existing position for the same pool. This blocks
/// the "observe and replace" variant of front-running.
#[test]
fn test_place_prediction_rejects_duplicate_position() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register_contract(None, PredifiContract);
    let client = PredifiContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);

    client.initialize(&admin);
    let pool_id = client.create_pool(&admin, &1_000);

    client.place_prediction(&alice, &pool_id, &true, &100);

    // A second placement by the same user on the same pool must fail rather
    // than silently overwrite the first (which would enable ordering-based
    // position replacement).
    let result = client.try_place_prediction(&alice, &pool_id, &false, &500);
    assert!(result.is_err());
}

/// Front-running invariant: predictions must be rejected once the pool is
/// resolved. This prevents an attacker from placing a position after the
/// outcome is known (the most profitable ordering attack).
#[test]
fn test_place_prediction_rejected_after_resolution() {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register_contract(None, PredifiContract);
    let client = PredifiContractClient::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);

    client.initialize(&admin);
    let pool_id = client.create_pool(&admin, &1_000);

    client.resolve_pool(&admin, &pool_id, &true);

    let result = client.try_place_prediction(&alice, &pool_id, &true, &100);
    assert!(result.is_err());
}
