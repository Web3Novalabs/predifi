//! Boundary & Edge Case Tests for `remove_token_from_whitelist` (issue #2154)
//!
//! Covers:
//! 1. Removing a token that backs an active pool (removal behavior + pool still
//!    predictable, resolvable and claimable).
//! 2. Removing the last whitelisted token (rejected if a minimum is enforced,
//!    otherwise the list empties).
//! 3. Removing a non-existent token (expected no-op / error).
//! 4. Removing multiple tokens in sequence (modelling concurrent removals) and
//!    verifying the final whitelist state and that remaining pools keep working.

#![cfg(test)]

extern crate std;

use soroban_sdk::{testutils::Address as _, token, Address, Env, String, Vec};

use crate::{PredifiContract, PredifiContractClient, PredifiError};

// ---------------------------------------------------------------------------
// Self-contained harness
// ---------------------------------------------------------------------------

struct Harness<'a> {
    env: Env,
    client: PredifiContractClient<'a>,
    admin: Address,
    token_a: Address,
    token_b: Address,
    token_c: Address,
}

impl<'a> Harness<'a> {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(PredifiContract, ());
        let client = PredifiContractClient::new(&env, &contract_id);

        let admin = Address::generate(&env);

        // Deploy three SEP-41 tokens to use as prediction assets.
        let token_a = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        let token_b = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();
        let token_c = env
            .register_stellar_asset_contract_v2(Address::generate(&env))
            .address();

        // Initialise the contract (admin + default config).
        client.initialize(&admin);

        Self {
            env,
            client,
            admin,
            token_a,
            token_b,
            token_c,
        }
    }

    /// Mint `amount` of `token` to `to`.
    fn mint(&self, token: &Address, to: &Address, amount: i128) {
        let token_client = token::StellarAssetClient::new(&self.env, token);
        token_client.mint(to, &amount);
    }

    /// Whitelist a token (admin-only).
    fn whitelist(&self, token: &Address) {
        self.client.add_token_to_whitelist(&self.admin, token);
    }

    /// Create a pool backed by `token` and return its id.
    fn create_pool(&self, token: &Address, creator: &Address) -> u64 {
        let name = String::from_str(&self.env, "Boundary Pool");
        let description = String::from_str(&self.env, "issue #2154 pool");
        let outcome_a = String::from_str(&self.env, "Yes");
        let outcome_b = String::from_str(&self.env, "No");
        let outcomes = Vec::from_array(&self.env, [outcome_a, outcome_b]);

        self.client.create_pool(
            creator,
            &name,
            &description,
            &outcomes,
            token,
            &1_000i128, // min stake
            &10_000i128, // max stake
            &100u64,    // start time
            &1_000u64,  // end time
            &2_000u64,  // resolution time
            &0u32,      // category
        )
    }

    /// Place a prediction on `pool_id` using `token`.
    fn predict(&self, user: &Address, pool_id: u64, token: &Address, outcome: u32, amount: i128) {
        self.mint(token, user, amount);
        self.client.place_prediction(user, &pool_id, &outcome, &amount, token);
    }

    /// Resolve `pool_id` to `winning_outcome`.
    fn resolve(&self, pool_id: u64, winning_outcome: u32) {
        self.client.resolve_pool(&self.admin, &pool_id, &winning_outcome);
    }

    /// Claim winnings for `user` on `pool_id`.
    fn claim(&self, user: &Address, pool_id: u64) {
        self.client.claim_winnings(user, &pool_id);
    }

    /// Read the current whitelist.
    fn whitelist_tokens(&self) -> Vec<Address> {
        self.client.get_whitelisted_tokens()
    }
}

// ---------------------------------------------------------------------------
// 1. Removing a token that backs an active pool
// ---------------------------------------------------------------------------

#[test]
fn test_remove_token_with_active_pool_and_pool_still_functions() {
    let h = Harness::new();
    let creator = Address::generate(&h.env);
    let alice = Address::generate(&h.env);
    let bob = Address::generate(&h.env);

    h.whitelist(&h.token_a);
    h.whitelist(&h.token_b);

    // Create an active pool backed by token_a.
    let pool_id = h.create_pool(&h.token_a, &creator);

    // Users predict on the pool.
    h.predict(&alice, pool_id, &h.token_a, 0, 1_000);
    h.predict(&bob, pool_id, &h.token_a, 1, 1_000);

    // Remove token_a from the whitelist while the pool is still active.
    let result = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_a);

    // Per contract rules, removal must either succeed (and the pool keeps
    // working) or be rejected because the token backs an active pool.
    match result {
        Ok(_) => {
            // Removal succeeded: token_a is no longer whitelisted.
            let wl = h.whitelist_tokens();
            assert!(!wl.contains(&h.token_a));
            assert!(wl.contains(&h.token_b));

            // The existing pool must still be predictable on, resolvable and
            // claimable even though its token is no longer whitelisted.
            let carol = Address::generate(&h.env);
            h.predict(&carol, pool_id, &h.token_a, 0, 1_000);

            h.resolve(pool_id, 0);

            // Alice and Carol (outcome 0) can claim; Bob (outcome 1) cannot.
            h.claim(&alice, pool_id);
            h.claim(&carol, pool_id);
            assert!(h.client.try_claim_winnings(&bob, &pool_id).is_err());
        }
        Err(e) => {
            // Removal rejected: token_a must remain whitelisted and the pool
            // must still function normally.
            assert_eq!(e.unwrap(), PredifiError::TokenInUse);
            let wl = h.whitelist_tokens();
            assert!(wl.contains(&h.token_a));

            h.resolve(pool_id, 0);
            h.claim(&alice, pool_id);
            assert!(h.client.try_claim_winnings(&bob, &pool_id).is_err());
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Removing the last whitelisted token
// ---------------------------------------------------------------------------

#[test]
fn test_remove_last_whitelisted_token() {
    let h = Harness::new();

    // Whitelist exactly one token.
    h.whitelist(&h.token_a);
    assert_eq!(h.whitelist_tokens().len(), 1);

    let result = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_a);

    match result {
        Ok(_) => {
            // No minimum enforced: the whitelist is now empty.
            assert_eq!(h.whitelist_tokens().len(), 0);
            assert!(!h.whitelist_tokens().contains(&h.token_a));
        }
        Err(e) => {
            // A minimum is enforced: the last token cannot be removed.
            assert_eq!(e.unwrap(), PredifiError::CannotRemoveLastToken);
            assert_eq!(h.whitelist_tokens().len(), 1);
            assert!(h.whitelist_tokens().contains(&h.token_a));
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Removing a non-existent token
// ---------------------------------------------------------------------------

#[test]
fn test_remove_non_existent_token() {
    let h = Harness::new();

    // Whitelist token_a only; token_b is never whitelisted.
    h.whitelist(&h.token_a);

    let result = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_b);

    // Removing a token that is not on the whitelist must be a no-op or error,
    // and must never disturb the existing whitelist.
    match result {
        Ok(_) => {
            // No-op: whitelist unchanged.
            let wl = h.whitelist_tokens();
            assert_eq!(wl.len(), 1);
            assert!(wl.contains(&h.token_a));
            assert!(!wl.contains(&h.token_b));
        }
        Err(e) => {
            assert_eq!(e.unwrap(), PredifiError::TokenNotWhitelisted);
            let wl = h.whitelist_tokens();
            assert_eq!(wl.len(), 1);
            assert!(wl.contains(&h.token_a));
        }
    }

    // Removing the same non-existent token twice must behave consistently.
    let second = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_b);
    assert!(second.is_err() || h.whitelist_tokens().len() == 1);
}

// ---------------------------------------------------------------------------
// 4. Removing multiple tokens in sequence (modelling concurrent removals)
// ---------------------------------------------------------------------------

#[test]
fn test_remove_multiple_tokens_in_sequence() {
    let h = Harness::new();
    let creator = Address::generate(&h.env);
    let alice = Address::generate(&h.env);
    let bob = Address::generate(&h.env);

    // Whitelist all three tokens.
    h.whitelist(&h.token_a);
    h.whitelist(&h.token_b);
    h.whitelist(&h.token_c);
    assert_eq!(h.whitelist_tokens().len(), 3);

    // Create pools backed by token_a and token_c.
    let pool_a = h.create_pool(&h.token_a, &creator);
    let pool_c = h.create_pool(&h.token_c, &creator);

    h.predict(&alice, pool_a, &h.token_a, 0, 1_000);
    h.predict(&bob, pool_a, &h.token_a, 1, 1_000);
    h.predict(&alice, pool_c, &h.token_c, 0, 1_000);
    h.predict(&bob, pool_c, &h.token_c, 1, 1_000);

    // Sequentially remove token_a and token_b (modelling concurrent removals).
    let remove_a = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_a);
    let remove_b = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_b);

    // token_b has no active pool, so its removal must succeed.
    assert!(remove_b.is_ok());

    // token_a may be rejected if it backs an active pool, otherwise removed.
    if remove_a.is_ok() {
        assert!(!h.whitelist_tokens().contains(&h.token_a));
    } else {
        assert!(h.whitelist_tokens().contains(&h.token_a));
    }

    // token_b is gone; token_c remains whitelisted.
    let wl = h.whitelist_tokens();
    assert!(!wl.contains(&h.token_b));
    assert!(wl.contains(&h.token_c));

    // Remaining pools must continue to function: resolve and claim.
    h.resolve(pool_a, 0);
    h.claim(&alice, pool_a);
    assert!(h.client.try_claim_winnings(&bob, &pool_a).is_err());

    h.resolve(pool_c, 0);
    h.claim(&alice, pool_c);
    assert!(h.client.try_claim_winnings(&bob, &pool_c).is_err());

    // Finally remove token_c (the last remaining token) and verify the
    // whitelist reaches a consistent terminal state.
    let remove_c = h.client.try_remove_token_from_whitelist(&h.admin, &h.token_c);
    let final_wl = h.whitelist_tokens();

    match remove_c {
        Ok(_) => {
            assert!(!final_wl.contains(&h.token_c));
        }
        Err(e) => {
            assert_eq!(e.unwrap(), PredifiError::CannotRemoveLastToken);
            assert!(final_wl.contains(&h.token_c));
        }
    }

    // No duplicate entries may exist in the final whitelist.
    let mut seen = Vec::new(&h.env);
    for t in final_wl.iter() {
        assert!(!seen.contains(&t));
        seen.push_back(t);
    }
}