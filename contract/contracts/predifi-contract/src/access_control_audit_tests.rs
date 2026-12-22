#![cfg(test)]

extern crate std;

use crate::test::ROLE_ADMIN;
use soroban_sdk::{
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation, Ledger},
    token, vec, Address, BytesN, Env, IntoVal, String, Symbol, Val,
};

#[test]
fn test_set_fee_bps_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_fee_bps(&attacker, &500);
    assert!(result.is_err());
}

#[test]
fn test_set_treasury_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_treasury(&attacker, &Address::generate(&env));
    assert!(result.is_err());
}

#[test]
fn test_add_oracle_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_add_oracle(&attacker, &Address::generate(&env));
    assert!(result.is_err());
}

#[test]
fn test_remove_oracle_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let admin = Address::generate(&env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);
    let attacker = Address::generate(&env);
    let oracle = Address::generate(&env);
    client.add_oracle(&admin, &oracle);
    let result = client.try_remove_oracle(&attacker, &oracle);
    assert!(result.is_err());
}

#[test]
fn test_upgrade_contract_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_upgrade_contract(&attacker, &BytesN::from_array(&env, &[0u8; 32]));
    assert!(result.is_err());
}

#[test]
fn test_withdraw_treasury_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_withdraw_treasury(
        &attacker,
        &_token_address,
        &1000,
        &Address::generate(&env),
    );
    assert!(result.is_err());
}

#[test]
fn test_pause_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.pause(&attacker);
    }));
    assert!(result.is_err());
}

#[test]
fn test_unpause_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        client.unpause(&attacker);
    }));
    assert!(result.is_err());
}

#[test]
fn test_set_resolution_delay_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_resolution_delay(&attacker, &3600);
    assert!(result.is_err());
}

#[test]
fn test_set_min_stake_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_min_stake(&attacker, &100);
    assert!(result.is_err());
}

#[test]
fn test_add_token_to_whitelist_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_add_token_to_whitelist(&attacker, &Address::generate(&env));
    assert!(result.is_err());
}

#[test]
fn test_remove_token_from_whitelist_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_remove_token_from_whitelist(&attacker, &Address::generate(&env));
    assert!(result.is_err());
}

#[test]
fn test_set_prediction_cooldown_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_prediction_cooldown(&attacker, &60);
    assert!(result.is_err());
}

#[test]
fn test_set_max_predictions_per_user_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_max_predictions_per_user(&attacker, &10);
    assert!(result.is_err());
}

#[test]
fn test_set_claim_window_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_claim_window(&attacker, &86400);
    assert!(result.is_err());
}

#[test]
fn test_set_min_pool_duration_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_min_pool_duration(&attacker, &7200);
    assert!(result.is_err());
}

#[test]
fn test_init_oracle_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_init_oracle(&attacker, &Address::generate(&env), &300, &100);
    assert!(result.is_err());
}

#[test]
fn test_set_fee_tiers_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let tier = crate::FeeTier {
        stake_threshold: 1000,
        fee_bps: 100,
    };
    let result = client.try_set_fee_tiers(&attacker, &vec![&env, tier]);
    assert!(result.is_err());
}

#[test]
fn test_set_referral_rate_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_referral_rate(&attacker, &500);
    assert!(result.is_err());
}

#[test]
fn test_set_referral_volume_threshold_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_set_referral_volume_threshold(&attacker, &1000);
    assert!(result.is_err());
}

#[test]
fn test_emergency_withdraw_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_emergency_withdraw(
        &attacker,
        &_token_address,
        &Address::generate(&env),
        &1000,
    );
    assert!(result.is_err());
}

#[test]
fn test_migrate_state_rejects_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let result = client.try_migrate_state(&attacker);
    assert!(result.is_err());
}

// ── Issue #2185: authentication and role checks on every admin entry point ──
//
// The tests above mock all auths, so they only prove the *role* check. The
// tests below prove that `require_auth` is enforced on the admin address (an
// address that holds the role but did not authorise the call is rejected) and
// that the caller-supplied address is the one that must authorise.

/// Assert that the last invocation recorded exactly one authorization: `who`
/// authorising `fn_name` on `contract` with `args`, and nothing else.
fn assert_requires_auth_of(
    env: &Env,
    who: &Address,
    contract: &Address,
    fn_name: &str,
    args: soroban_sdk::Vec<Val>,
) {
    assert_eq!(
        env.auths(),
        std::vec![(
            who.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    contract.clone(),
                    Symbol::new(env, fn_name),
                    args,
                )),
                sub_invocations: std::vec![],
            }
        )]
    );
}

/// An address that holds the Admin role but supplies no authorization must be
/// rejected by every admin entry point. A failed `require_auth` aborts the
/// invocation at the host (`Err(Err(_))`); a typed `Err(Ok(PredifiError))`
/// would mean the call got past the auth check before failing.
#[test]
fn test_admin_functions_reject_unauthenticated_admin() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let admin = Address::generate(&env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);
    let other = Address::generate(&env);

    // Drop every mocked authorization: `require_auth` is enforced from here on.
    env.set_auths(&[]);

    macro_rules! assert_needs_auth {
        ($name:literal, $call:expr) => {
            assert!(
                matches!($call, Err(Err(_))),
                concat!($name, " must require the admin's authorization")
            );
        };
    }

    assert_needs_auth!("set_fee_bps", client.try_set_fee_bps(&admin, &500));
    assert_needs_auth!("apply_fee_bps", client.try_apply_fee_bps(&admin));
    assert_needs_auth!(
        "cancel_fee_proposal",
        client.try_cancel_fee_proposal(&admin)
    );
    assert_needs_auth!(
        "set_max_predictions_per_user",
        client.try_set_max_predictions_per_user(&admin, &10)
    );
    assert_needs_auth!(
        "set_prediction_cooldown",
        client.try_set_prediction_cooldown(&admin, &60)
    );
    assert_needs_auth!(
        "set_resolution_delay",
        client.try_set_resolution_delay(&admin, &3600)
    );
    assert_needs_auth!(
        "set_claim_window",
        client.try_set_claim_window(&admin, &86400)
    );
    assert_needs_auth!(
        "set_min_pool_duration",
        client.try_set_min_pool_duration(&admin, &7200)
    );
    assert_needs_auth!("set_min_stake", client.try_set_min_stake(&admin, &100));
    assert_needs_auth!(
        "add_token_to_whitelist",
        client.try_add_token_to_whitelist(&admin, &other)
    );
    assert_needs_auth!(
        "remove_token_from_whitelist",
        client.try_remove_token_from_whitelist(&admin, &token_address)
    );
    assert_needs_auth!(
        "batch_add_tokens_to_whitelist",
        client.try_batch_add_tokens_to_whitelist(&admin, &vec![&env, other.clone()])
    );
    assert_needs_auth!(
        "batch_remove_tokens_whitelist",
        client.try_batch_remove_tokens_whitelist(&admin, &vec![&env, token_address.clone()])
    );
    assert_needs_auth!(
        "upgrade_contract",
        client.try_upgrade_contract(&admin, &BytesN::from_array(&env, &[0u8; 32]))
    );
    assert_needs_auth!("migrate_state", client.try_migrate_state(&admin));
    assert_needs_auth!(
        "set_fee_tiers",
        client.try_set_fee_tiers(
            &admin,
            &vec![
                &env,
                crate::FeeTier {
                    stake_threshold: 1000,
                    fee_bps: 100
                }
            ]
        )
    );
    assert_needs_auth!("set_treasury", client.try_set_treasury(&admin, &other));
    assert_needs_auth!(
        "withdraw_treasury",
        client.try_withdraw_treasury(&admin, &token_address, &1000, &other)
    );
    assert_needs_auth!(
        "emergency_withdraw",
        client.try_emergency_withdraw(&admin, &token_address, &other, &1000)
    );
    assert_needs_auth!("add_oracle", client.try_add_oracle(&admin, &other));
    assert_needs_auth!("remove_oracle", client.try_remove_oracle(&admin, &other));
    assert_needs_auth!(
        "init_oracle",
        client.try_init_oracle(&admin, &other, &300, &100)
    );
    assert_needs_auth!(
        "set_referral_cut_bps",
        client.try_set_referral_cut_bps(&admin, &500)
    );
    assert_needs_auth!(
        "set_referral_rate",
        client.try_set_referral_rate(&admin, &500)
    );
    assert_needs_auth!(
        "set_referral_volume_threshold",
        client.try_set_referral_volume_threshold(&admin, &1000)
    );
    assert_needs_auth!(
        "set_creator_incentive_bps",
        client.try_set_creator_incentive_bps(&admin, &100)
    );
    assert_needs_auth!(
        "set_creator_min_participants",
        client.try_set_creator_min_participants(&admin, &5)
    );
    assert_needs_auth!(
        "set_age_verifier",
        client.try_set_age_verifier(&admin, &BytesN::from_array(&env, &[1u8; 32]))
    );
    assert_needs_auth!(
        "set_pool_min_age",
        client.try_set_pool_min_age(&admin, &0, &18)
    );
    assert_needs_auth!(
        "add_sponsor_banner",
        client.try_add_sponsor_banner(
            &admin,
            &0,
            &other,
            &String::from_str(&env, "ipfs://banner"),
            &1
        )
    );
    assert_needs_auth!(
        "set_venue_capacity",
        client.try_set_venue_capacity(&admin, &100)
    );
    assert_needs_auth!(
        "configure_circuit_breaker",
        client.try_configure_circuit_breaker(&admin, &60, &1000, &10, &2)
    );
    assert_needs_auth!(
        "activate_circuit_breaker",
        client.try_activate_circuit_breaker(&admin, &String::from_str(&env, "reason"))
    );
    assert_needs_auth!(
        "check_anomaly_threshold",
        client.try_check_anomaly_threshold(&admin, &1)
    );
    assert_needs_auth!("resume_operations", client.try_resume_operations(&admin));

    // `pause`/`unpause` panic instead of returning a typed error.
    assert!(client.try_pause(&admin).is_err());
    assert!(!client.is_contract_paused());
    env.mock_all_auths();
    client.pause(&admin);
    env.set_auths(&[]);
    assert!(client.try_unpause(&admin).is_err());
    assert!(client.is_contract_paused());
}

/// When the call is authorised, the authorization recorded is the admin
/// address's own, for exactly the invoked function and arguments: the address
/// whose role is checked is the address that must sign.
#[test]
fn test_admin_functions_require_the_admin_address_to_authorize() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, token_address, _token, token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let admin = Address::generate(&env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);
    let new_treasury = Address::generate(&env);
    let oracle = Address::generate(&env);

    client.set_treasury(&admin, &new_treasury);
    assert_requires_auth_of(
        &env,
        &admin,
        &client.address,
        "set_treasury",
        (&admin, &new_treasury).into_val(&env),
    );

    client.add_oracle(&admin, &oracle);
    assert_requires_auth_of(
        &env,
        &admin,
        &client.address,
        "add_oracle",
        (&admin, &oracle).into_val(&env),
    );

    client.remove_oracle(&admin, &oracle);
    assert_requires_auth_of(
        &env,
        &admin,
        &client.address,
        "remove_oracle",
        (&admin, &oracle).into_val(&env),
    );

    token_admin.mint(&client.address, &1000);
    client.withdraw_treasury(&admin, &token_address, &1000, &new_treasury);
    assert_requires_auth_of(
        &env,
        &admin,
        &client.address,
        "withdraw_treasury",
        (&admin, &token_address, 1000i128, &new_treasury).into_val(&env),
    );
}

/// A caller that is authenticated but holds no role is rejected with
/// `Unauthorized` by the admin-gated setters that the tests above do not cover.
#[test]
fn test_remaining_admin_setters_reject_non_admin_with_unauthorized() {
    let env = Env::default();
    env.mock_all_auths();
    let (_ac_client, client, _token_address, _token, _token_admin, _treasury, _operator, _creator) =
        crate::test::setup(&env);
    let attacker = Address::generate(&env);
    let other = Address::generate(&env);

    macro_rules! assert_unauthorized {
        ($call:expr) => {
            assert_eq!($call.err(), Some(Ok(crate::PredifiError::Unauthorized)));
        };
    }

    assert_unauthorized!(client.try_apply_fee_bps(&attacker));
    assert_unauthorized!(client.try_cancel_fee_proposal(&attacker));
    assert_unauthorized!(
        client.try_batch_add_tokens_to_whitelist(&attacker, &vec![&env, other.clone()])
    );
    assert_unauthorized!(
        client.try_batch_remove_tokens_whitelist(&attacker, &vec![&env, other.clone()])
    );
    assert_unauthorized!(client.try_set_creator_incentive_bps(&attacker, &100));
    assert_unauthorized!(client.try_set_creator_min_participants(&attacker, &5));
    assert_unauthorized!(client.try_set_referral_cut_bps(&attacker, &500));
    assert_unauthorized!(
        client.try_set_age_verifier(&attacker, &BytesN::from_array(&env, &[1u8; 32]))
    );
    assert_unauthorized!(client.try_set_pool_min_age(&attacker, &0, &18));
    assert_unauthorized!(client.try_add_sponsor_banner(
        &attacker,
        &0,
        &other,
        &String::from_str(&env, "ipfs://banner"),
        &1
    ));
    assert_unauthorized!(client.try_set_venue_capacity(&attacker, &100));
    assert_unauthorized!(client.try_configure_circuit_breaker(&attacker, &60, &1000, &10, &2));
    assert_unauthorized!(client.try_resume_operations(&attacker));
    assert_unauthorized!(
        client.try_activate_circuit_breaker(&attacker, &String::from_str(&env, "reason"))
    );
    assert_unauthorized!(client.try_check_anomaly_threshold(&attacker, &1));
}

/// `check_anomaly_threshold` feeds the circuit-breaker window and can pause the
/// whole contract, so it must be limited to authenticated Admin/Operator
/// callers: an arbitrary account must not be able to trip the breaker.
#[test]
fn test_check_anomaly_threshold_only_trips_for_authenticated_privileged_caller() {
    let env = Env::default();
    env.mock_all_auths();
    let (ac_client, client, _token_address, _token, _token_admin, _treasury, operator, _creator) =
        crate::test::setup(&env);
    // The anomaly window is anchored at a non-zero timestamp.
    env.ledger().with_mut(|li| li.timestamp = 1_000);
    let admin = Address::generate(&env);
    ac_client.grant_role(&admin, &ROLE_ADMIN);
    // Trips once more than 500 volume is reported inside one window.
    client.configure_circuit_breaker(&admin, &60, &500, &3, &2);

    // Authenticated but unprivileged: rejected, breaker untouched.
    let attacker = Address::generate(&env);
    assert_eq!(
        client.try_check_anomaly_threshold(&attacker, &1_000_000),
        Err(Ok(crate::PredifiError::Unauthorized))
    );
    assert!(!client.is_contract_paused());

    // Privileged address that did not authorise the call: rejected.
    env.set_auths(&[]);
    assert!(matches!(
        client.try_check_anomaly_threshold(&admin, &1_000_000),
        Err(Err(_))
    ));
    env.mock_all_auths();
    assert!(!client.is_contract_paused());

    // An authenticated Operator and Admin can report volume; only the breach trips it.
    assert!(!client.check_anomaly_threshold(&operator, &200));
    assert!(!client.is_contract_paused());
    assert!(client.check_anomaly_threshold(&admin, &400));
    assert!(client.is_contract_paused());
}
