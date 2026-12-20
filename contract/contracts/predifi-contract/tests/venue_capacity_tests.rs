//! Venue capacity and attendance-counter integration tests.
//!
//! Covers the admin capacity setter, the read-only over-capacity mint guard,
//! the authorized attendance increment, and enforcement inside
//! `place_prediction` for first-time participants.

#![cfg(test)]

mod common;

use common::{event_count, setup, test_env};
use predifi_contract::{PoolConfig, PredifiError};
use soroban_sdk::{symbol_short, vec, Address, Env, String};

fn config(env: &Env) -> PoolConfig {
    PoolConfig {
        start_time: 0,
        description: String::from_str(env, "Capacity pool"),
        metadata_url: String::from_str(env, ""),
        min_stake: 1,
        max_stake: 0,
        min_total_stake: 1,
        max_total_stake: 0,
        initial_liquidity: 0,
        required_resolutions: 1,
        private: false,
        whitelist_key: None,
        outcome_descriptions: vec![
            env,
            String::from_str(env, "Yes"),
            String::from_str(env, "No"),
        ],
    }
}

fn create_pool(env: &Env, h: &common::Harness<'_>) -> u64 {
    h.client.create_pool(
        &h.creator,
        &(env.ledger().timestamp() + 1_000),
        &h.token_address,
        &2u32,
        &symbol_short!("Crypto"),
        &config(env),
    )
}

#[test]
fn set_venue_capacity_requires_admin_and_updates_capacity() {
    let env = test_env();
    let h = setup(&env);

    assert_eq!(h.client.get_venue_capacity(), 0);
    assert_eq!(h.client.get_attendance_counter(), 0);

    let stranger = Address::generate(&env);
    assert_eq!(
        h.client.try_set_venue_capacity(&stranger, &2u32),
        Err(Ok(PredifiError::Unauthorized))
    );

    h.client.set_venue_capacity(&h.admin, &2u32);
    assert_eq!(h.client.get_venue_capacity(), 2);
    assert_eq!(event_count(&env, "venue_capacity_updated"), 1);
}

#[test]
fn increment_attendance_counter_requires_operator_or_admin() {
    let env = test_env();
    let h = setup(&env);

    h.client.set_venue_capacity(&h.admin, &2u32);

    assert_eq!(h.client.increment_attendance_counter(&h.operator), 1);
    assert_eq!(h.client.get_attendance_counter(), 1);

    let stranger = Address::generate(&env);
    assert_eq!(
        h.client.try_increment_attendance_counter(&stranger),
        Err(Ok(PredifiError::Unauthorized))
    );

    // The second authorized increment reaches capacity; a third is rejected.
    assert_eq!(h.client.increment_attendance_counter(&h.admin), 2);
    assert_eq!(
        h.client.try_increment_attendance_counter(&h.operator),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(h.client.get_attendance_counter(), 2);
}

#[test]
fn reject_over_capacity_mint_is_read_only_guard() {
    let env = test_env();
    let h = setup(&env);

    // Unlimited (unset) capacity accepts any amount.
    h.client.reject_over_capacity_mint(&u32::MAX);

    h.client.set_venue_capacity(&h.admin, &2u32);
    h.client.reject_over_capacity_mint(&2u32);
    assert_eq!(
        h.client.try_reject_over_capacity_mint(&3u32),
        Err(Ok(PredifiError::InvalidData))
    );
    // The guard does not mutate state.
    assert_eq!(h.client.get_attendance_counter(), 0);
}

#[test]
fn place_prediction_enforces_capacity_for_new_participants_only() {
    let env = test_env();
    let h = setup(&env);
    let pool_id = create_pool(&env, &h);

    h.client.set_venue_capacity(&h.admin, &1u32);

    let user1 = Address::generate(&env);
    h.mint(&user1, 100);
    h.client
        .place_prediction(&user1, &pool_id, &10i128, &0u32, &None, &None);
    assert_eq!(h.client.get_attendance_counter(), 1);

    let user2 = Address::generate(&env);
    h.mint(&user2, 100);
    assert_eq!(
        h.client.try_place_prediction(&user2, &pool_id, &10i128, &1u32, &None, &None),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(h.client.get_attendance_counter(), 1);

    // Increasing an existing participant's stake does not consume capacity.
    h.mint(&user1, 50);
    h.client
        .place_prediction(&user1, &pool_id, &5i128, &0u32, &None, &None);
    assert_eq!(h.client.get_attendance_counter(), 1);
}

#[test]
fn attendance_counter_tracks_first_time_mints_across_pools() {
    let env = test_env();
    let h = setup(&env);
    let pool_a = create_pool(&env, &h);
    let pool_b = create_pool(&env, &h);

    let user1 = Address::generate(&env);
    let user2 = Address::generate(&env);
    h.mint(&user1, 200);
    h.mint(&user2, 200);

    h.client
        .place_prediction(&user1, &pool_a, &10i128, &0u32, &None, &None);
    h.client
        .place_prediction(&user1, &pool_b, &10i128, &0u32, &None, &None);
    h.client
        .place_prediction(&user2, &pool_a, &10i128, &1u32, &None, &None);

    // user1's second pool is a new mint; a repeat stake on pool_a is not.
    h.client
        .place_prediction(&user2, &pool_a, &5i128, &1u32, &None, &None);

    assert_eq!(h.client.get_attendance_counter(), 3);
    assert_eq!(h.client.get_venue_capacity(), 0);
}
