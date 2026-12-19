use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaxFormat {
    Vat,
    Gst,
    SalesTax,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaxBreakdown {
    pub region: String,
    pub format: TaxFormat,
    pub rate_bps: u32,
    pub subtotal_cents: u64,
    pub tax_cents: u64,
    pub total_cents: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaxReceipt {
    pub receipt_id: String,
    pub order_id: String,
    pub buyer_email: String,
    pub breakdown: TaxBreakdown,
    pub pdf_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailDispatchRecord {
    pub receipt_id: String,
    pub recipient: String,
    pub subject: String,
    pub attachment_size: usize,
}

pub fn apply_regional_tax_rules(region: &str, subtotal_cents: u64) -> TaxBreakdown {
    let normalized = region.trim().to_ascii_uppercase();
    let (format, rate_bps) = match normalized.as_str() {
        "EU" | "GB" | "DE" | "FR" => (TaxFormat::Vat, 2000),
        "AU" | "CA" | "SG" | "IN" => (TaxFormat::Gst, 1000),
        _ => (TaxFormat::SalesTax, 825),
    };
    let tax_cents = (subtotal_cents * u64::from(rate_bps) + 5_000) / 10_000;
    TaxBreakdown {
        region: normalized,
        format,
        rate_bps,
        subtotal_cents,
        tax_cents,
        total_cents: subtotal_cents + tax_cents,
    }
}

pub fn generate_tax_receipt(
    order_id: &str,
    buyer_email: &str,
    region: &str,
    subtotal_cents: u64,
) -> Result<TaxReceipt, String> {
    if order_id.trim().is_empty() || buyer_email.trim().is_empty() {
        return Err("order_id and buyer_email are required".to_string());
    }
    let breakdown = apply_regional_tax_rules(region, subtotal_cents);
    let receipt_id = format!("rcpt-{}-{}", breakdown.region, order_id.trim());
    let pdf_body = format!(
        "%PDF-1.4\nReceipt: {receipt_id}\nOrder: {order_id}\nFormat: {:?}\nSubtotal: {}\nTax: {}\nTotal: {}\n%%EOF\n",
        breakdown.format, breakdown.subtotal_cents, breakdown.tax_cents, breakdown.total_cents
    );
    Ok(TaxReceipt {
        receipt_id,
        order_id: order_id.trim().to_string(),
        buyer_email: buyer_email.trim().to_string(),
        breakdown,
        pdf_bytes: pdf_body.into_bytes(),
    })
}

pub fn email_tax_receipt(receipt: &TaxReceipt) -> Result<EmailDispatchRecord, String> {
    if !receipt.buyer_email.contains('@') {
        return Err("invalid buyer_email".to_string());
    }
    Ok(EmailDispatchRecord {
        receipt_id: receipt.receipt_id.clone(),
        recipient: receipt.buyer_email.clone(),
        subject: format!("Tax Receipt {} for Order {}", receipt.receipt_id, receipt.order_id),
        attachment_size: receipt.pdf_bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_emails_regional_tax_receipt() {
        let receipt = generate_tax_receipt("ord-100", "buyer@example.com", "DE", 10_000)
            .expect("receipt should generate");
        assert_eq!(receipt.breakdown.format, TaxFormat::Vat);
        assert_eq!(receipt.breakdown.tax_cents, 2_000);
        assert_eq!(receipt.breakdown.total_cents, 12_000);
        assert!(receipt.pdf_bytes.starts_with(b"%PDF-1.4"));

        let dispatch = email_tax_receipt(&receipt).expect("email should dispatch");
        assert_eq!(dispatch.recipient, "buyer@example.com");
        assert!(dispatch.attachment_size > 0);
    }
}
