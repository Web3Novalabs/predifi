#![cfg(test)]

use crate::{MarketState, PoolConfig, PredifiContract, PredifiContractClient, PredifiError};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    token, vec, Address, Env, String, Symbol,
};

mod issues_2145_2146_2147_2149_ac {
    use soroban_sdk::{contract, contractimpl, Address, Env, Symbol};

    #[contract]
    pub struct IssuesAcStub;

    #[contractimpl]
    impl IssuesAcStub {
        pub fn grant_role(env: Env, user: Address, role: u32) {
            let key = (Symbol::new(&env, "role"), user.clone(), role);
            let already: bool = env.storage().instance().get(&key).unwrap_or(false);
            env.storage().instance().set(&key, &true);
            if role == 1 && !already {
                let ck = Symbol::new(&env, "op_count");
                let c: u32 = env.storage().instance().get(&ck).unwrap_or(0);
                env.storage().instance().set(&ck, &(c + 1));
            }
        }

        pub fn has_role(env: Env, user: Address, role: u32) -> bool {
            let key = (Symbol::new(&env, "role"), user, role);
            env.storage().instance().get(&key).unwrap_or(false)
        }

        pub fn get_operator_count(env: Env) -> u32 {
            env.storage()
                .instance()
                .get(&Symbol::new(&env, "op_count"))
                .unwrap_or(0)
        }
    }
}

const ADMIN_ROLE: u32 = 0;
const OPERATOR_ROLE: u32 = 1;
const NOW: u64 = 1_000;
const END: u64 = 10_000;
const OP_EQUAL: u32 = 0;

struct Ctx<'a> {
    env: Env,
    client: PredifiContractClient<'a>,
    token: token::Client<'a>,
    token_admin: token::StellarAssetClient<'a>,
    token_address: Address,
    admin: Address,
    operator: Address,
    operator2: Address,
    creator: Address,
}

impl<'a> Ctx<'a> {
    fn config(&self, description: &str) -> PoolConfig {
        PoolConfig {
            start_time: 0,
            description: String::from_str(&self.env, description),
            metadata_url: String::from_str(&self.env, "ipfs://issues-2145-2146-2147-2149"),
            min_stake: 1i128,
            max_stake: 0i128,
            min_total_stake: 1i128,
            max_total_stake: 0i128,
            initial_liquidity: 0i128,
            required_resolutions: 1u32,
            private: false,
            whitelist_key: None,
            outcome_descriptions: vec![
                &self.env,
                String::from_str(&self.env, "No"),
                String::from_str(&self.env, "Yes"),
            ],
        }
    }

    fn create_pool(&self, end_time: u64) -> u64 {
        self.client.create_pool(
            &self.creator,
            &end_time,
            &self.token_address,
            &2u32,
            &symbol_short!("Tech"),
            &self.config("Issues 2145 2146 2147 2149"),
        )
    }

    fn stake(&self, user: &Address, pool_id: u64, amount: i128, outcome: u32) {
        self.token_admin.mint(user, &amount);
        self.client
            .place_prediction(user, &pool_id, &amount, &outcome, &None, &None);
    }

    fn set_time(&self, timestamp: u64) {
        self.env.ledger().with_mut(|li| li.timestamp = timestamp);
    }

    fn cancel(&self, pool_id: u64) {
        self.client.cancel_pool(
            &self.operator,
            &pool_id,
            &String::from_str(&self.env, "cancel"),
        );
    }

    fn resolve(&self, pool_id: u64, outcome: u32) {
        self.client.resolve_pool(&self.operator, &pool_id, &outcome);
    }

    fn init_price_oracle(&self) {
        self.client.init_oracle(
            &self.admin,
            &Address::generate(&self.env),
            &1_000u64,
            &500u32,
        );
    }

    fn add_oracle(&self) -> Address {
        let oracle = Address::generate(&self.env);
        self.client.add_oracle(&self.admin, &oracle);
        oracle
    }

    fn push_price(&self, oracle: &Address, pair: &Symbol, price: i128) {
        let now = self.env.ledger().timestamp();
        self.client
            .update_price_feed(oracle, pair, &price, &1i128, &(now - 1), &(now + 100_000));
    }
}

fn setup(env: &Env, resolution_delay: u64) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| {
        li.protocol_version = 23;
        li.timestamp = NOW;
    });

    let admin = Address::generate(env);
    let operator = Address::generate(env);
    let operator2 = Address::generate(env);
    let creator = Address::generate(env);
    let treasury = Address::generate(env);

    let ac_id = env.register(issues_2145_2146_2147_2149_ac::IssuesAcStub, ());
    let ac_client = issues_2145_2146_2147_2149_ac::IssuesAcStubClient::new(env, &ac_id);
    ac_client.grant_role(&admin, &ADMIN_ROLE);
    ac_client.grant_role(&operator, &OPERATOR_ROLE);
    ac_client.grant_role(&operator2, &OPERATOR_ROLE);

    let contract_id = env.register(PredifiContract, ());
    let client = PredifiContractClient::new(env, &contract_id);
    client.init(&ac_id, &treasury, &0u32, &resolution_delay, &3600u64, &0u32);

    let token_admin_addr = Address::generate(env);
    let token_contract = env.register_stellar_asset_contract_v2(token_admin_addr);
    let token_address = token_contract.address();
    let token = token::Client::new(env, &token_address);
    let token_admin = token::StellarAssetClient::new(env, &token_address);
    client.add_token_to_whitelist(&admin, &token_address);

    Ctx {
        env: env.clone(),
        client,
        token,
        token_admin,
        token_address,
        admin,
        operator,
        operator2,
        creator,
    }
}

// #2147 — resolve_pool

#[test]
fn test_2147_resolve_pool_with_no_predictions_succeeds() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let pool_id = ctx.create_pool(END);

    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 0);

    let pool = ctx.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, 0u32);
    assert_eq!(pool.total_stake, 0);
    assert_eq!(pool.participants_count, 0);
}

#[test]
fn test_2147_resolve_pool_when_only_one_side_has_stakes_succeeds() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let bettor = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&bettor, pool_id, 1_000, 1);
    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 1);

    let pool = ctx.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, 1u32);
    assert_eq!(ctx.client.get_outcome_stake(&pool_id, &0u32), 0);
    assert_eq!(ctx.client.get_outcome_stake(&pool_id, &1u32), 1_000);
}

#[test]
fn test_2147_resolve_pool_to_zero_stake_side_with_one_funded_side_succeeds() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let bettor = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&bettor, pool_id, 1_000, 1);
    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 0);

    let pool = ctx.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, 0u32);
    assert_eq!(pool.total_stake, 1_000);
    assert_eq!(ctx.client.get_outcome_stake(&pool_id, &0u32), 0);
    assert_eq!(ctx.client.get_outcome_stake(&pool_id, &1u32), 1_000);
}

#[test]
fn test_2147_resolve_pool_at_exact_resolution_delay_boundary() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let pool_id = ctx.create_pool(END);

    ctx.set_time(END + 99);
    assert_eq!(
        ctx.client
            .try_resolve_pool(&ctx.operator, &pool_id, &0u32)
            .unwrap_err()
            .unwrap(),
        PredifiError::ResolutionDelayNotMet
    );
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Active);

    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 0);
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Resolved);
}

#[test]
fn test_2147_resolve_pool_with_maximum_participants_succeeds() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let pool_id = ctx.create_pool(END);

    let participant_count = 100u32;
    let mut expected_total: i128 = 0;
    for i in 0..participant_count {
        let user = Address::generate(&env);
        let amount: i128 = 10 + i as i128;
        ctx.stake(&user, pool_id, amount, i % 2);
        expected_total += amount;
    }

    let before = ctx.client.get_pool(&pool_id);
    assert_eq!(before.participants_count, participant_count);
    assert_eq!(before.total_stake, expected_total);

    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 1);

    let after = ctx.client.get_pool(&pool_id);
    assert_eq!(after.state, MarketState::Resolved);
    assert_eq!(after.outcome, 1u32);
    assert_eq!(after.participants_count, participant_count);
    assert_eq!(after.total_stake, expected_total);
}

#[test]
fn test_2147_resolve_pool_re_resolution_is_prevented() {
    let env = Env::default();
    let ctx = setup(&env, 100);
    let pool_id = ctx.create_pool(END);

    ctx.set_time(END + 100);
    ctx.resolve(pool_id, 0);

    assert_eq!(
        ctx.client
            .try_resolve_pool(&ctx.operator, &pool_id, &1u32)
            .unwrap_err()
            .unwrap(),
        PredifiError::InvalidPoolState
    );
    let pool = ctx.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, 0u32);
}

#[test]
fn test_2147_oracle_price_zero_is_rejected_before_resolution() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    ctx.init_price_oracle();
    let oracle = ctx.add_oracle();
    let pool_id = ctx.create_pool(END);
    let pair = Symbol::new(&env, "BTCUSD");

    ctx.client.set_price_condition(
        &ctx.operator,
        &pool_id,
        &pair,
        &50_000i128,
        &OP_EQUAL,
        &0u32,
    );
    ctx.set_time(END);
    assert_eq!(
        ctx.client
            .try_update_price_feed(&oracle, &pair, &0i128, &1i128, &(END - 1), &(END + 100_000),)
            .unwrap_err()
            .unwrap(),
        PredifiError::InvalidAmount
    );
    assert!(ctx.client.try_resolve_pool_from_price(&pool_id).is_err());
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Active);
}

#[test]
fn test_2147_oracle_price_i128_max_resolves_without_overflow() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    ctx.init_price_oracle();
    let oracle = ctx.add_oracle();
    let pool_id = ctx.create_pool(END);
    let pair = Symbol::new(&env, "BTCUSD");

    ctx.client
        .set_price_condition(&ctx.operator, &pool_id, &pair, &i128::MAX, &OP_EQUAL, &0u32);
    ctx.set_time(END);
    ctx.push_price(&oracle, &pair, i128::MAX);
    ctx.client.resolve_pool_from_price(&pool_id);

    let pool = ctx.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Resolved);
    assert_eq!(pool.outcome, 1u32);
}

// #2146 — claim_refund

#[test]
fn test_2146_claim_refund_from_cancelled_pool_succeeds() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user, pool_id, 500, 0);
    ctx.cancel(pool_id);

    let before = ctx.token.balance(&user);
    assert_eq!(ctx.client.claim_refund(&user, &pool_id), 500);
    assert_eq!(ctx.token.balance(&user) - before, 500);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2146_claim_refund_accumulates_multiple_predictions_in_same_pool() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user, pool_id, 200, 0);
    ctx.stake(&user, pool_id, 300, 0);
    ctx.cancel(pool_id);

    assert_eq!(ctx.client.claim_refund(&user, &pool_id), 500);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2146_claim_refund_with_zero_contract_balance_does_not_mark_claimed() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user = Address::generate(&env);
    let drain = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user, pool_id, 500, 0);
    ctx.cancel(pool_id);
    assert_eq!(ctx.token.balance(&ctx.client.address), 500);

    ctx.token.transfer(&ctx.client.address, &drain, &500);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);

    assert!(ctx.client.try_claim_refund(&user, &pool_id).is_err());
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);

    ctx.token_admin.mint(&ctx.client.address, &500);
    assert_eq!(ctx.client.claim_refund(&user, &pool_id), 500);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2146_double_refund_is_prevented() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user, pool_id, 400, 1);
    ctx.cancel(pool_id);

    assert_eq!(ctx.client.claim_refund(&user, &pool_id), 400);
    let balance_after_first = ctx.token.balance(&user);

    assert_eq!(
        ctx.client
            .try_claim_refund(&user, &pool_id)
            .unwrap_err()
            .unwrap(),
        PredifiError::AlreadyClaimed
    );
    assert_eq!(ctx.token.balance(&user), balance_after_first);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2146_refund_timing_around_cancellation_timestamps() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let immediate_user = Address::generate(&env);
    let next_second_user = Address::generate(&env);
    let long_after_user = Address::generate(&env);

    let immediate_pool = ctx.create_pool(END);
    ctx.stake(&immediate_user, immediate_pool, 100, 0);
    assert_eq!(
        ctx.client
            .try_claim_refund(&immediate_user, &immediate_pool)
            .unwrap_err()
            .unwrap(),
        PredifiError::InvalidPoolState
    );
    ctx.cancel(immediate_pool);
    let cancellation_timestamp = ctx.env.ledger().timestamp();
    assert_eq!(
        ctx.client.claim_refund(&immediate_user, &immediate_pool),
        100
    );

    let next_second_pool = ctx.create_pool(END + 1);
    ctx.stake(&next_second_user, next_second_pool, 200, 0);
    ctx.cancel(next_second_pool);
    ctx.set_time(cancellation_timestamp + 1);
    assert_eq!(
        ctx.client
            .claim_refund(&next_second_user, &next_second_pool),
        200
    );

    let long_after_pool = ctx.create_pool(END + 2);
    ctx.stake(&long_after_user, long_after_pool, 300, 0);
    ctx.cancel(long_after_pool);
    ctx.set_time(cancellation_timestamp + 63_072_000);
    assert_eq!(
        ctx.client.claim_refund(&long_after_user, &long_after_pool),
        300
    );
}

// #2149 — emergency_cancel_pool

#[test]
fn test_2149_multi_approver_quorum_boundary_exact_vs_one_less() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let pool_id = ctx.create_pool(END);
    let reason = String::from_str(&env, "emergency");

    ctx.client
        .emergency_cancel_pool(&ctx.operator, &pool_id, &reason);
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Active);
    assert_eq!(ctx.client.get_emergency_cancel_approvals(&pool_id).len(), 1);

    ctx.client
        .emergency_cancel_pool(&ctx.operator2, &pool_id, &reason);
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Canceled);
    assert_eq!(ctx.client.get_emergency_cancel_approvals(&pool_id).len(), 0);
}

#[test]
fn test_2149_duplicate_approval_from_same_approver_is_rejected_with_rollback() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let pool_id = ctx.create_pool(END);
    let first_reason = String::from_str(&env, "first");
    let duplicate_reason = String::from_str(&env, "duplicate");

    ctx.client
        .emergency_cancel_pool(&ctx.operator, &pool_id, &first_reason);
    assert_eq!(
        ctx.client
            .try_emergency_cancel_pool(&ctx.operator, &pool_id, &duplicate_reason)
            .unwrap_err()
            .unwrap(),
        PredifiError::EmergencyCancelAlreadyApproved
    );
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Active);
    assert_eq!(ctx.client.get_emergency_cancel_approvals(&pool_id).len(), 1);
}

#[test]
fn test_2149_approval_after_pool_already_cancelled_is_rejected() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let pool_id = ctx.create_pool(END);

    ctx.cancel(pool_id);
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Canceled);

    assert_eq!(
        ctx.client
            .try_emergency_cancel_pool(
                &ctx.operator,
                &pool_id,
                &String::from_str(&env, "too late"),
            )
            .unwrap_err()
            .unwrap(),
        PredifiError::InvalidPoolState
    );
    assert_eq!(ctx.client.get_emergency_cancel_approvals(&pool_id).len(), 0);
}

#[test]
fn test_2149_unauthorized_approval_leaves_state_unchanged() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let pool_id = ctx.create_pool(END);
    let stranger = Address::generate(&env);

    assert_eq!(
        ctx.client
            .try_emergency_cancel_pool(
                &stranger,
                &pool_id,
                &String::from_str(&env, "unauthorized"),
            )
            .unwrap_err()
            .unwrap(),
        PredifiError::Unauthorized
    );
    assert_eq!(ctx.client.get_pool(&pool_id).state, MarketState::Active);
    assert_eq!(ctx.client.get_emergency_cancel_approvals(&pool_id).len(), 0);
}

// #2145 — claim_winnings

#[test]
fn test_2145_claim_winnings_single_participant_wins_entire_pot() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let winner = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&winner, pool_id, 500, 1);
    ctx.set_time(END);
    ctx.resolve(pool_id, 1);

    assert_eq!(ctx.client.claim_winnings(&winner, &pool_id), 500);
    assert_eq!(ctx.token.balance(&winner), 500);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2145_claim_winnings_winning_side_has_zero_total_stake() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user_a = Address::generate(&env);
    let user_b = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user_a, pool_id, 400, 0);
    ctx.stake(&user_b, pool_id, 600, 0);
    ctx.set_time(END);
    ctx.resolve(pool_id, 1);

    assert_eq!(ctx.client.claim_winnings(&user_a, &pool_id), 0);
    assert_eq!(ctx.client.claim_winnings(&user_b, &pool_id), 0);
    assert_eq!(ctx.token.balance(&ctx.client.address), 1_000);
}

#[test]
fn test_2145_claim_winnings_exact_claim_window_boundaries() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    ctx.client.set_claim_window(&ctx.admin, &86_400u64);

    let on_deadline = Address::generate(&env);
    let after_deadline = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&on_deadline, pool_id, 100, 1);
    ctx.stake(&after_deadline, pool_id, 200, 1);
    ctx.set_time(END);
    ctx.resolve(pool_id, 1);

    ctx.set_time(END + 86_400);
    assert_eq!(ctx.client.claim_winnings(&on_deadline, &pool_id), 100);

    ctx.set_time(END + 86_401);
    assert_eq!(
        ctx.client
            .try_claim_winnings(&after_deadline, &pool_id)
            .unwrap_err()
            .unwrap(),
        PredifiError::InvalidTimestamp
    );
    assert_eq!(ctx.token.balance(&ctx.client.address), 200);
}

#[test]
fn test_2145_double_claim_is_prevented_without_extra_transfer() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let winner = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&winner, pool_id, 700, 1);
    ctx.set_time(END);
    ctx.resolve(pool_id, 1);

    assert_eq!(ctx.client.claim_winnings(&winner, &pool_id), 700);
    let balance_after_first = ctx.token.balance(&winner);

    assert_eq!(
        ctx.client
            .try_claim_winnings(&winner, &pool_id)
            .unwrap_err()
            .unwrap(),
        PredifiError::AlreadyClaimed
    );
    assert_eq!(ctx.token.balance(&winner), balance_after_first);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}

#[test]
fn test_2145_all_participants_chose_same_outcome() {
    let env = Env::default();
    let ctx = setup(&env, 0);
    let user_a = Address::generate(&env);
    let user_b = Address::generate(&env);
    let user_c = Address::generate(&env);
    let pool_id = ctx.create_pool(END);

    ctx.stake(&user_a, pool_id, 100, 0);
    ctx.stake(&user_b, pool_id, 200, 0);
    ctx.stake(&user_c, pool_id, 300, 0);
    ctx.set_time(END);
    ctx.resolve(pool_id, 0);

    assert_eq!(ctx.client.claim_winnings(&user_a, &pool_id), 100);
    assert_eq!(ctx.client.claim_winnings(&user_b, &pool_id), 200);
    assert_eq!(ctx.client.claim_winnings(&user_c, &pool_id), 300);
    assert_eq!(ctx.token.balance(&user_a), 100);
    assert_eq!(ctx.token.balance(&user_b), 200);
    assert_eq!(ctx.token.balance(&user_c), 300);
    assert_eq!(ctx.token.balance(&ctx.client.address), 0);
}
