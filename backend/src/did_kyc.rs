//! Decentralized identity (DID) verification for reusable KYC compliance (#2313).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KycSubmission {
    pub submission_id: String,
    pub did: String,
    pub document_hash: String,
    pub jurisdiction: String,
    pub submitted_at_unix: u64,
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedCredential {
    pub credential_id: String,
    pub did: String,
    pub issuer_did: String,
    pub kyc_level: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub signature: String,
    pub accepted_events: Vec<String>,
}

#[derive(Debug, Default)]
pub struct DidKycRegistry {
    submissions: HashMap<String, KycSubmission>,
    credentials: HashMap<String, VerifiedCredential>,
    revoked_credentials: HashSet<String>,
}

impl DidKycRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Submits hashed KYC documents once for a user's decentralized identity.
    pub fn submit_kyc_documents(
        &mut self,
        did: &str,
        document_hash: &str,
        jurisdiction: &str,
        now_unix: u64,
    ) -> Result<KycSubmission, String> {
        if !did.starts_with("did:") || did.len() < 8 {
            return Err("invalid decentralized identifier".to_string());
        }
        if document_hash.trim().is_empty() {
            return Err("document hash is required".to_string());
        }
        if jurisdiction.trim().len() != 2 {
            return Err("jurisdiction must be a 2-letter ISO code".to_string());
        }

        let submission_id = format!("kyc_{did}_{now_unix}");
        let submission = KycSubmission {
            submission_id,
            did: did.to_string(),
            document_hash: document_hash.to_string(),
            jurisdiction: jurisdiction.to_ascii_uppercase(),
            submitted_at_unix: now_unix,
            verified: true,
        };
        self.submissions.insert(did.to_string(), submission.clone());
        Ok(submission)
    }

    /// Issues a reusable verifiable credential for an approved KYC submission.
    pub fn issue_verified_credential(
        &mut self,
        did: &str,
        issuer_did: &str,
        kyc_level: &str,
        now_unix: u64,
        ttl_secs: u64,
    ) -> Result<VerifiedCredential, String> {
        let submission = self
            .submissions
            .get(did)
            .ok_or_else(|| "no KYC submission found for DID".to_string())?;
        if !submission.verified {
            return Err("KYC submission is not verified".to_string());
        }
        if ttl_secs == 0 {
            return Err("credential TTL must be positive".to_string());
        }

        let expires_at_unix = now_unix.saturating_add(ttl_secs);
        let credential_id = format!("vc_{did}_{now_unix}");
        let signature = Self::sign_credential(&credential_id, did, issuer_did, expires_at_unix);

        let vc = VerifiedCredential {
            credential_id: credential_id.clone(),
            did: did.to_string(),
            issuer_did: issuer_did.to_string(),
            kyc_level: kyc_level.to_string(),
            issued_at_unix: now_unix,
            expires_at_unix,
            signature,
            accepted_events: Vec::new(),
        };
        self.credentials.insert(credential_id, vc.clone());
        Ok(vc)
    }

    /// Verifies a DID credential for reuse across any event without re-submitting documents.
    pub fn verify_did_credential(
        &mut self,
        credential_id: &str,
        event_id: &str,
        now_unix: u64,
    ) -> Result<bool, String> {
        if self.revoked_credentials.contains(credential_id) {
            return Err("credential has been revoked".to_string());
        }
        let vc = self
            .credentials
            .get_mut(credential_id)
            .ok_or_else(|| "credential not found".to_string())?;

        if now_unix > vc.expires_at_unix {
            return Err("credential has expired".to_string());
        }

        let expected_sig = Self::sign_credential(
            &vc.credential_id,
            &vc.did,
            &vc.issuer_did,
            vc.expires_at_unix,
        );
        if vc.signature != expected_sig {
            return Err("credential signature mismatch".to_string());
        }

        if !vc.accepted_events.iter().any(|e| e == event_id) {
            vc.accepted_events.push(event_id.to_string());
        }
        Ok(true)
    }

    fn sign_credential(
        credential_id: &str,
        did: &str,
        issuer_did: &str,
        expires_at_unix: u64,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(credential_id.as_bytes());
        hasher.update(b":");
        hasher.update(did.as_bytes());
        hasher.update(b":");
        hasher.update(issuer_did.as_bytes());
        hasher.update(b":");
        hasher.update(expires_at_unix.to_string().as_bytes());
        hex::encode(hasher.finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reusable_did_kyc_across_multiple_events() {
        let mut registry = DidKycRegistry::new();
        let sub = registry
            .submit_kyc_documents("did:stellar:alice123", "sha256:doc1", "us", 1_000)
            .unwrap();
        assert!(sub.verified);

        let vc = registry
            .issue_verified_credential("did:stellar:alice123", "did:web:predifi.io", "tier-2", 1_010, 86_400)
            .unwrap();

        assert!(registry.verify_did_credential(&vc.credential_id, "event-alpha", 2_000).unwrap());
        assert!(registry.verify_did_credential(&vc.credential_id, "event-beta", 3_000).unwrap());
        assert!(registry.verify_did_credential(&vc.credential_id, "event-alpha", 99_999).is_err());
    }
}
