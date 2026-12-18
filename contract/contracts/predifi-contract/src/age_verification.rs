//! # Age verification for age-restricted pools (Issue #2295)
//!
//! Lets a participant prove they meet a pool's minimum age **without the
//! contract ever seeing their date of birth**.
//!
//! ## Trust model
//!
//! Verifying a full zk-SNARK inside the contract is far beyond Soroban's
//! instruction budget, so the zero-knowledge part happens off-chain: a
//! configured *verifier* (a service holding an Ed25519 key) checks the user's
//! proof of `age >= min_age` and signs a canonical statement. The contract
//! verifies that signature on-chain. The statement contains only
//! `(contract, user, pool_id, min_age, expires_at)` – no date of birth, no
//! document data – so on-chain observers learn only "this address is at least
//! `min_age`".
//!
//! ## Flow
//!
//! 1. Admin calls `set_age_verifier` once and `set_pool_min_age` per restricted pool.
//! 2. The user calls `generate_age_proof` (a pure view) to obtain the digest
//!    their proving service must sign.
//! 3. The user submits the signature through `verify_age_proof_on_chain`.
//! 4. `place_prediction` calls `reject_underage_purchase` logic and refuses
//!    users without an unexpired proof.

use soroban_sdk::{contractimpl, contracttype, xdr::ToXdr, Address, Bytes, BytesN, Env, Symbol};

use crate::{
    DataKey, ExtKey, PredifiContract, PredifiContractArgs, PredifiContractClient, PredifiError,
};

/// Domain separator so a signature for this statement cannot be replayed as
/// any other kind of message.
const AGE_PROOF_DOMAIN: &[u8] = b"predifi:age-proof:v1";

/// Highest minimum age an admin may configure.
pub const MAX_MIN_AGE: u32 = 120;

/// A stored, accepted age proof.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgeProofRecord {
    /// The age threshold the proof attests to.
    pub min_age: u32,
    /// Ledger timestamp after which the proof is no longer valid.
    pub expires_at: u64,
}

impl PredifiContract {
    /// Canonical digest the verifier must sign for a given statement.
    fn age_proof_digest(
        env: &Env,
        user: &Address,
        pool_id: u64,
        min_age: u32,
        expires_at: u64,
    ) -> BytesN<32> {
        let mut msg = Bytes::from_slice(env, AGE_PROOF_DOMAIN);
        msg.append(&env.current_contract_address().to_xdr(env));
        msg.append(&user.clone().to_xdr(env));
        msg.append(&pool_id.to_xdr(env));
        msg.append(&min_age.to_xdr(env));
        msg.append(&expires_at.to_xdr(env));
        env.crypto().sha256(&msg).to_bytes()
    }

    /// Internal gate used by `place_prediction`: errors if the pool is
    /// age-restricted and `user` has no unexpired proof covering it.
    pub(crate) fn check_age_gate(
        env: &Env,
        user: &Address,
        pool_id: u64,
    ) -> Result<(), PredifiError> {
        let required: u32 = match env
            .storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::PoolMinAge(pool_id)))
        {
            Some(v) => v,
            None => return Ok(()),
        };
        if required == 0 {
            return Ok(());
        }
        let record: Option<AgeProofRecord> = env
            .storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::AgeProof(user.clone(), pool_id)));
        match record {
            Some(r) if r.min_age >= required && r.expires_at > env.ledger().timestamp() => Ok(()),
            _ => Err(PredifiError::AgeVerificationRequired),
        }
    }
}

#[contractimpl]
impl PredifiContract {
    /// Set the Ed25519 public key of the trusted age-proof verifier (admin only).
    pub fn set_age_verifier(
        env: Env,
        admin: Address,
        verifier: BytesN<32>,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        admin.require_auth();
        Self::require_admin_role(&env, &admin, "set_age_verifier")?;
        env.storage()
            .persistent()
            .set(&DataKey::Ext(ExtKey::AgeVerifier), &verifier);
        Self::extend_persistent(&env, &DataKey::Ext(ExtKey::AgeVerifier));
        env.events()
            .publish((Symbol::new(&env, "age_verifier_set"),), verifier);
        Ok(())
    }

    /// Restrict a pool to participants of at least `min_age` years (admin only).
    /// `min_age == 0` removes the restriction.
    pub fn set_pool_min_age(
        env: Env,
        admin: Address,
        pool_id: u64,
        min_age: u32,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        admin.require_auth();
        Self::require_admin_role(&env, &admin, "set_pool_min_age")?;
        if min_age > MAX_MIN_AGE {
            return Err(PredifiError::InvalidData);
        }
        if !env.storage().persistent().has(&DataKey::Pool(pool_id)) {
            return Err(PredifiError::PoolNotFound);
        }
        let key = DataKey::Ext(ExtKey::PoolMinAge(pool_id));
        env.storage().persistent().set(&key, &min_age);
        Self::extend_persistent(&env, &key);
        env.events()
            .publish((Symbol::new(&env, "pool_min_age_set"), pool_id), min_age);
        Ok(())
    }

    /// Minimum age configured for a pool (`0` = unrestricted).
    pub fn get_pool_min_age(env: Env, pool_id: u64) -> u32 {
        env.storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::PoolMinAge(pool_id)))
            .unwrap_or(0)
    }

    /// Returns the digest the age verifier must sign to attest that `user` is
    /// at least `min_age` for `pool_id` until `expires_at`.
    ///
    /// Pure view: the user's date of birth is never an input.
    pub fn generate_age_proof(
        env: Env,
        user: Address,
        pool_id: u64,
        min_age: u32,
        expires_at: u64,
    ) -> BytesN<32> {
        Self::age_proof_digest(&env, &user, pool_id, min_age, expires_at)
    }

    /// Verify the verifier's signature over the age statement and record it.
    ///
    /// # Errors
    /// * `AgeVerifierNotSet` — no verifier key configured.
    /// * `AgeProofInvalid` — proof expired, or `min_age` is below the pool's requirement.
    ///
    /// An invalid signature traps (Soroban's `ed25519_verify` has no soft-fail).
    pub fn verify_age_proof_on_chain(
        env: Env,
        user: Address,
        pool_id: u64,
        min_age: u32,
        expires_at: u64,
        signature: BytesN<64>,
    ) -> Result<(), PredifiError> {
        Self::require_not_paused(&env)?;
        user.require_auth();

        let verifier: BytesN<32> = env
            .storage()
            .persistent()
            .get(&DataKey::Ext(ExtKey::AgeVerifier))
            .ok_or(PredifiError::InvalidData)?;

        if expires_at <= env.ledger().timestamp() {
            return Err(PredifiError::InvalidData);
        }
        let required = Self::get_pool_min_age(env.clone(), pool_id);
        if min_age < required {
            return Err(PredifiError::InvalidData);
        }

        let digest = Self::age_proof_digest(&env, &user, pool_id, min_age, expires_at);
        env.crypto().ed25519_verify(
            &verifier,
            &Bytes::from_array(&env, &digest.to_array()),
            &signature,
        );

        let key = DataKey::Ext(ExtKey::AgeProof(user.clone(), pool_id));
        env.storage().persistent().set(
            &key,
            &AgeProofRecord {
                min_age,
                expires_at,
            },
        );
        Self::extend_persistent(&env, &key);
        env.events().publish(
            (Symbol::new(&env, "age_verified"), pool_id),
            (user, min_age),
        );
        Ok(())
    }

    /// Whether `user` currently holds a valid proof satisfying `pool_id`.
    pub fn is_age_verified(env: Env, user: Address, pool_id: u64) -> bool {
        Self::check_age_gate(&env, &user, pool_id).is_ok()
    }

    /// Rejects the purchase if `user` is underage for the pool.
    ///
    /// Runs the same check `place_prediction` performs, so front ends can
    /// pre-flight it. Returns `AgeVerificationRequired` when rejected.
    pub fn reject_underage_purchase(
        env: Env,
        user: Address,
        pool_id: u64,
    ) -> Result<(), PredifiError> {
        Self::check_age_gate(&env, &user, pool_id)
    }
}
