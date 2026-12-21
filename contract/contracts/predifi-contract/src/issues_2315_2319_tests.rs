//! Tests for #2319 (smart contract circuit breaker for emergency pauses)
//! and #2315 (real-time bidding system for premium seat upgrades).

#![cfg(test)]

use crate::test::{ROLE_ADMIN, ROLE_OPERATOR};
use crate::{PoolConfig, PredifiContractClient, PredifiError, UpgradeAuctionStatus};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    token, vec, Address, Env, String,
};

struct Ctx<'a> {
    client: PredifiContractClient<'a>,
    admin1: Address,
    admin2: Address,
    operator: Address,
    creator: Address,
    treasury: Address,
    token_addr: Address,
    token: token::Client<'a>,
    token_admin: token::StellarAssetClient<'a>,
}

fn ctx(env: &Env) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = 1_000);
    let (ac, client, token_addr, token, token_admin, treasury, operator, creator) =
        crate::test::setup(env);
    let admin1 = Address::generate(env);
    let admin2 = Address::generate(env);
    ac.grant_role(&admin1, &ROLE_ADMIN);
    ac.grant_role(&admin2, &ROLE_ADMIN);
    ac.grant_role(&operator, &ROLE_OPERATOR);
    Ctx {
        client,
        admin1,
        admin2,
        operator,
        creator,
        treasury,
        token_addr,
        token,
        token_admin,
    }
}

fn make_pool(env: &Env, c: &Ctx) -> u64 {
    c.client.create_pool(
        &c.creator,
        &5_000u64,
        &c.token_addr,
        &2u32,
        &symbol_short!("Tech"),
        &PoolConfig {
            start_time: 0,
            description: String::from_str(env, "pool"),
            metadata_url: String::from_str(env, "ipfs://x"),
            min_stake: 1i128,
            max_stake: 0i128,
            max_total_stake: 0i128,
            min_total_stake: 1i128,
            initial_liquidity: 0i128,
            required_resolutions: 1u32,
            private: false,
            whitelist_key: None,
            outcome_descriptions: vec![
                env,
                String::from_str(env, "No"),
                String::from_str(env, "Yes"),
            ],
        },
    )
}

fn text(env: &Env, s: &str) -> String {
    String::from_str(env, s)
}

// ── #2319: Circuit breaker ───────────────────────────────────────────────────

#[test]
fn circuit_breaker_manual_activation_halts_operations_and_requires_multisig_resume() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let user = Address::generate(&env);
    c.token_admin.mint(&user, &1_000i128);

    // Operator activates emergency circuit breaker.
    c.client
        .activate_circuit_breaker(&c.operator, &text(&env, "suspicious spike"));
    assert!(c.client.is_contract_paused());

    let status = c.client.get_circuit_breaker_status();
    assert!(status.active);
    assert_eq!(status.activated_by, Some(c.operator.clone()));

    // Operations (ticket/prediction purchases) are blocked while tripped.
    assert_eq!(
        c.client
            .try_place_prediction(&user, &pool, &100i128, &0u32, &None, &None),
        Err(Ok(PredifiError::ContractPaused))
    );

    // Second activation while already active fails.
    assert_eq!(
        c.client
            .try_activate_circuit_breaker(&c.admin1, &text(&env, "again")),
        Err(Ok(PredifiError::ContractPaused))
    );

    // First admin approval is recorded but does NOT resume yet (default threshold = 2).
    assert!(!c.client.resume_operations(&c.admin1));
    assert!(c.client.is_contract_paused());

    // Duplicate approval from the same admin is rejected.
    assert_eq!(
        c.client.try_resume_operations(&c.admin1),
        Err(Ok(PredifiError::InvalidData))
    );

    // Second distinct admin satisfies multi-sig quorum and resumes operations.
    assert!(c.client.resume_operations(&c.admin2));
    assert!(!c.client.is_contract_paused());
    assert!(!c.client.get_circuit_breaker_status().active);

    // Predictions work again after resume.
    c.client
        .place_prediction(&user, &pool, &100i128, &0u32, &None, &None);
}

#[test]
fn circuit_breaker_unauthorized_caller_cannot_activate_or_resume() {
    let env = Env::default();
    let c = ctx(&env);
    let outsider = Address::generate(&env);

    assert_eq!(
        c.client
            .try_activate_circuit_breaker(&outsider, &text(&env, "attack")),
        Err(Ok(PredifiError::Unauthorized))
    );

    c.client
        .activate_circuit_breaker(&c.admin1, &text(&env, "incident"));

    assert_eq!(
        c.client.try_resume_operations(&outsider),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client.try_resume_operations(&c.operator),
        Err(Ok(PredifiError::Unauthorized))
    );
}

#[test]
#[should_panic(expected = "Circuit breaker active")]
fn circuit_breaker_blocks_single_admin_unpause_bypass() {
    let env = Env::default();
    let c = ctx(&env);
    c.client
        .activate_circuit_breaker(&c.admin1, &text(&env, "anomaly"));
    c.client.unpause(&c.admin1);
}

#[test]
fn check_anomaly_threshold_trips_on_volume_and_tx_count_and_resets_window() {
    let env = Env::default();
    let c = ctx(&env);

    c.client
        .configure_circuit_breaker(&c.admin1, &60u64, &500i128, &3u32, &2u32);

    // Within limits.
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &200i128));
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &200i128));
    assert!(!c.client.is_contract_paused());

    // Advance past window -> counters reset, so 200 more does not trip.
    env.ledger().with_mut(|li| li.timestamp = 1_100);
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &200i128));
    assert!(!c.client.is_contract_paused());

    // Exceed volume threshold within the same window -> trips circuit breaker!
    assert!(c.client.check_anomaly_threshold(&c.admin1, &400i128));
    assert!(c.client.is_contract_paused());
    assert!(c.client.get_circuit_breaker_status().active);

    // Negative amounts are rejected.
    assert_eq!(
        c.client.try_check_anomaly_threshold(&c.admin1, &-1i128),
        Err(Ok(PredifiError::InvalidAmount))
    );

    // Multi-sig resume resets the anomaly window.
    assert!(!c.client.resume_operations(&c.admin1));
    assert!(c.client.resume_operations(&c.admin2));
    assert!(!c.client.is_contract_paused());

    // Now test transaction-count threshold (> 3 tx in window).
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &10i128));
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &10i128));
    assert!(!c.client.check_anomaly_threshold(&c.admin1, &10i128));
    assert!(c.client.check_anomaly_threshold(&c.admin1, &10i128));
    assert!(c.client.is_contract_paused());
}

// ── #2315: Real-time upgrade bidding ─────────────────────────────────────────

#[test]
fn upgrade_auction_full_lifecycle_outbid_refund_and_finalize() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let outsider = Address::generate(&env);
    c.token_admin.mint(&alice, &1_000i128);
    c.token_admin.mint(&bob, &1_000i128);
    c.token_admin.mint(&outsider, &1_000i128);

    // Alice and Bob hold tickets/predictions in the pool; outsider does not.
    c.client
        .place_prediction(&alice, &pool, &100i128, &0u32, &None, &None);
    c.client
        .place_prediction(&bob, &pool, &100i128, &1u32, &None, &None);

    let auction_id = c.client.open_upgrade_auction(
        &c.creator,
        &pool,
        &text(&env, "VIP Box A"),
        &200i128,
        &50i128,
        &4_000u64,
    );

    // Non-ticket-holder cannot bid.
    assert_eq!(
        c.client
            .try_place_upgrade_bid(&outsider, &auction_id, &200i128),
        Err(Ok(PredifiError::Unauthorized))
    );

    // Bid below min_bid is rejected.
    assert_eq!(
        c.client
            .try_place_upgrade_bid(&alice, &auction_id, &150i128),
        Err(Ok(PredifiError::InvalidAmount))
    );

    // Alice places opening bid of 200.
    c.client.place_upgrade_bid(&alice, &auction_id, &200i128);
    assert_eq!(c.token.balance(&alice), 700); // 1000 - 100 stake - 200 bid

    // Bob's bid must beat 200 + 50 = 250.
    assert_eq!(
        c.client.try_place_upgrade_bid(&bob, &auction_id, &240i128),
        Err(Ok(PredifiError::InvalidAmount))
    );

    // Bob bids 300 -> Alice is immediately refunded 200.
    c.client.place_upgrade_bid(&bob, &auction_id, &300i128);
    assert_eq!(c.token.balance(&alice), 900);
    assert_eq!(c.token.balance(&bob), 600);

    // Bob raises his own bid to 360 -> only delta (60) transferred.
    c.client.place_upgrade_bid(&bob, &auction_id, &360i128);
    assert_eq!(c.token.balance(&bob), 540);

    // Transparent bid history recorded all 3 accepted bids.
    let bids = c.client.get_upgrade_bids(&auction_id);
    assert_eq!(bids.len(), 3);
    assert_eq!(bids.get(2).unwrap().amount, 360);

    // Cannot finalize before end_time.
    assert_eq!(
        c.client.try_finalize_winning_bid(&c.creator, &auction_id),
        Err(Ok(PredifiError::TimeConstraintError))
    );

    // Advance past auction end_time -> bidding closed, finalization succeeds.
    env.ledger().with_mut(|li| li.timestamp = 4_000);
    assert_eq!(
        c.client
            .try_place_upgrade_bid(&alice, &auction_id, &500i128),
        Err(Ok(PredifiError::TimeConstraintError))
    );

    let creator_before = c.token.balance(&c.creator);
    let treasury_before = c.token.balance(&c.treasury);
    let winner = c.client.finalize_winning_bid(&c.creator, &auction_id);
    assert_eq!(winner, Some(bob.clone()));

    let auction = c.client.get_upgrade_auction(&auction_id);
    assert_eq!(auction.status, UpgradeAuctionStatus::Finalized);
    assert_eq!(
        (c.token.balance(&c.creator) - creator_before)
            + (c.token.balance(&c.treasury) - treasury_before),
        360
    );

    // Double finalization is rejected.
    assert_eq!(
        c.client.try_finalize_winning_bid(&c.creator, &auction_id),
        Err(Ok(PredifiError::InvalidPoolState))
    );
}

#[test]
fn upgrade_auction_validation_and_no_bids_finalization() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let outsider = Address::generate(&env);

    // Unauthorized caller cannot open an auction.
    assert_eq!(
        c.client.try_open_upgrade_auction(
            &outsider,
            &pool,
            &text(&env, "Front Row"),
            &100i128,
            &10i128,
            &3_000u64,
        ),
        Err(Ok(PredifiError::Unauthorized))
    );

    // Auction end_time cannot exceed pool.end_time (5_000).
    assert_eq!(
        c.client.try_open_upgrade_auction(
            &c.creator,
            &pool,
            &text(&env, "Front Row"),
            &100i128,
            &10i128,
            &6_000u64,
        ),
        Err(Ok(PredifiError::InvalidTimestamp))
    );

    // Open valid auction and finalize with zero bids.
    let auction_id = c.client.open_upgrade_auction(
        &c.admin1,
        &pool,
        &text(&env, "Front Row"),
        &100i128,
        &10i128,
        &3_000u64,
    );
    env.ledger().with_mut(|li| li.timestamp = 3_001);
    assert_eq!(c.client.finalize_winning_bid(&c.admin1, &auction_id), None);
}
