//! Integration tests for fee tier transitions (#2169).
//!
//! Uses the tier schedule from `fee_tiers_test.rs::test_fee_tier_treasury_intake`:
//!
//! | Pool total stake | Fee            |
//! |------------------|----------------|
//! | `< 1_000`        | base, 300 bps  |
//! | `>= 1_000`       | tier 1, 100 bps|
//! | `>= 5_000`       | tier 2, 50 bps |
//!
//! and checks fee selection at every tier boundary, fee changes while a pool
//! is live (tier reconfiguration, base-fee timelock, stakes crossing a
//! threshold) and that the treasury accumulates exactly the fees charged.
//!
//! The fee is locked in at resolution from the pool's final `total_stake`, so
//! amounts are chosen so the protocol-favouring fee rounding is exact where
//! payouts are asserted.

#![cfg(test)]

use crate::test::{setup, ROLE_ADMIN};
use crate::{FeeTier, PoolConfig, PredifiContractClient};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger as _},
    token, Address, Env, String, Vec,
};

const BASE_FEE_BPS: u32 = 300;
const TIER1_THRESHOLD: i128 = 1_000;
const TIER1_FEE_BPS: u32 = 100;
const TIER2_THRESHOLD: i128 = 5_000;
const TIER2_FEE_BPS: u32 = 50;

/// Pool duration used for every pool (above the 3_600s minimum).
const POOL_DURATION: u64 = 4_000;

struct Ctx<'a> {
    env: Env,
    client: PredifiContractClient<'a>,
    token: Address,
    token_client: token::Client<'a>,
    token_admin: token::StellarAssetClient<'a>,
    admin: Address,
    operator: Address,
    creator: Address,
}

/// Contract with a 300 bps base fee (applied through the timelock) and the
/// two-tier schedule above.
fn ctx(env: &Env) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = 1_000);

    let (ac_client, client, token, token_client, token_admin, _treasury, operator, creator) =
        setup(env);
    let admin = Address::generate(env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);

    let c = Ctx {
        env: env.clone(),
        client,
        token,
        token_client,
        token_admin,
        admin,
        operator,
        creator,
    };
    set_base_fee(&c, BASE_FEE_BPS);
    set_tiers(
        &c,
        &[
            (TIER1_THRESHOLD, TIER1_FEE_BPS),
            (TIER2_THRESHOLD, TIER2_FEE_BPS),
        ],
    );
    c
}

fn now(c: &Ctx) -> u64 {
    c.env.ledger().timestamp()
}

fn set_time(c: &Ctx, t: u64) {
    c.env.ledger().with_mut(|li| li.timestamp = t);
}

/// Queues and applies a base fee change, advancing past the timelock.
fn set_base_fee(c: &Ctx, fee_bps: u32) {
    c.client.set_fee_bps(&c.admin, &fee_bps);
    set_time(c, now(c) + crate::FEE_CHANGE_TIMELOCK_SECONDS + 1);
    c.client.apply_fee_bps(&c.admin);
}

fn set_tiers(c: &Ctx, tiers: &[(i128, u32)]) {
    let mut v: Vec<FeeTier> = Vec::new(&c.env);
    for (stake_threshold, fee_bps) in tiers {
        v.push_back(FeeTier {
            stake_threshold: *stake_threshold,
            fee_bps: *fee_bps,
        });
    }
    c.client.set_fee_tiers(&c.admin, &v);
}

/// Creates a pool and returns `(pool_id, end_time)`.
fn new_pool(c: &Ctx) -> (u64, u64) {
    let end_time = now(c) + POOL_DURATION;
    let pool_id = c.client.create_pool(
        &c.creator,
        &end_time,
        &c.token,
        &2u32,
        &symbol_short!("Tech"),
        &PoolConfig {
            start_time: 0,
            description: String::from_str(&c.env, "Fee tier integration pool"),
            metadata_url: String::from_str(&c.env, "ipfs://fee-tier-integration"),
            min_stake: 1i128,
            max_stake: 0i128,
            max_total_stake: 0i128,
            min_total_stake: 1i128,
            initial_liquidity: 0i128,
            required_resolutions: 1u32,
            private: false,
            whitelist_key: None,
            outcome_descriptions: soroban_sdk::vec![
                &c.env,
                String::from_str(&c.env, "No"),
                String::from_str(&c.env, "Yes"),
            ],
        },
    );
    (pool_id, end_time)
}

/// Mints `amount` to a fresh bettor and stakes it on `outcome`.
fn stake(c: &Ctx, pool_id: u64, amount: i128, outcome: u32) -> Address {
    let bettor = Address::generate(&c.env);
    c.token_admin.mint(&bettor, &amount);
    c.client
        .place_prediction(&bettor, &pool_id, &amount, &outcome, &None, &None);
    bettor
}

/// Resolves `pool_id` to outcome 0 once its end time has passed and returns
/// the fee locked in for the pool.
fn resolve(c: &Ctx, pool_id: u64, end_time: u64) -> u32 {
    if now(c) <= end_time {
        set_time(c, end_time + 1);
    }
    c.client.resolve_pool(&c.operator, &pool_id, &0u32);
    c.client.get_pool(&pool_id).fee_bps
}

/// Single-winner pool: stakes `amount` on outcome 0, resolves, claims.
/// Returns `(fee_bps, winnings)`.
fn single_winner_pool(c: &Ctx, amount: i128) -> (u32, i128) {
    let (pool_id, end_time) = new_pool(c);
    let bettor = stake(c, pool_id, amount, 0);
    let fee_bps = resolve(c, pool_id, end_time);
    let winnings = c.client.claim_winnings(&bettor, &pool_id);
    (fee_bps, winnings)
}

fn fee_of(amount: i128, fee_bps: u32) -> i128 {
    amount * fee_bps as i128 / 10_000
}

// ── Tier selection at each boundary ────────────────────────────────────────────

#[test]
fn test_fee_selected_at_every_tier_boundary() {
    let env = Env::default();
    let c = ctx(&env);

    let cases: [(i128, u32); 7] = [
        (1, BASE_FEE_BPS),
        (TIER1_THRESHOLD - 1, BASE_FEE_BPS),
        (TIER1_THRESHOLD, TIER1_FEE_BPS),
        (TIER1_THRESHOLD + 1, TIER1_FEE_BPS),
        (TIER2_THRESHOLD - 1, TIER1_FEE_BPS),
        (TIER2_THRESHOLD, TIER2_FEE_BPS),
        (TIER2_THRESHOLD * 100, TIER2_FEE_BPS),
    ];

    for (amount, expected_bps) in cases {
        let (pool_id, end_time) = new_pool(&c);
        stake(&c, pool_id, amount, 0);
        assert_eq!(
            resolve(&c, pool_id, end_time),
            expected_bps,
            "total stake {} should pay {} bps",
            amount,
            expected_bps
        );
    }
}

#[test]
fn test_payouts_reflect_the_tier_fee() {
    let env = Env::default();
    let c = ctx(&env);

    // Amounts chosen so `amount * bps` is divisible by 10_000.
    for (amount, expected_bps) in [
        (900i128, BASE_FEE_BPS),
        (2_000i128, TIER1_FEE_BPS),
        (6_000i128, TIER2_FEE_BPS),
    ] {
        let (fee_bps, winnings) = single_winner_pool(&c, amount);
        assert_eq!(fee_bps, expected_bps);
        assert_eq!(winnings, amount - fee_of(amount, expected_bps));
    }
}

#[test]
fn test_fee_uses_total_stake_across_both_outcomes() {
    let env = Env::default();
    let c = ctx(&env);

    // Each side alone is below tier 1, together they reach it.
    let (pool_id, end_time) = new_pool(&c);
    let winner = stake(&c, pool_id, 600, 0);
    stake(&c, pool_id, 400, 1);

    assert_eq!(resolve(&c, pool_id, end_time), TIER1_FEE_BPS);

    // Winner receives the whole 1_000 pot minus 1%.
    assert_eq!(c.client.claim_winnings(&winner, &pool_id), 990);
}

// ── Fee changes while a pool is live ───────────────────────────────────────────

#[test]
fn test_later_stakes_crossing_a_threshold_move_the_pool_into_the_next_tier() {
    let env = Env::default();
    let c = ctx(&env);

    let (pool_id, end_time) = new_pool(&c);
    let a = stake(&c, pool_id, 800, 0); // base tier so far
    let b = stake(&c, pool_id, 1_200, 0); // 2_000 total → tier 1
    let d = stake(&c, pool_id, 4_000, 0); // 6_000 total → tier 2

    assert_eq!(resolve(&c, pool_id, end_time), TIER2_FEE_BPS);

    // payout pool = 6_000 - 30 = 5_970, shared pro rata.
    assert_eq!(c.client.claim_winnings(&a, &pool_id), 796);
    assert_eq!(c.client.claim_winnings(&b, &pool_id), 1_194);
    assert_eq!(c.client.claim_winnings(&d, &pool_id), 3_980);
    assert_eq!(c.token_client.balance(&c.client.address), 30);
}

#[test]
fn test_tier_reconfiguration_before_resolution_applies_new_schedule() {
    let env = Env::default();
    let c = ctx(&env);

    let (pool_id, end_time) = new_pool(&c);
    let bettor = stake(&c, pool_id, 2_000, 0);

    // Admin raises tier 1 to 200 bps while the pool is still live.
    set_tiers(&c, &[(TIER1_THRESHOLD, 200), (TIER2_THRESHOLD, TIER2_FEE_BPS)]);

    assert_eq!(resolve(&c, pool_id, end_time), 200);
    assert_eq!(c.client.claim_winnings(&bettor, &pool_id), 2_000 - 40);
}

#[test]
fn test_tier_reconfiguration_after_resolution_does_not_change_locked_fee() {
    let env = Env::default();
    let c = ctx(&env);

    let (pool_id, end_time) = new_pool(&c);
    let bettor = stake(&c, pool_id, 2_000, 0);
    assert_eq!(resolve(&c, pool_id, end_time), TIER1_FEE_BPS);

    // Changing the schedule after resolution must not affect the payout.
    set_tiers(&c, &[(TIER1_THRESHOLD, 1_000)]);

    assert_eq!(c.client.get_pool(&pool_id).fee_bps, TIER1_FEE_BPS);
    assert_eq!(c.client.claim_winnings(&bettor, &pool_id), 1_980);
}

#[test]
fn test_clearing_tiers_mid_pool_falls_back_to_base_fee() {
    let env = Env::default();
    let c = ctx(&env);

    let (pool_id, end_time) = new_pool(&c);
    let bettor = stake(&c, pool_id, 6_000, 0);

    set_tiers(&c, &[]);

    assert_eq!(resolve(&c, pool_id, end_time), BASE_FEE_BPS);
    assert_eq!(c.client.claim_winnings(&bettor, &pool_id), 6_000 - 180);
}

#[test]
fn test_base_fee_change_mid_pool_applies_only_below_tiers() {
    let env = Env::default();
    let c = ctx(&env);

    let (low_pool, _) = new_pool(&c);
    let (high_pool, _) = new_pool(&c);
    let low = stake(&c, low_pool, 500, 0);
    let high = stake(&c, high_pool, 2_000, 0);

    // Base fee moves 300 → 500 bps through the timelock while both pools are
    // live (the timelock is far longer than the pool duration).
    set_base_fee(&c, 500);

    c.client.resolve_pool(&c.operator, &low_pool, &0u32);
    c.client.resolve_pool(&c.operator, &high_pool, &0u32);

    // Below tier 1 → new base fee; tier 1 pool is unaffected.
    assert_eq!(c.client.get_pool(&low_pool).fee_bps, 500);
    assert_eq!(c.client.get_pool(&high_pool).fee_bps, TIER1_FEE_BPS);
    assert_eq!(c.client.claim_winnings(&low, &low_pool), 475);
    assert_eq!(c.client.claim_winnings(&high, &high_pool), 1_980);
}

// ── Treasury accumulation ──────────────────────────────────────────────────────

#[test]
fn test_treasury_accumulates_exact_fees_across_tiers_and_is_withdrawable() {
    let env = Env::default();
    let c = ctx(&env);

    let mut expected_fees = 0i128;
    for (amount, bps) in [
        (900i128, BASE_FEE_BPS),   // 27
        (1_000i128, TIER1_FEE_BPS), // 10
        (4_000i128, TIER1_FEE_BPS), // 40
        (5_000i128, TIER2_FEE_BPS), // 25
        (40_000i128, TIER2_FEE_BPS), // 200
    ] {
        let (fee_bps, winnings) = single_winner_pool(&c, amount);
        assert_eq!(fee_bps, bps);
        let fee = fee_of(amount, bps);
        assert_eq!(winnings, amount - fee);
        expected_fees += fee;

        // Contract balance after each claim equals the running fee total.
        assert_eq!(c.token_client.balance(&c.client.address), expected_fees);
    }
    assert_eq!(expected_fees, 302);

    let recipient = Address::generate(&c.env);
    c.client
        .withdraw_treasury(&c.admin, &c.token, &expected_fees, &recipient);
    assert_eq!(c.token_client.balance(&recipient), expected_fees);
    assert_eq!(c.token_client.balance(&c.client.address), 0);
}
