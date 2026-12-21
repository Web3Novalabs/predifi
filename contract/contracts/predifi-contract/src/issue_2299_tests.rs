//! Tests for #2299 (on-chain event cancellation and automatic mass refund execution).

#![cfg(test)]

use crate::test::{ROLE_ADMIN, ROLE_OPERATOR};
use crate::{MarketState, PoolConfig, PredifiContractClient, PredifiError};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    token, vec, Address, Env, String,
};

struct Ctx<'a> {
    client: PredifiContractClient<'a>,
    admin: Address,
    operator: Address,
    creator: Address,
    token: Address,
    token_admin: token::StellarAssetClient<'a>,
    token_client: token::Client<'a>,
}

fn ctx(env: &Env) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = 1_000);
    let (ac, client, token_id, token_client, token_admin, _tr, operator, creator) =
        crate::test::setup(env);
    let admin = Address::generate(env);
    ac.grant_role(&admin, &ROLE_ADMIN);
    ac.grant_role(&operator, &ROLE_OPERATOR);
    Ctx {
        client,
        admin,
        operator,
        creator,
        token: token_id,
        token_admin,
        token_client,
    }
}

fn make_pool(env: &Env, c: &Ctx) -> u64 {
    c.client.create_pool(
        &c.creator,
        &5_000u64,
        &c.token,
        &2u32,
        &symbol_short!("Tech"),
        &PoolConfig {
            start_time: 0,
            description: String::from_str(env, "concert event"),
            metadata_url: String::from_str(env, "ipfs://event-2299"),
            min_stake: 10i128,
            max_stake: 0i128,
            max_total_stake: 0i128,
            min_total_stake: 10i128,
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

fn fund_and_predict(env: &Env, c: &Ctx, pool_id: u64, amount: i128, outcome: u32) -> Address {
    let user = Address::generate(env);
    c.token_admin.mint(&user, &amount);
    c.client
        .place_prediction(&user, &pool_id, &amount, &outcome, &None, &None);
    user
}

#[test]
fn cancel_event_on_chain_auto_refunds_all_ticket_holders() {
    let env = Env::default();
    let c = ctx(&env);
    let pool_id = make_pool(&env, &c);

    let alice = fund_and_predict(&env, &c, pool_id, 100, 0);
    let bob = fund_and_predict(&env, &c, pool_id, 250, 1);
    let carol = fund_and_predict(&env, &c, pool_id, 150, 0);

    // Alice increases stake; participant list must not duplicate her.
    c.token_admin.mint(&alice, &50);
    c.client
        .place_prediction(&alice, &pool_id, &50i128, &0u32, &None, &None);

    assert_eq!(c.token_client.balance(&alice), 0);
    assert_eq!(c.token_client.balance(&bob), 0);
    assert_eq!(c.token_client.balance(&carol), 0);
    assert_eq!(c.client.get_pool_participants(&pool_id).len(), 3);

    // Organizer cancels event on-chain: all 3 participants are refunded automatically.
    let res = c.client.cancel_event_on_chain(
        &c.creator,
        &pool_id,
        &String::from_str(&env, "Venue unavailable due to weather"),
    );
    assert_eq!(res.pool_id, pool_id);
    assert_eq!(res.refunded_count, 3);
    assert_eq!(res.refunded_amount, 550);
    assert_eq!(res.skipped_count, 0);
    assert_eq!(res.remaining_count, 0);
    assert!(res.completed);

    // Balances are restored automatically without manual claim_refund calls.
    assert_eq!(c.token_client.balance(&alice), 150);
    assert_eq!(c.token_client.balance(&bob), 250);
    assert_eq!(c.token_client.balance(&carol), 150);

    // Pool is marked canceled.
    let pool = c.client.get_pool(&pool_id);
    assert_eq!(pool.state, MarketState::Canceled);

    // Verification confirms 100% completion.
    let status = c.client.verify_refund_completion(&pool_id);
    assert!(status.is_canceled);
    assert_eq!(status.total_participants, 3);
    assert_eq!(status.refunded_participants, 3);
    assert_eq!(status.pending_participants, 0);
    assert_eq!(status.total_refunded, 550);
    assert!(status.is_complete);

    // Manual claim_refund afterwards is rejected with AlreadyClaimed (no double refund).
    assert_eq!(
        c.client.try_claim_refund(&alice, &pool_id),
        Err(Ok(PredifiError::AlreadyClaimed))
    );
}

#[test]
fn cancel_event_on_chain_rejects_unauthorized_and_empty_reason() {
    let env = Env::default();
    let c = ctx(&env);
    let pool_id = make_pool(&env, &c);
    let stranger = Address::generate(&env);

    assert_eq!(
        c.client.try_cancel_event_on_chain(
            &stranger,
            &pool_id,
            &String::from_str(&env, "unsolicited"),
        ),
        Err(Ok(PredifiError::Unauthorized))
    );

    assert_eq!(
        c.client
            .try_cancel_event_on_chain(&c.creator, &pool_id, &String::from_str(&env, "")),
        Err(Ok(PredifiError::InvalidData))
    );
}

#[test]
fn execute_mass_refund_supports_chunked_batches_and_skips_claimed() {
    let env = Env::default();
    let c = ctx(&env);
    let pool_id = make_pool(&env, &c);

    let u1 = fund_and_predict(&env, &c, pool_id, 100, 0);
    let u2 = fund_and_predict(&env, &c, pool_id, 200, 1);
    let u3 = fund_and_predict(&env, &c, pool_id, 300, 0);

    // Cancel via legacy cancel_pool (which does not push refunds automatically).
    c.client.cancel_pool(
        &c.operator,
        &pool_id,
        &String::from_str(&env, "operator cancel"),
    );

    // u1 manually claims first.
    assert_eq!(c.client.claim_refund(&u1, &pool_id), 100);

    let mid_status = c.client.verify_refund_completion(&pool_id);
    assert!(mid_status.is_canceled);
    assert_eq!(mid_status.refunded_participants, 1);
    assert_eq!(mid_status.pending_participants, 2);
    assert!(!mid_status.is_complete);

    // Batch 1 of size 2: skips u1 (already claimed) and refunds u2.
    let b1 = c.client.execute_mass_refund(&c.operator, &pool_id, &2u32);
    assert_eq!(b1.refunded_count, 1);
    assert_eq!(b1.refunded_amount, 200);
    assert_eq!(b1.skipped_count, 1);
    assert_eq!(b1.remaining_count, 1);
    assert!(!b1.completed);
    assert_eq!(c.token_client.balance(&u2), 200);

    // Batch 2 finishes u3.
    let b2 = c.client.execute_mass_refund(&c.operator, &pool_id, &2u32);
    assert_eq!(b2.refunded_count, 1);
    assert_eq!(b2.refunded_amount, 300);
    assert_eq!(b2.skipped_count, 0);
    assert_eq!(b2.remaining_count, 0);
    assert!(b2.completed);
    assert_eq!(c.token_client.balance(&u3), 300);

    // Re-running execute_mass_refund after completion is an idempotent no-op.
    let b3 = c.client.execute_mass_refund(&c.operator, &pool_id, &10u32);
    assert_eq!(b3.refunded_count, 0);
    assert_eq!(b3.refunded_amount, 0);
    assert!(b3.completed);

    let final_status = c.client.verify_refund_completion(&pool_id);
    assert!(final_status.is_complete);
    assert_eq!(final_status.total_participants, 3);
    assert_eq!(final_status.refunded_participants, 3);
    assert_eq!(final_status.pending_participants, 0);
    assert_eq!(final_status.total_refunded, 600);
}

#[test]
fn execute_mass_refund_fails_on_active_pool_and_oversized_batch() {
    let env = Env::default();
    let c = ctx(&env);
    let pool_id = make_pool(&env, &c);

    assert_eq!(
        c.client.try_execute_mass_refund(&c.admin, &pool_id, &10u32),
        Err(Ok(PredifiError::InvalidPoolState))
    );

    assert_eq!(
        c.client
            .try_execute_mass_refund(&c.admin, &pool_id, &101u32),
        Err(Ok(PredifiError::InvalidData))
    );

    let status = c.client.verify_refund_completion(&pool_id);
    assert!(!status.is_canceled);
    assert!(!status.is_complete);
}
