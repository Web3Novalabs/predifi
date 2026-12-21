//! Integration tests for price feed / oracle interactions during pool
//! resolution (#2170).
//!
//! Covers:
//! - multiple oracle sources feeding the same and different pairs,
//! - staleness handling (`max_price_age`, `expires_at`) and recovery,
//! - price feed failure scenarios (missing config/feed, unauthorised oracle,
//!   deviation and confidence rejections),
//! - resolution correctness across comparison operators and tolerances,
//! - an end-to-end stake → price resolution → claim flow.

#![cfg(test)]

use crate::test::{setup, ROLE_ADMIN};
use crate::{MarketState, PoolConfig, PredifiContractClient, PredifiError};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger as _},
    token, Address, Env, String, Symbol,
};

/// Ledger time when pools are created.
const NOW: u64 = 1_000;
/// Pool end time; `setup` configures a zero resolution delay.
const END: u64 = 5_000;
/// Ledger time used for resolution (after `END`).
const RESOLVE_AT: u64 = 8_600;
/// Oracle `max_price_age` used by most tests.
const MAX_AGE: u64 = 1_000;

/// Comparison operators accepted by `set_price_condition`.
const OP_EQUAL: u32 = 0;
const OP_GREATER: u32 = 1;
const OP_LESS: u32 = 2;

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

/// Deploys the contract via `test::setup` and grants an admin. `Env` is
/// reference-counted, so the stored clone shares state with `env`.
fn ctx(env: &Env) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = NOW);

    let (ac_client, client, token, token_client, token_admin, _treasury, operator, creator) =
        setup(env);
    let admin = Address::generate(env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);

    Ctx {
        env: env.clone(),
        client,
        token,
        token_client,
        token_admin,
        admin,
        operator,
        creator,
    }
}

fn init_oracle(c: &Ctx, max_age: u64) {
    c.client
        .init_oracle(&c.admin, &Address::generate(&c.env), &max_age, &500u32);
}

fn add_oracle(c: &Ctx) -> Address {
    let oracle = Address::generate(&c.env);
    c.client.add_oracle(&c.admin, &oracle);
    oracle
}

fn create_pool(c: &Ctx) -> u64 {
    c.client.create_pool(
        &c.creator,
        &END,
        &c.token,
        &2u32,
        &symbol_short!("Finance"),
        &PoolConfig {
            start_time: NOW,
            description: String::from_str(&c.env, "Price feed integration"),
            metadata_url: String::from_str(&c.env, "ipfs://price-feed-integration"),
            min_stake: 1i128,
            max_stake: 0i128,
            max_total_stake: 0,
            min_total_stake: 1,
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
    )
}

fn set_time(c: &Ctx, t: u64) {
    c.env.ledger().with_mut(|li| li.timestamp = t);
}

/// Publishes `price` for `pair` with a timestamp one second before the current
/// ledger time and a generous expiry.
fn push_price(c: &Ctx, oracle: &Address, pair: &Symbol, price: i128) {
    let now = c.env.ledger().timestamp();
    c.client
        .update_price_feed(oracle, pair, &price, &1i128, &(now - 1), &(now + 100_000));
}

fn assert_resolved(c: &Ctx, pool_id: u64, outcome: u32) {
    let pool = c.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, outcome);
}

// ── Multiple oracle sources ────────────────────────────────────────────────────

#[test]
fn test_two_oracles_feed_independent_pairs_and_each_pool_resolves_from_its_own_feed() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle_a = add_oracle(&c);
    let oracle_b = add_oracle(&c);

    let eth = Symbol::new(&c.env, "ETHUSD");
    let btc = Symbol::new(&c.env, "BTCUSD");

    let eth_pool = create_pool(&c);
    let btc_pool = create_pool(&c);
    // ETH pool: "Yes" if ETH > 2_000. BTC pool: "Yes" if BTC < 50_000.
    c.client
        .set_price_condition(&c.operator, &eth_pool, &eth, &2_000i128, &OP_GREATER, &0u32);
    c.client
        .set_price_condition(&c.operator, &btc_pool, &btc, &50_000i128, &OP_LESS, &0u32);

    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle_a, &eth, 2_500);
    push_price(&c, &oracle_b, &btc, 60_000);

    c.client.resolve_pool_from_price(&eth_pool);
    c.client.resolve_pool_from_price(&btc_pool);

    assert_resolved(&c, eth_pool, 1); // 2_500 > 2_000
    assert_resolved(&c, btc_pool, 0); // 60_000 is not < 50_000
}

#[test]
fn test_latest_update_from_a_second_oracle_wins_for_shared_pair() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle_a = add_oracle(&c);
    let oracle_b = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    // Oracle A reports above target, then oracle B reports a newer price below it.
    set_time(&c, RESOLVE_AT - 10);
    push_price(&c, &oracle_a, &eth, 2_100);
    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle_b, &eth, 1_900);

    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 0);
}

#[test]
fn test_out_of_order_update_from_second_oracle_does_not_change_resolution() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle_a = add_oracle(&c);
    let oracle_b = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle_a, &eth, 2_400);
    // Oracle B submits a delayed (older) observation that would flip the outcome.
    let stale = c.client.try_update_price_feed(
        &oracle_b,
        &eth,
        &1_500i128,
        &1i128,
        &(RESOLVE_AT - 50),
        &(RESOLVE_AT + 100_000),
    );
    assert_eq!(stale, Err(Ok(PredifiError::InvalidData)));

    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 1);
}

// ── Staleness handling ─────────────────────────────────────────────────────────

#[test]
fn test_price_older_than_max_age_is_rejected_as_stale() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, 2_000);
    push_price(&c, &oracle, &eth, 2_500); // timestamp 1_999

    // 8_600 > 1_999 + 1_000 → stale.
    set_time(&c, RESOLVE_AT);
    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::PriceStale)));
    assert_eq!(c.client.get_pool(&pool_id).state, MarketState::Active);
}

#[test]
fn test_price_exactly_at_max_age_is_still_fresh() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT - MAX_AGE + 1);
    push_price(&c, &oracle, &eth, 2_500); // timestamp RESOLVE_AT - MAX_AGE

    set_time(&c, RESOLVE_AT);
    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 1);
}

#[test]
fn test_expired_price_is_rejected_as_invalid() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, 100_000);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT - 100);
    c.client.update_price_feed(
        &oracle,
        &eth,
        &2_500i128,
        &1i128,
        &(RESOLVE_AT - 101),
        &(RESOLVE_AT - 1),
    );

    set_time(&c, RESOLVE_AT);
    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::PriceDataInvalid)));
}

#[test]
fn test_stale_feed_recovers_after_fresh_update() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, 2_000);
    push_price(&c, &oracle, &eth, 1_800);

    set_time(&c, RESOLVE_AT);
    assert_eq!(
        c.client.try_resolve_pool_from_price(&pool_id),
        Err(Ok(PredifiError::PriceStale))
    );

    // A fresh observation unblocks resolution and is the one that counts.
    push_price(&c, &oracle, &eth, 2_200);
    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 1);
}

// ── Failure scenarios ──────────────────────────────────────────────────────────

#[test]
fn test_resolution_without_oracle_config_fails() {
    let env = Env::default();
    let c = ctx(&env);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle, &eth, 2_500);

    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::OracleNotInitialized)));
}

#[test]
fn test_resolution_with_no_feed_for_pair_fails() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT);
    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::PriceFeedNotFound)));
}

#[test]
fn test_non_whitelisted_oracle_cannot_update_feed() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let rogue = Address::generate(&c.env);
    let eth = Symbol::new(&c.env, "ETHUSD");

    set_time(&c, RESOLVE_AT);
    let result = c.client.try_update_price_feed(
        &rogue,
        &eth,
        &2_500i128,
        &1i128,
        &(RESOLVE_AT - 1),
        &(RESOLVE_AT + 1_000),
    );
    assert_eq!(result, Err(Ok(PredifiError::Unauthorized)));
}

#[test]
fn test_removed_oracle_can_no_longer_update_feed() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    set_time(&c, RESOLVE_AT - 10);
    push_price(&c, &oracle, &eth, 2_000);

    c.client.remove_oracle(&c.admin, &oracle);
    set_time(&c, RESOLVE_AT);
    let result = c.client.try_update_price_feed(
        &oracle,
        &eth,
        &2_100i128,
        &1i128,
        &(RESOLVE_AT - 1),
        &(RESOLVE_AT + 1_000),
    );
    assert_eq!(result, Err(Ok(PredifiError::Unauthorized)));
}

#[test]
fn test_excessive_price_deviation_is_rejected_and_previous_price_used() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT - 10);
    push_price(&c, &oracle, &eth, 1_000);

    // > 5x jump is treated as manipulation.
    set_time(&c, RESOLVE_AT);
    let result = c.client.try_update_price_feed(
        &oracle,
        &eth,
        &6_000i128,
        &1i128,
        &(RESOLVE_AT - 1),
        &(RESOLVE_AT + 1_000),
    );
    assert_eq!(result, Err(Ok(PredifiError::InvalidData)));

    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 0); // still resolved against 1_000
}

#[test]
fn test_wide_confidence_interval_is_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    set_time(&c, RESOLVE_AT);
    // confidence / price = 10% > 5% limit.
    let result = c.client.try_update_price_feed(
        &oracle,
        &eth,
        &2_000i128,
        &200i128,
        &(RESOLVE_AT - 1),
        &(RESOLVE_AT + 1_000),
    );
    assert_eq!(result, Err(Ok(PredifiError::InvalidData)));
}

#[test]
fn test_non_positive_price_is_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    set_time(&c, RESOLVE_AT);
    let result = c.client.try_update_price_feed(
        &oracle,
        &eth,
        &0i128,
        &0i128,
        &(RESOLVE_AT - 1),
        &(RESOLVE_AT + 1_000),
    );
    assert_eq!(result, Err(Ok(PredifiError::InvalidAmount)));
}

#[test]
fn test_resolution_before_end_time_is_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, END - 10);
    push_price(&c, &oracle, &eth, 2_500);

    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::ResolutionDelayNotMet)));
}

#[test]
fn test_already_resolved_pool_cannot_be_resolved_again_from_price() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    set_time(&c, RESOLVE_AT - 10);
    push_price(&c, &oracle, &eth, 2_500);
    c.client.resolve_pool_from_price(&pool_id);

    // A new price that would flip the outcome must not re-resolve the pool.
    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle, &eth, 1_500);
    let result = c.client.try_resolve_pool_from_price(&pool_id);
    assert_eq!(result, Err(Ok(PredifiError::InvalidPoolState)));
    assert_resolved(&c, pool_id, 1);
}

// ── Resolution correctness across configurations ───────────────────────────────

/// Resolves a fresh pool with the given condition against `price` and returns
/// the outcome.
fn resolve_with(op: u32, target: i128, tolerance_bps: u32, price: i128) -> u32 {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let pair = Symbol::new(&c.env, "XLMUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &pair, &target, &op, &tolerance_bps);

    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle, &pair, price);
    c.client.resolve_pool_from_price(&pool_id);

    let pool = c.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    pool.outcome
}

#[test]
fn test_equal_operator_respects_tolerance_band() {
    // target 10_000, tolerance 1% → band [9_900, 10_100].
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 100, 10_000), 1);
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 100, 9_900), 1);
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 100, 10_100), 1);
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 100, 9_899), 0);
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 100, 10_101), 0);
}

#[test]
fn test_equal_operator_with_zero_tolerance_requires_exact_match() {
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 0, 10_000), 1);
    assert_eq!(resolve_with(OP_EQUAL, 10_000, 0, 10_001), 0);
}

#[test]
fn test_greater_operator_is_strict_above_upper_band() {
    // target 10_000, tolerance 2% → must be > 10_200.
    assert_eq!(resolve_with(OP_GREATER, 10_000, 200, 10_201), 1);
    assert_eq!(resolve_with(OP_GREATER, 10_000, 200, 10_200), 0);
    assert_eq!(resolve_with(OP_GREATER, 10_000, 0, 10_001), 1);
    assert_eq!(resolve_with(OP_GREATER, 10_000, 0, 10_000), 0);
}

#[test]
fn test_less_operator_is_strict_below_lower_band() {
    // target 10_000, tolerance 2% → must be < 9_800.
    assert_eq!(resolve_with(OP_LESS, 10_000, 200, 9_799), 1);
    assert_eq!(resolve_with(OP_LESS, 10_000, 200, 9_800), 0);
    assert_eq!(resolve_with(OP_LESS, 10_000, 0, 9_999), 1);
    assert_eq!(resolve_with(OP_LESS, 10_000, 0, 10_000), 0);
}

#[test]
fn test_invalid_condition_configuration_is_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    let pool_id = create_pool(&c);
    let pair = Symbol::new(&c.env, "XLMUSD");

    // Unknown operator.
    assert_eq!(
        c.client
            .try_set_price_condition(&c.operator, &pool_id, &pair, &1_000i128, &3u32, &0u32),
        Err(Ok(PredifiError::InvalidData))
    );
    // Tolerance above 100%.
    assert_eq!(
        c.client.try_set_price_condition(
            &c.operator,
            &pool_id,
            &pair,
            &1_000i128,
            &OP_EQUAL,
            &10_001u32
        ),
        Err(Ok(PredifiError::InvalidData))
    );
    // Non-positive target.
    assert_eq!(
        c.client
            .try_set_price_condition(&c.operator, &pool_id, &pair, &0i128, &OP_EQUAL, &0u32),
        Err(Ok(PredifiError::InvalidTargetPrice))
    );
}

// ── End to end ─────────────────────────────────────────────────────────────────

#[test]
fn test_price_resolution_pays_out_winning_side() {
    let env = Env::default();
    let c = ctx(&env);
    init_oracle(&c, MAX_AGE);
    let oracle = add_oracle(&c);
    let eth = Symbol::new(&c.env, "ETHUSD");

    let pool_id = create_pool(&c);
    c.client
        .set_price_condition(&c.operator, &pool_id, &eth, &2_000i128, &OP_GREATER, &0u32);

    let yes = Address::generate(&c.env);
    let no = Address::generate(&c.env);
    c.token_admin.mint(&yes, &1_000);
    c.token_admin.mint(&no, &1_000);
    set_time(&c, NOW + 10);
    c.client.place_prediction(&yes, &pool_id, &1_000, &1, &None, &None);
    c.client.place_prediction(&no, &pool_id, &1_000, &0, &None, &None);

    set_time(&c, RESOLVE_AT);
    push_price(&c, &oracle, &eth, 2_600);
    c.client.resolve_pool_from_price(&pool_id);
    assert_resolved(&c, pool_id, 1);

    // setup() initialises a 0% protocol fee, so the winner takes the full pot.
    let winnings = c.client.claim_winnings(&yes, &pool_id);
    assert_eq!(winnings, 2_000);
    assert_eq!(c.token_client.balance(&yes), 2_000);
    // The losing side receives nothing.
    assert_eq!(c.token_client.balance(&no), 0);
}
