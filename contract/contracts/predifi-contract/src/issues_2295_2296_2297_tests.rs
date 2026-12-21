//! Tests for #2295 (age verification), #2296 (sponsor banners) and
//! #2297 (collaborative workspaces).

#![cfg(test)]

use crate::test::{ROLE_ADMIN, ROLE_OPERATOR};
use crate::{PoolConfig, PredifiContractClient, PredifiError, SyncOutcome, WorkspaceChange};
use ed25519_dalek::{Signer, SigningKey};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    vec, Address, BytesN, Env, String,
};

struct Ctx<'a> {
    client: PredifiContractClient<'a>,
    admin: Address,
    operator: Address,
    creator: Address,
    token: Address,
}

fn ctx(env: &Env) -> Ctx<'_> {
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.timestamp = 1_000);
    let (ac, client, token, _t, _ta, _tr, operator, creator) = crate::test::setup(env);
    let admin = Address::generate(env);
    ac.grant_role(&admin, &ROLE_ADMIN);
    ac.grant_role(&operator, &ROLE_OPERATOR);
    Ctx {
        client,
        admin,
        operator,
        creator,
        token,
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
            description: String::from_str(env, "pool"),
            metadata_url: String::from_str(env, "ipfs://x"),
            min_stake: 1i128,
            max_stake: 0i128,
            max_total_stake: 0i128,
            min_total_stake: 1i128,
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

fn text(env: &Env, s: &str) -> String {
    String::from_str(env, s)
}

// ── #2295 ───────────────────────────────────────────────────────────────────

fn verifier_key() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

fn set_verifier(env: &Env, c: &Ctx, key: &SigningKey) {
    c.client.set_age_verifier(
        &c.admin,
        &BytesN::from_array(env, &key.verifying_key().to_bytes()),
    );
}

fn sign(
    env: &Env,
    c: &Ctx,
    key: &SigningKey,
    user: &Address,
    pool: u64,
    age: u32,
    exp: u64,
) -> BytesN<64> {
    let digest = c.client.generate_age_proof(user, &pool, &age, &exp);
    BytesN::from_array(env, &key.sign(&digest.to_array()).to_bytes())
}

#[test]
fn age_unrestricted_pool_has_no_gate() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let user = Address::generate(&env);
    assert_eq!(c.client.get_pool_min_age(&pool), 0);
    assert!(c.client.is_age_verified(&user, &pool));
    c.client.reject_underage_purchase(&user, &pool);
}

#[test]
fn age_restricted_pool_rejects_unverified_user() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    c.client.set_pool_min_age(&c.admin, &pool, &18u32);
    let user = Address::generate(&env);
    assert_eq!(
        c.client.try_reject_underage_purchase(&user, &pool),
        Err(Ok(PredifiError::AgeVerificationRequired))
    );
    assert_eq!(
        c.client
            .try_place_prediction(&user, &pool, &10i128, &0u32, &None, &None),
        Err(Ok(PredifiError::AgeVerificationRequired))
    );
}

#[test]
fn age_valid_proof_unlocks_pool_until_expiry() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let key = verifier_key();
    set_verifier(&env, &c, &key);
    c.client.set_pool_min_age(&c.admin, &pool, &18u32);
    let user = Address::generate(&env);
    let sig = sign(&env, &c, &key, &user, pool, 21, 5_000);
    c.client
        .verify_age_proof_on_chain(&user, &pool, &21u32, &5_000u64, &sig);
    assert!(c.client.is_age_verified(&user, &pool));
    c.client.reject_underage_purchase(&user, &pool);

    env.ledger().with_mut(|li| li.timestamp = 5_000);
    assert!(!c.client.is_age_verified(&user, &pool));
}

#[test]
fn age_proof_below_pool_minimum_is_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let key = verifier_key();
    set_verifier(&env, &c, &key);
    c.client.set_pool_min_age(&c.admin, &pool, &21u32);
    let user = Address::generate(&env);
    let sig = sign(&env, &c, &key, &user, pool, 18, 5_000);
    assert_eq!(
        c.client
            .try_verify_age_proof_on_chain(&user, &pool, &18u32, &5_000u64, &sig),
        Err(Ok(PredifiError::InvalidData))
    );
}

#[test]
fn age_expired_proof_and_missing_verifier_are_rejected() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let user = Address::generate(&env);
    let sig = BytesN::from_array(&env, &[0u8; 64]);
    assert_eq!(
        c.client
            .try_verify_age_proof_on_chain(&user, &pool, &18u32, &5_000u64, &sig),
        Err(Ok(PredifiError::InvalidData))
    );
    set_verifier(&env, &c, &verifier_key());
    assert_eq!(
        c.client
            .try_verify_age_proof_on_chain(&user, &pool, &18u32, &1_000u64, &sig),
        Err(Ok(PredifiError::InvalidData))
    );
}

#[test]
fn age_forged_signature_does_not_verify() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    set_verifier(&env, &c, &verifier_key());
    c.client.set_pool_min_age(&c.admin, &pool, &18u32);
    let user = Address::generate(&env);
    let rogue = SigningKey::from_bytes(&[9u8; 32]);
    let sig = sign(&env, &c, &rogue, &user, pool, 18, 5_000);
    assert!(c
        .client
        .try_verify_age_proof_on_chain(&user, &pool, &18u32, &5_000u64, &sig)
        .is_err());
    assert!(!c.client.is_age_verified(&user, &pool));
}

#[test]
fn age_admin_setters_require_admin_and_validate() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let nobody = Address::generate(&env);
    assert_eq!(
        c.client.try_set_pool_min_age(&nobody, &pool, &18u32),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client.try_set_pool_min_age(&c.admin, &pool, &200u32),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(
        c.client.try_set_pool_min_age(&c.admin, &999u64, &18u32),
        Err(Ok(PredifiError::PoolNotFound))
    );
}

// ── #2296 ───────────────────────────────────────────────────────────────────

fn add_banner(env: &Env, c: &Ctx, pool: u64, weight: u32) -> u32 {
    c.client.add_sponsor_banner(
        &c.admin,
        &pool,
        &Address::generate(env),
        &text(env, "ipfs://banner"),
        &weight,
    )
}

#[test]
fn sponsor_rotation_requires_banners() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    assert_eq!(
        c.client.try_rotate_sponsor_banners(&pool),
        Err(Ok(PredifiError::InvalidData))
    );
}

#[test]
fn sponsor_rotation_is_weighted_and_rate_limited() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let heavy = add_banner(&env, &c, pool, 1_000);
    add_banner(&env, &c, pool, 1);

    let first = c.client.rotate_sponsor_banners(&pool);
    assert_eq!(c.client.get_current_sponsor_banner(&pool), Some(first));
    assert_eq!(c.client.rotate_sponsor_banners(&pool), first);

    let mut heavy_hits = 0;
    for i in 1..=40u64 {
        env.ledger().with_mut(|li| li.timestamp = 1_000 + i * 61);
        if c.client.rotate_sponsor_banners(&pool) == heavy {
            heavy_hits += 1;
        }
    }
    assert!(heavy_hits >= 30, "heavy banner shown {heavy_hits}/40");
}

#[test]
fn sponsor_impressions_clicks_and_report() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let b0 = add_banner(&env, &c, pool, 1);
    let b1 = add_banner(&env, &c, pool, 1);
    for clicked in [false, false, false, true] {
        c.client
            .record_sponsor_impression(&c.operator, &pool, &b0, &clicked);
    }
    let report = c.client.generate_sponsor_report(&pool);
    assert_eq!(report.len(), 2);
    let r0 = report.get(b0).unwrap();
    assert_eq!((r0.impressions, r0.clicks, r0.ctr_bps), (4, 1, 2_500));
    let r1 = report.get(b1).unwrap();
    assert_eq!((r1.impressions, r1.clicks, r1.ctr_bps), (0, 0, 0));
}

#[test]
fn sponsor_access_and_validation() {
    let env = Env::default();
    let c = ctx(&env);
    let pool = make_pool(&env, &c);
    let b = add_banner(&env, &c, pool, 5);
    let nobody = Address::generate(&env);
    assert_eq!(
        c.client
            .try_record_sponsor_impression(&nobody, &pool, &b, &false),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client
            .try_record_sponsor_impression(&c.operator, &pool, &99u32, &false),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(
        c.client
            .try_add_sponsor_banner(&c.admin, &pool, &nobody, &text(&env, "x"), &0u32),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(
        c.client
            .try_add_sponsor_banner(&nobody, &pool, &nobody, &text(&env, "x"), &1u32),
        Err(Ok(PredifiError::Unauthorized))
    );
}

// ── #2297 ───────────────────────────────────────────────────────────────────

#[test]
fn workspace_create_and_collaborate() {
    let env = Env::default();
    let c = ctx(&env);
    let bob = Address::generate(&env);
    let id = c.client.create_workspace(
        &c.creator,
        &text(&env, "launch"),
        &vec![&env, bob.clone(), c.creator.clone()],
    );
    assert_eq!(c.client.get_workspace(&id).members.len(), 2);

    assert_eq!(
        c.client.sync_workspace_changes(
            &bob,
            &id,
            &0u32,
            &WorkspaceChange::SetDetails(text(&env, "v1"))
        ),
        SyncOutcome::Applied(1)
    );
    assert_eq!(
        c.client.sync_workspace_changes(
            &c.creator,
            &id,
            &1u32,
            &WorkspaceChange::AssignTask(text(&env, "book venue"), bob.clone())
        ),
        SyncOutcome::Applied(2)
    );
    c.client.sync_workspace_changes(
        &bob,
        &id,
        &2u32,
        &WorkspaceChange::AddComment(text(&env, "on it")),
    );
    let ws = c.client.get_workspace(&id);
    assert_eq!(ws.details, text(&env, "v1"));
    assert_eq!(ws.tasks.len(), 1);
    assert_eq!(ws.comments.len(), 1);
    assert_eq!(ws.revision, 3);
}

#[test]
fn workspace_stale_edit_becomes_conflict_and_owner_resolves() {
    let env = Env::default();
    let c = ctx(&env);
    let bob = Address::generate(&env);
    let id = c
        .client
        .create_workspace(&c.creator, &text(&env, "w"), &vec![&env, bob.clone()]);

    c.client.sync_workspace_changes(
        &c.creator,
        &id,
        &0u32,
        &WorkspaceChange::SetDetails(text(&env, "owner")),
    );
    let out = c.client.sync_workspace_changes(
        &bob,
        &id,
        &0u32,
        &WorkspaceChange::SetDetails(text(&env, "bob")),
    );
    assert_eq!(out, SyncOutcome::Conflict(0));
    let ws = c.client.get_workspace(&id);
    assert_eq!(ws.details, text(&env, "owner"));
    assert_eq!(ws.conflicts.len(), 1);

    assert_eq!(
        c.client.try_resolve_edit_conflict(&bob, &id, &0u32, &true),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client
            .resolve_edit_conflict(&c.creator, &id, &0u32, &true),
        2
    );
    let ws = c.client.get_workspace(&id);
    assert_eq!(ws.details, text(&env, "bob"));
    assert_eq!(ws.conflicts.len(), 0);
    assert_eq!(
        c.client
            .try_resolve_edit_conflict(&c.creator, &id, &0u32, &true),
        Err(Ok(PredifiError::InvalidData))
    );
}

#[test]
fn workspace_reject_conflict_keeps_details() {
    let env = Env::default();
    let c = ctx(&env);
    let bob = Address::generate(&env);
    let id = c
        .client
        .create_workspace(&c.creator, &text(&env, "w"), &vec![&env, bob.clone()]);
    c.client.sync_workspace_changes(
        &c.creator,
        &id,
        &0u32,
        &WorkspaceChange::SetDetails(text(&env, "owner")),
    );
    c.client.sync_workspace_changes(
        &bob,
        &id,
        &0u32,
        &WorkspaceChange::SetDetails(text(&env, "bob")),
    );
    assert_eq!(
        c.client
            .resolve_edit_conflict(&c.creator, &id, &0u32, &false),
        1
    );
    assert_eq!(c.client.get_workspace(&id).details, text(&env, "owner"));
}

#[test]
fn workspace_access_control_and_validation() {
    let env = Env::default();
    let c = ctx(&env);
    let id = c
        .client
        .create_workspace(&c.creator, &text(&env, "w"), &vec![&env]);
    let outsider = Address::generate(&env);
    assert_eq!(
        c.client.try_sync_workspace_changes(
            &outsider,
            &id,
            &0u32,
            &WorkspaceChange::AddComment(text(&env, "hi"))
        ),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client.try_sync_workspace_changes(
            &c.creator,
            &id,
            &0u32,
            &WorkspaceChange::AssignTask(text(&env, "t"), outsider.clone())
        ),
        Err(Ok(PredifiError::Unauthorized))
    );
    assert_eq!(
        c.client.try_sync_workspace_changes(
            &c.creator,
            &id,
            &0u32,
            &WorkspaceChange::AddComment(text(&env, ""))
        ),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(
        c.client.try_get_workspace(&42u64),
        Err(Ok(PredifiError::InvalidData))
    );
    assert_eq!(
        c.client
            .try_create_workspace(&c.creator, &text(&env, ""), &vec![&env]),
        Err(Ok(PredifiError::InvalidData))
    );
}
