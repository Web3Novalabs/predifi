#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env, Vec,
};

use crate::{
    ContractError, PredifiContract, PredifiContractClient, PredifiContractClient as Client,
};

// ---------------------------------------------------------------------------
// Self-contained harness
// ---------------------------------------------------------------------------

struct Harness<'a> {
    env: Env,
    client: Client<'a>,
    admin: Address,
    oracle: Address,
    oracle2: Address,
    oracle3: Address,
    user: Address,
}

fn setup<'a>() -> Harness<'a> {
    let env = Env::default();
    env.mock_all_auths();

    let contract_id = env.register_contract(None, PredifiContract);
    let client = Client::new(&env, &contract_id);

    let admin = Address::generate(&env);
    let oracle = Address::generate(&env);
    let oracle2 = Address::generate(&env);
    let oracle3 = Address::generate(&env);
    let user = Address::generate(&env);

    client.initialize(&admin);

    Harness {
        env,
        client,
        admin,
        oracle,
        oracle2,
        oracle3,
        user,
    }
}

fn create_pool(h: &Harness<'_>, id: u64) -> u64 {
    let token = Address::generate(&h.env);
    h.client.create_pool(
        &h.admin,
        &id,
        &token,
        &1_000_000,
        &h.env.ledger().timestamp().saturating_add(10_000),
        &1,
    );
    id
}

// ---------------------------------------------------------------------------
// Duplicate oracle addition
// ---------------------------------------------------------------------------

#[test]
fn test_add_duplicate_oracle_is_rejected_and_list_not_duplicated() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    let oracles_before = h.client.get_oracles();
    assert_eq!(oracles_before.len(), 1);
    assert_eq!(oracles_before.get(0).unwrap(), h.oracle);

    // Adding the same oracle again must not silently duplicate the entry.
    let result = h.client.try_add_oracle(&h.admin, &h.oracle);
    assert!(result.is_err(), "duplicate oracle addition must fail");

    let oracles_after = h.client.get_oracles();
    assert_eq!(
        oracles_after.len(),
        oracles_before.len(),
        "oracle list must not grow on duplicate add"
    );
    assert_eq!(oracles_after.get(0).unwrap(), h.oracle);
}

#[test]
fn test_add_duplicate_oracle_after_multiple_adds() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);

    let result = h.client.try_add_oracle(&h.admin, &h.oracle2);
    assert!(result.is_err(), "duplicate oracle addition must fail");

    let oracles = h.client.get_oracles();
    assert_eq!(oracles.len(), 2);
}

// ---------------------------------------------------------------------------
// Removing an oracle while an emergency cancel is pending their vote
// ---------------------------------------------------------------------------

#[test]
fn test_remove_oracle_with_pending_emergency_cancel_vote() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);
    h.client.add_oracle(&h.admin, &h.oracle3);

    let pool_id = create_pool(&h, 1);

    // Initiate an emergency cancel that requires oracle votes.
    h.client.request_emergency_cancel(&h.admin, &pool_id);

    // The oracle casts a vote on the pending emergency cancel.
    h.client.vote_emergency_cancel(&h.oracle, &pool_id, &true);

    let pending_before = h.client.get_emergency_cancel(&pool_id);
    assert!(pending_before.is_some(), "emergency cancel must be pending");

    // Removing the oracle that already voted must not corrupt pending state.
    let remove_result = h.client.try_remove_oracle(&h.admin, &h.oracle);
    assert!(
        remove_result.is_ok(),
        "removing a voting oracle should succeed"
    );

    let oracles = h.client.get_oracles();
    assert_eq!(oracles.len(), 2);
    assert!(!oracles.contains(&h.oracle));

    // Pending emergency cancel state must still be retrievable.
    let pending_after = h.client.get_emergency_cancel(&pool_id);
    assert!(
        pending_after.is_some(),
        "pending emergency cancel must remain after oracle removal"
    );

    // Remaining oracles can still vote and resolve the emergency cancel.
    h.client.vote_emergency_cancel(&h.oracle2, &pool_id, &true);
    h.client.vote_emergency_cancel(&h.oracle3, &pool_id, &true);

    let resolved = h.client.try_resolve_emergency_cancel(&h.admin, &pool_id);
    assert!(
        resolved.is_ok(),
        "emergency cancel must resolve with remaining oracles"
    );
}

#[test]
fn test_removed_oracle_cannot_vote_on_pending_emergency_cancel() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);
    h.client.add_oracle(&h.admin, &h.oracle3);

    let pool_id = create_pool(&h, 2);
    h.client.request_emergency_cancel(&h.admin, &pool_id);

    h.client.remove_oracle(&h.admin, &h.oracle);

    // A removed oracle must no longer be authorized to vote.
    let vote_result = h.client.try_vote_emergency_cancel(&h.oracle, &pool_id, &true);
    assert!(
        vote_result.is_err(),
        "removed oracle must not be able to vote on pending emergency cancel"
    );
}

// ---------------------------------------------------------------------------
// Removing the last oracle
// ---------------------------------------------------------------------------

#[test]
fn test_remove_last_oracle_is_rejected() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    assert_eq!(h.client.get_oracles().len(), 1);

    // A minimum oracle count is enforced; removing the last oracle must fail.
    let result = h.client.try_remove_oracle(&h.admin, &h.oracle);
    assert!(
        result.is_err(),
        "removing the last oracle must be rejected when a minimum is enforced"
    );

    let oracles = h.client.get_oracles();
    assert_eq!(oracles.len(), 1);
    assert_eq!(oracles.get(0).unwrap(), h.oracle);
}

#[test]
fn test_remove_oracle_down_to_minimum_then_reject() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);

    // Removing one of two oracles is allowed.
    let first = h.client.try_remove_oracle(&h.admin, &h.oracle);
    assert!(first.is_ok(), "removing one of two oracles should succeed");
    assert_eq!(h.client.get_oracles().len(), 1);

    // Removing the final remaining oracle must be rejected.
    let last = h.client.try_remove_oracle(&h.admin, &h.oracle2);
    assert!(
        last.is_err(),
        "removing the final oracle must be rejected"
    );
    assert_eq!(h.client.get_oracles().len(), 1);
}

// ---------------------------------------------------------------------------
// Maximum number of oracles
// ---------------------------------------------------------------------------

#[test]
fn test_add_oracle_up_to_maximum_then_reject_next() {
    let h = setup();

    let max_oracles: u32 = h.client.get_max_oracles();

    for i in 0..max_oracles {
        let oracle = Address::generate(&h.env);
        let result = h.client.try_add_oracle(&h.admin, &oracle);
        assert!(
            result.is_ok(),
            "adding oracle {} of {} should succeed",
            i + 1,
            max_oracles
        );
    }

    assert_eq!(h.client.get_oracles().len(), max_oracles);

    // The next addition must fail once the maximum is reached.
    let extra = Address::generate(&h.env);
    let result = h.client.try_add_oracle(&h.admin, &extra);
    assert!(
        result.is_err(),
        "adding an oracle beyond the maximum must fail"
    );

    assert_eq!(
        h.client.get_oracles().len(),
        max_oracles,
        "oracle list must not exceed the maximum"
    );
}

// ---------------------------------------------------------------------------
// Authorization edge cases
// ---------------------------------------------------------------------------

#[test]
fn test_non_admin_cannot_add_oracle() {
    let h = setup();

    let result = h.client.try_add_oracle(&h.user, &h.oracle);
    assert!(
        result.is_err(),
        "non-admin must not be able to add an oracle"
    );
    assert_eq!(h.client.get_oracles().len(), 0);
}

#[test]
fn test_non_admin_cannot_remove_oracle() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    let result = h.client.try_remove_oracle(&h.user, &h.oracle);
    assert!(
        result.is_err(),
        "non-admin must not be able to remove an oracle"
    );
    assert_eq!(h.client.get_oracles().len(), 1);
    assert_eq!(h.client.get_oracles().get(0).unwrap(), h.oracle);
}

#[test]
fn test_oracle_cannot_call_admin_only_functions() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    // An oracle is not an admin and must not be able to add or remove oracles.
    let add_result = h.client.try_add_oracle(&h.oracle, &h.oracle2);
    assert!(
        add_result.is_err(),
        "oracle must not be able to call admin-only add_oracle"
    );

    let remove_result = h.client.try_remove_oracle(&h.oracle, &h.oracle);
    assert!(
        remove_result.is_err(),
        "oracle must not be able to call admin-only remove_oracle"
    );

    assert_eq!(h.client.get_oracles().len(), 1);
}

#[test]
fn test_admin_cannot_call_oracle_only_functions() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    let pool_id = create_pool(&h, 3);
    h.client.request_emergency_cancel(&h.admin, &pool_id);

    // The admin is not an oracle and must not be able to cast an oracle vote.
    let vote_result = h.client.try_vote_emergency_cancel(&h.admin, &pool_id, &true);
    assert!(
        vote_result.is_err(),
        "admin must not be able to call oracle-only vote function"
    );
}

#[test]
fn test_unauthorized_oracle_cannot_vote() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    let pool_id = create_pool(&h, 4);
    h.client.request_emergency_cancel(&h.admin, &pool_id);

    // A random address that is not an oracle must be rejected.
    let vote_result = h.client.try_vote_emergency_cancel(&h.user, &pool_id, &true);
    assert!(
        vote_result.is_err(),
        "non-oracle must not be able to vote on emergency cancel"
    );
}

// ---------------------------------------------------------------------------
// Additional boundary checks
// ---------------------------------------------------------------------------

#[test]
fn test_remove_nonexistent_oracle_is_rejected() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);

    let result = h.client.try_remove_oracle(&h.admin, &h.oracle2);
    assert!(
        result.is_err(),
        "removing an oracle that was never added must fail"
    );
    assert_eq!(h.client.get_oracles().len(), 1);
}

#[test]
fn test_add_oracle_after_removal_allows_readdition() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);

    h.client.remove_oracle(&h.admin, &h.oracle);
    assert_eq!(h.client.get_oracles().len(), 1);

    // Re-adding a previously removed oracle should succeed.
    let result = h.client.try_add_oracle(&h.admin, &h.oracle);
    assert!(
        result.is_ok(),
        "re-adding a previously removed oracle should succeed"
    );
    assert_eq!(h.client.get_oracles().len(), 2);
}

#[test]
fn test_oracle_list_order_preserved_after_removal() {
    let h = setup();

    h.client.add_oracle(&h.admin, &h.oracle);
    h.client.add_oracle(&h.admin, &h.oracle2);
    h.client.add_oracle(&h.admin, &h.oracle3);

    h.client.remove_oracle(&h.admin, &h.oracle2);

    let oracles = h.client.get_oracles();
    assert_eq!(oracles.len(), 2);
    assert_eq!(oracles.get(0).unwrap(), h.oracle);
    assert_eq!(oracles.get(1).unwrap(), h.oracle3);
}