//! Offline ticket validation mode for poor connectivity venues (#2309).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedTicketProof {
    pub ticket_id: String,
    pub event_id: String,
    pub owner_pubkey: String,
    pub proof_digest: String,
    pub expires_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineScanRecord {
    pub ticket_id: String,
    pub scanner_id: String,
    pub scanned_at_unix: u64,
    pub valid: bool,
}

#[derive(Debug, Default)]
pub struct OfflineGateValidator {
    cached_proofs: HashMap<String, CachedTicketProof>,
    pending_scans: Vec<OfflineScanRecord>,
    synced_tickets: HashSet<String>,
}

impl OfflineGateValidator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compute_proof_digest(ticket_id: &str, event_id: &str, owner_pubkey: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(ticket_id.as_bytes());
        hasher.update(b"|");
        hasher.update(event_id.as_bytes());
        hasher.update(b"|");
        hasher.update(owner_pubkey.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Pre-loads cryptographic ticket proofs onto the gate scanner for offline operation.
    pub fn cache_validation_proofs(&mut self, proofs: Vec<CachedTicketProof>) -> usize {
        let mut inserted = 0;
        for proof in proofs {
            self.cached_proofs.insert(proof.ticket_id.clone(), proof);
            inserted += 1;
        }
        inserted
    }

    /// Validates a ticket locally without network connectivity using cached proofs.
    pub fn validate_ticket_offline(
        &mut self,
        ticket_id: &str,
        presented_digest: &str,
        scanner_id: &str,
        now_unix: u64,
    ) -> Result<OfflineScanRecord, String> {
        let proof = self
            .cached_proofs
            .get(ticket_id)
            .ok_or_else(|| "ticket proof not cached".to_string())?;

        if now_unix > proof.expires_at_unix {
            return Err("cached proof expired".to_string());
        }
        if self.synced_tickets.contains(ticket_id)
            || self.pending_scans.iter().any(|s| s.ticket_id == ticket_id && s.valid)
        {
            return Err("ticket already scanned offline".to_string());
        }

        let valid = proof.proof_digest == presented_digest;
        let record = OfflineScanRecord {
            ticket_id: ticket_id.to_string(),
            scanner_id: scanner_id.to_string(),
            scanned_at_unix: now_unix,
            valid,
        };
        if !valid {
            return Err("invalid ticket cryptographic proof".to_string());
        }
        self.pending_scans.push(record.clone());
        Ok(record)
    }

    /// Flushes buffered offline scans once connectivity is restored.
    pub fn sync_offline_scans(&mut self) -> Vec<OfflineScanRecord> {
        let flushed = std::mem::take(&mut self.pending_scans);
        for scan in &flushed {
            if scan.valid {
                self.synced_tickets.insert(scan.ticket_id.clone());
            }
        }
        flushed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_offline_cache_validate_and_sync() {
        let mut gate = OfflineGateValidator::new();
        let digest = OfflineGateValidator::compute_proof_digest("tkt-1", "evt-1", "GUSER1");
        gate.cache_validation_proofs(vec![CachedTicketProof {
            ticket_id: "tkt-1".to_string(),
            event_id: "evt-1".to_string(),
            owner_pubkey: "GUSER1".to_string(),
            proof_digest: digest.clone(),
            expires_at_unix: 10_000,
        }]);

        let scan = gate
            .validate_ticket_offline("tkt-1", &digest, "gate-a", 5_000)
            .unwrap();
        assert!(scan.valid);

        // Double scan offline must be rejected.
        assert!(gate
            .validate_ticket_offline("tkt-1", &digest, "gate-b", 5_010)
            .is_err());

        let synced = gate.sync_offline_scans();
        assert_eq!(synced.len(), 1);
        assert!(gate.sync_offline_scans().is_empty());
    }
}
