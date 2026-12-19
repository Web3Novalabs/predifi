#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, Address, Env, String, Vec,
};

use crate::{
    ContractError, PredifiContract, PredifiContractClient, PoolConfig, PoolState,
};

// ---------------------------------------------------------------------------
// Minimal access-control stub used by the self-contained test harness.
// ---------------------------------------------------------------------------

mod access_control_stub {
    use soroban_sdk::{contract, contractimpl, Address, Env};

    #[contract]
    pub struct AccessControlStub;

    #[contractimpl]
    impl AccessControlStub {
        pub fn grant_role(env: Env, role: u32, account: Address) {
            env.storage().instance().set(&(role, account), &true);
        }

        pub fn has_role(env: Env, role: u32, account: Address) -> bool {
            env.storage()
                .instance()
                .get(&(role, account))
                .unwrap_or(false)
        }
    }
}

use access_control_stub::{AccessControlStub, AccessControlStubClient};

// ---------------------------------------------------------------------------
// Test harness
// ---------------------------------------------------------------------------

struct TestHarness<'a> {
    env: Env,
    contract: PredifiContractClient<'a>,
    admin: Address,
    token: token::Client<'a>,
    token_admin: token::StellarAssetClient<'a>,
}

fn setup<'a>() -> TestHarness<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let contract_id = env.register_contract(None, PredifiContract);
    let contract = PredifiContractClient::new(&env, &contract_id);

    let token_admin_addr = Address::generate(&env);
    let token_id = env.register_stellar_asset_contract_v2(token_admin_addr.clone());
    let token = token::Client::new(&env, &token_id.address());
    let token_admin = token::StellarAssetClient::new(&env, &token_id.address());

    contract.initialize(&admin, &token_id.address());

    TestHarness {
        env,
        contract,
        admin,
        token,
        token_admin,
    }
}

fn create_pool<'a>(h: &TestHarness<'a>, creator: &Address, end_time: u64) -> u64 {
    h.token_admin.mint(creator, &1_000_000);
    h.contract.create_pool(
        creator,
        &String::from_str(&h.env, "Boundary Pool"),
        &end_time,
        &1_000,
        &1,
        &Vec::new(&h.env),
    )
}

// ---------------------------------------------------------------------------
// Boundary tests: fee_bps = 0 and fee_bps = 10000
// ---------------------------------------------------------------------------

#[test]
fn test_set_fee_bps_zero_succeeds_and_is_readable() {
    let h = setup();

    h.contract.set_fee_bps(&h.admin, &0);
    assert_eq!(h.contract.get_fee_bps(), 0);
}

#[test]
fn test_set_fee_bps_max_valid_10000_succeeds_and_is_readable() {
    let h = setup();

    h.contract.set_fee_bps(&h.admin, &10_000);
    assert_eq!(h.contract.get_fee_bps(), 10_000);
}

#[test]
fn test_set_fee_bps_zero_then_max_valid_transition() {
    let h = setup();

    h.contract.set_fee_bps(&h.admin, &0);
    assert_eq!(h.contract.get_fee_bps(), 0);

    h.contract.set_fee_bps(&h.admin, &10_000);
    assert_eq!(h.contract.get_fee_bps(), 10_000);

    h.contract.set_fee_bps(&h.admin, &0);
    assert_eq!(h.contract.get_fee_bps(), 0);
}

// ---------------------------------------------------------------------------
// Overflow / out-of-range tests: fee_bps = 10001 and u32::MAX
// ---------------------------------------------------------------------------

#[test]
fn test_set_fee_bps_10001_rejected() {
    let h = setup();

    let result = h.contract.try_set_fee_bps(&h.admin, &10_001);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));

    // State must remain unchanged after a rejected update.
    assert_eq!(h.contract.get_fee_bps(), 0);
}

#[test]
fn test_set_fee_bps_u32_max_rejected() {
    let h = setup();

    let result = h.contract.try_set_fee_bps(&h.admin, &u32::MAX);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));

    assert_eq!(h.contract.get_fee_bps(), 0);
}

#[test]
fn test_set_fee_bps_rejected_after_valid_value_does_not_clobber_state() {
    let h = setup();

    h.contract.set_fee_bps(&h.admin, &2_500);
    assert_eq!(h.contract.get_fee_bps(), 2_500);

    let result = h.contract.try_set_fee_bps(&h.admin, &10_001);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));
    assert_eq!(h.contract.get_fee_bps(), 2_500);

    let result = h.contract.try_set_fee_bps(&h.admin, &u32::MAX);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));
    assert_eq!(h.contract.get_fee_bps(), 2_500);
}

// ---------------------------------------------------------------------------
// Rapid successive fee changes
// ---------------------------------------------------------------------------

#[test]
fn test_rapid_successive_fee_changes_persist_latest_value() {
    let h = setup();

    let values = [0u32, 1, 100, 2_500, 9_999, 10_000, 500, 0, 7_777];
    for value in values.iter() {
        h.contract.set_fee_bps(&h.admin, value);
        assert_eq!(h.contract.get_fee_bps(), *value);
    }

    // Final value must be the last one written.
    assert_eq!(h.contract.get_fee_bps(), 7_777);
}

#[test]
fn test_rapid_successive_fee_changes_interleaved_with_invalid_values() {
    let h = setup();

    h.contract.set_fee_bps(&h.admin, &1_000);
    assert_eq!(h.contract.get_fee_bps(), 1_000);

    assert_eq!(
        h.contract.try_set_fee_bps(&h.admin, &10_001),
        Err(Ok(ContractError::InvalidFeeBps))
    );
    assert_eq!(h.contract.get_fee_bps(), 1_000);

    h.contract.set_fee_bps(&h.admin, &10_000);
    assert_eq!(h.contract.get_fee_bps(), 10_000);

    assert_eq!(
        h.contract.try_set_fee_bps(&h.admin, &u32::MAX),
        Err(Ok(ContractError::InvalidFeeBps))
    );
    assert_eq!(h.contract.get_fee_bps(), 10_000);

    h.contract.set_fee_bps(&h.admin, &0);
    assert_eq!(h.contract.get_fee_bps(), 0);
}

// ---------------------------------------------------------------------------
// Fee change while pools are active
// ---------------------------------------------------------------------------

#[test]
fn test_fee_change_while_pool_active_preserves_pool_state() {
    let h = setup();
    let creator = Address::generate(&h.env);

    let end_time = h.env.ledger().timestamp() + 1_000;
    let pool_id = create_pool(&h, &creator, end_time);

    let before = h.contract.get_pool(&pool_id);
    assert_eq!(before.state, PoolState::Active);

    h.contract.set_fee_bps(&h.admin, &2_500);
    assert_eq!(h.contract.get_fee_bps(), 2_500);

    let after = h.contract.get_pool(&pool_id);
    assert_eq!(after.state, PoolState::Active);
    assert_eq!(after.id, before.id);
    assert_eq!(after.creator, before.creator);
    assert_eq!(after.end_time, before.end_time);
    assert_eq!(after.total_staked, before.total_staked);
    assert_eq!(after.outcome_count, before.outcome_count);
}

#[test]
fn test_fee_change_while_pool_active_keeps_payout_calculations_consistent() {
    let h = setup();
    let creator = Address::generate(&h.env);
    let bettor = Address::generate(&h.env);

    let end_time = h.env.ledger().timestamp() + 1_000;
    let pool_id = create_pool(&h, &creator, end_time);

    h.token_admin.mint(&bettor, &10_000);
    h.contract.stake(&pool_id, &bettor, &1_000, &0);

    // Change the fee while the pool is active.
    h.contract.set_fee_bps(&h.admin, &1_000);
    assert_eq!(h.contract.get_fee_bps(), 1_000);

    // Pool accounting must be unaffected by the fee change.
    let pool = h.contract.get_pool(&pool_id);
    assert_eq!(pool.total_staked, 1_000);
    assert_eq!(pool.state, PoolState::Active);

    // Payout calculation must use the current fee and stay within bounds.
    let payout = h.contract.calculate_payout(&pool_id, &1_000);
    assert!(payout <= 1_000);
    assert_eq!(payout, 990);

    // A subsequent fee change must be reflected in the next calculation.
    h.contract.set_fee_bps(&h.admin, &0);
    assert_eq!(h.contract.calculate_payout(&pool_id, &1_000), 1_000);

    h.contract.set_fee_bps(&h.admin, &10_000);
    assert_eq!(h.contract.calculate_payout(&pool_id, &1_000), 0);
}

// ---------------------------------------------------------------------------
// Pending fee change lifecycle
// ---------------------------------------------------------------------------

#[test]
fn test_pending_fee_change_full_lifecycle() {
    let h = setup();

    // No pending change initially.
    assert!(h.contract.get_pending_fee_change().is_none());

    // Propose a change.
    let timelock = 100u64;
    h.contract.propose_fee_change(&h.admin, &2_500, &timelock);

    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    assert_eq!(pending.new_fee_bps, 2_500);
    assert_eq!(pending.proposed_at, h.env.ledger().timestamp());
    assert_eq!(pending.executable_at, h.env.ledger().timestamp() + timelock);

    // Current fee is unchanged until the change is applied.
    assert_eq!(h.contract.get_fee_bps(), 0);

    // Advance past the timelock and apply.
    h.env.ledger().set_timestamp(pending.executable_at);
    h.contract.apply_fee_change(&h.admin);

    assert_eq!(h.contract.get_fee_bps(), 2_500);
    assert!(h.contract.get_pending_fee_change().is_none());
}

#[test]
fn test_pending_fee_change_cancel() {
    let h = setup();

    h.contract.propose_fee_change(&h.admin, &3_000, &100);
    assert!(h.contract.get_pending_fee_change().is_some());

    h.contract.cancel_fee_change(&h.admin);
    assert!(h.contract.get_pending_fee_change().is_none());

    // Fee must remain unchanged after cancellation.
    assert_eq!(h.contract.get_fee_bps(), 0);
}

#[test]
fn test_apply_fee_change_before_timelock_rejected() {
    let h = setup();

    h.contract.propose_fee_change(&h.admin, &2_500, &100);

    let result = h.contract.try_apply_fee_change(&h.admin);
    assert_eq!(result, Err(Ok(ContractError::TimelockNotElapsed)));

    // Pending state and current fee must be preserved.
    assert_eq!(h.contract.get_fee_bps(), 0);
    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should still exist");
    assert_eq!(pending.new_fee_bps, 2_500);
}

#[test]
fn test_apply_fee_change_with_no_pending_proposal_rejected() {
    let h = setup();

    assert!(h.contract.get_pending_fee_change().is_none());

    let result = h.contract.try_apply_fee_change(&h.admin);
    assert_eq!(result, Err(Ok(ContractError::NoPendingFeeChange)));

    assert_eq!(h.contract.get_fee_bps(), 0);
}

#[test]
fn test_cancel_fee_change_with_no_pending_proposal_rejected() {
    let h = setup();

    assert!(h.contract.get_pending_fee_change().is_none());

    let result = h.contract.try_cancel_fee_change(&h.admin);
    assert_eq!(result, Err(Ok(ContractError::NoPendingFeeChange)));
}

#[test]
fn test_propose_fee_change_with_invalid_bps_rejected() {
    let h = setup();

    let result = h.contract.try_propose_fee_change(&h.admin, &10_001, &100);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));
    assert!(h.contract.get_pending_fee_change().is_none());

    let result = h.contract.try_propose_fee_change(&h.admin, &u32::MAX, &100);
    assert_eq!(result, Err(Ok(ContractError::InvalidFeeBps)));
    assert!(h.contract.get_pending_fee_change().is_none());
}

#[test]
fn test_propose_fee_change_boundary_values_accepted() {
    let h = setup();

    h.contract.propose_fee_change(&h.admin, &0, &100);
    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    assert_eq!(pending.new_fee_bps, 0);
    h.contract.cancel_fee_change(&h.admin);

    h.contract.propose_fee_change(&h.admin, &10_000, &100);
    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    assert_eq!(pending.new_fee_bps, 10_000);
    h.contract.cancel_fee_change(&h.admin);
}

#[test]
fn test_propose_overwrites_existing_pending_change() {
    let h = setup();

    h.contract.propose_fee_change(&h.admin, &1_000, &100);
    assert_eq!(
        h.contract
            .get_pending_fee_change()
            .expect("pending fee change should exist")
            .new_fee_bps,
        1_000
    );

    h.contract.propose_fee_change(&h.admin, &4_000, &200);
    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    assert_eq!(pending.new_fee_bps, 4_000);
    assert_eq!(pending.executable_at, h.env.ledger().timestamp() + 200);

    // Only the latest proposal is applied.
    h.env.ledger().set_timestamp(pending.executable_at);
    h.contract.apply_fee_change(&h.admin);
    assert_eq!(h.contract.get_fee_bps(), 4_000);
    assert!(h.contract.get_pending_fee_change().is_none());
}

#[test]
fn test_apply_fee_change_twice_second_rejected() {
    let h = setup();

    h.contract.propose_fee_change(&h.admin, &2_500, &100);
    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    h.env.ledger().set_timestamp(pending.executable_at);

    h.contract.apply_fee_change(&h.admin);
    assert_eq!(h.contract.get_fee_bps(), 2_500);
    assert!(h.contract.get_pending_fee_change().is_none());

    let result = h.contract.try_apply_fee_change(&h.admin);
    assert_eq!(result, Err(Ok(ContractError::NoPendingFeeChange)));
    assert_eq!(h.contract.get_fee_bps(), 2_500);
}

#[test]
fn test_pending_fee_change_while_pool_active() {
    let h = setup();
    let creator = Address::generate(&h.env);

    let end_time = h.env.ledger().timestamp() + 1_000;
    let pool_id = create_pool(&h, &creator, end_time);

    h.contract.propose_fee_change(&h.admin, &2_500, &100);
    assert_eq!(h.contract.get_fee_bps(), 0);
    assert_eq!(h.contract.get_pool(&pool_id).state, PoolState::Active);

    let pending = h
        .contract
        .get_pending_fee_change()
        .expect("pending fee change should exist");
    h.env.ledger().set_timestamp(pending.executable_at);
    h.contract.apply_fee_change(&h.admin);

    assert_eq!(h.contract.get_fee_bps(), 2_500);
    assert_eq!(h.contract.get_pool(&pool_id).state, PoolState::Active);
    assert_eq!(h.contract.get_pool(&pool_id).total_staked, 0);
}