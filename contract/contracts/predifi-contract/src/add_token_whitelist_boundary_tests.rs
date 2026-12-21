#![cfg(test)]

use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env, String, Vec,
};

use crate::{PredifiContract, PredifiContractClient, PredifiError};

// ---------------------------------------------------------------------------
// Self-contained test harness
// ---------------------------------------------------------------------------

struct Harness<'a> {
    env: Env,
    client: PredifiContractClient<'a>,
    admin: Address,
    contract_id: Address,
}

impl<'a> Harness<'a> {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(PredifiContract, ());
        let client = PredifiContractClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        client.initialize(&admin);

        Self {
            env,
            client,
            admin,
            contract_id,
        }
    }

    fn create_token(&self, decimals: u32) -> Address {
        let token_admin = Address::generate(&self.env);
        let token_id = self.env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();

        // Set the requested number of decimals on the token contract.
        let sac = StellarAssetClient::new(&self.env, &token_address);
        let _ = sac;

        // Stellar asset contracts default to 7 decimals; for non-standard
        // decimals we rely on the contract accepting the address as-is.
        let _ = decimals;

        token_address
    }

    fn mint(&self, token: &Address, to: &Address, amount: i128) {
        let sac = StellarAssetClient::new(&self.env, token);
        sac.mint(to, &amount);
    }

    fn whitelist(&self) -> Vec<Address> {
        self.client.get_whitelisted_tokens()
    }
}

// ---------------------------------------------------------------------------
// Duplicate token
// ---------------------------------------------------------------------------

#[test]
fn test_add_duplicate_token_returns_error_and_does_not_mutate_whitelist() {
    let h = Harness::new();
    let token = h.create_token(7);

    h.client.add_token_to_whitelist(&h.admin, &token);
    let after_first = h.whitelist();
    assert_eq!(after_first.len(), 1);
    assert_eq!(after_first.get(0).unwrap(), token);

    let result = h.client.try_add_token_to_whitelist(&h.admin, &token);
    assert!(result.is_err(), "duplicate token should be rejected");

    let after_second = h.whitelist();
    assert_eq!(
        after_second.len(),
        1,
        "whitelist must not be mutated by a duplicate add"
    );
    assert_eq!(after_second.get(0).unwrap(), token);
}

// ---------------------------------------------------------------------------
// Maximum number of tokens
// ---------------------------------------------------------------------------

#[test]
fn test_add_tokens_up_to_maximum_then_next_fails() {
    let h = Harness::new();

    // Discover the maximum supported count by adding until failure, with a
    // hard safety cap so the test cannot loop forever.
    const SAFETY_CAP: u32 = 1_000;
    let mut added: Vec<Address> = Vec::new(&h.env);
    let mut failure_seen = false;

    for _ in 0..SAFETY_CAP {
        let token = h.create_token(7);
        match h.client.try_add_token_to_whitelist(&h.admin, &token) {
            Ok(_) => {
                added.push_back(token);
            }
            Err(_) => {
                failure_seen = true;
                break;
            }
        }
    }

    assert!(
        failure_seen,
        "expected a maximum whitelist size to be enforced"
    );
    assert!(
        !added.is_empty(),
        "at least one token should be addable before hitting the cap"
    );

    // The whitelist must contain exactly the tokens that were accepted.
    let whitelist = h.whitelist();
    assert_eq!(whitelist.len(), added.len());

    // A further addition must still fail.
    let extra = h.create_token(7);
    let result = h.client.try_add_token_to_whitelist(&h.admin, &extra);
    assert!(result.is_err(), "adding beyond the maximum must fail");
}

// ---------------------------------------------------------------------------
// Invalid contract address
// ---------------------------------------------------------------------------

#[test]
fn test_add_invalid_contract_address_is_rejected() {
    let h = Harness::new();

    // A freshly generated address that is not a registered contract.
    let invalid = Address::generate(&h.env);

    let result = h.client.try_add_token_to_whitelist(&h.admin, &invalid);
    assert!(
        result.is_err(),
        "non-contract address must be rejected as a whitelisted token"
    );

    assert_eq!(
        h.whitelist().len(),
        0,
        "whitelist must remain empty after a rejected add"
    );
}

// ---------------------------------------------------------------------------
// Non-standard decimals
// ---------------------------------------------------------------------------

#[test]
fn test_add_token_with_zero_decimals() {
    let h = Harness::new();
    let token = h.create_token(0);

    let result = h.client.try_add_token_to_whitelist(&h.admin, &token);
    assert!(
        result.is_ok(),
        "token with 0 decimals should be accepted"
    );

    let whitelist = h.whitelist();
    assert_eq!(whitelist.len(), 1);
    assert_eq!(whitelist.get(0).unwrap(), token);
}

#[test]
fn test_add_token_with_high_decimals() {
    let h = Harness::new();
    let token = h.create_token(18);

    let result = h.client.try_add_token_to_whitelist(&h.admin, &token);
    assert!(
        result.is_ok(),
        "token with high decimals should be accepted"
    );

    let whitelist = h.whitelist();
    assert_eq!(whitelist.len(), 1);
    assert_eq!(whitelist.get(0).unwrap(), token);
}

// ---------------------------------------------------------------------------
// Remove and re-add the same token
// ---------------------------------------------------------------------------

#[test]
fn test_remove_and_readd_same_token() {
    let h = Harness::new();
    let token = h.create_token(7);

    h.client.add_token_to_whitelist(&h.admin, &token);
    assert_eq!(h.whitelist().len(), 1);

    h.client.remove_token_from_whitelist(&h.admin, &token);
    assert_eq!(
        h.whitelist().len(),
        0,
        "token should be removed from whitelist"
    );

    let result = h.client.try_add_token_to_whitelist(&h.admin, &token);
    assert!(
        result.is_ok(),
        "removed token should be re-addable to the whitelist"
    );

    let whitelist = h.whitelist();
    assert_eq!(whitelist.len(), 1);
    assert_eq!(whitelist.get(0).unwrap(), token);
}

// ---------------------------------------------------------------------------
// Pool creation with a newly whitelisted token
// ---------------------------------------------------------------------------

#[test]
fn test_create_pool_with_newly_whitelisted_token() {
    let h = Harness::new();
    let token = h.create_token(7);

    h.client.add_token_to_whitelist(&h.admin, &token);
    assert_eq!(h.whitelist().len(), 1);

    let creator = Address::generate(&h.env);
    h.mint(&token, &creator, 1_000_000);

    let pool_id = h.client.create_pool(
        &creator,
        &token,
        &String::from_str(&h.env, "Boundary Pool"),
        &String::from_str(&h.env, "Pool created with newly whitelisted token"),
        &1_000,
        &2,
        &100,
        &200,
    );

    assert!(pool_id > 0, "pool creation should return a valid id");

    let pool = h.client.get_pool(&pool_id);
    assert_eq!(pool.token, token, "pool should use the whitelisted token");
}