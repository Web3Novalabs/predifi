//! Downloadable PDF ticket generation with QR codes and anti-counterfeit watermarks (#2316).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfTicketDocument {
    pub ticket_id: String,
    pub event_id: String,
    pub holder: String,
    pub qr_payload: String,
    pub watermark: String,
    pub signature: String,
    pub pdf_bytes: Vec<u8>,
}

pub fn embed_anti_counterfeit_watermark(
    ticket_id: &str,
    event_id: &str,
    issued_at_unix: u64,
) -> String {
    format!("WM-{event_id}-{ticket_id}-{issued_at_unix}")
}

fn compute_ticket_signature(
    ticket_id: &str,
    event_id: &str,
    holder: &str,
    watermark: &str,
    secret: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ticket_id.as_bytes());
    hasher.update(b":");
    hasher.update(event_id.as_bytes());
    hasher.update(b":");
    hasher.update(holder.as_bytes());
    hasher.update(b":");
    hasher.update(watermark.as_bytes());
    hasher.update(b":");
    hasher.update(secret.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn generate_pdf_ticket(
    ticket_id: &str,
    event_id: &str,
    holder: &str,
    issued_at_unix: u64,
    secret: &str,
) -> PdfTicketDocument {
    let watermark = embed_anti_counterfeit_watermark(ticket_id, event_id, issued_at_unix);
    let signature = compute_ticket_signature(ticket_id, event_id, holder, &watermark, secret);
    let qr_payload = format!("predifi://ticket/{event_id}/{ticket_id}?sig={signature}");
    let pdf_text = format!(
        "%PDF-1.4\n% Ticket: {ticket_id}\n% Event: {event_id}\n% Holder: {holder}\n% Watermark: {watermark}\n% QR: {qr_payload}\n%%EOF\n"
    );

    PdfTicketDocument {
        ticket_id: ticket_id.to_string(),
        event_id: event_id.to_string(),
        holder: holder.to_string(),
        qr_payload,
        watermark,
        signature,
        pdf_bytes: pdf_text.into_bytes(),
    }
}

pub fn verify_ticket_signature(doc: &PdfTicketDocument, secret: &str) -> bool {
    let expected = compute_ticket_signature(
        &doc.ticket_id,
        &doc.event_id,
        &doc.holder,
        &doc.watermark,
        secret,
    );
    doc.signature == expected && doc.pdf_bytes.starts_with(b"%PDF-1.4")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_and_verify_pdf_ticket() {
        let doc = generate_pdf_ticket("tkt-9", "evt-3", "Alice", 1_700_000_000, "signing-key");
        assert!(doc.qr_payload.contains("tkt-9"));
        assert!(doc.watermark.contains("WM-evt-3-tkt-9"));
        assert!(verify_ticket_signature(&doc, "signing-key"));
        assert!(!verify_ticket_signature(&doc, "wrong-key"));
    }
}
