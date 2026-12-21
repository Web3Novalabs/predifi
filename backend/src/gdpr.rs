//! GDPR data portability (Article 20) and right-to-deletion (Article 17)
//! compliance (Issue #2311).
//!
//! Provides:
//! - [`export_user_data`]: aggregates all personal and activity data for a
//!   wallet address across platform services into a machine-readable JSON export.
//! - [`request_data_deletion`]: executes a transactional cascading soft-deletion
//!   across user accounts, email preferences, push subscriptions, notifications,
//!   interests, waitlist entries, and recurring templates while preserving
//!   anonymized analytics.
//! - [`anonymize_historical_records`]: deterministically pseudonymizes historical
//!   prediction, referral, creator, and statistical records using keyed
//!   HMAC-SHA256 (`anon_<48-hex>`, 53 chars, fitting all `VARCHAR(56)` columns)
//!   so platform analytics remain accurate with zero recoverable PII.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool};

/// Schema version embedded in GDPR data export bundles.
pub const GDPR_EXPORT_SCHEMA_VERSION: &str = "1.0";
/// Domain separator for keyed GDPR pseudonymization.
const ANON_DOMAIN: &[u8] = b"predifi:gdpr:anon:v1:";
/// Prefix for anonymized subject identifiers (`anon_` + 48 hex chars = 53 chars <= VARCHAR(56)).
pub const ANON_ID_PREFIX: &str = "anon_";

/// Errors returned by GDPR compliance operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GdprError {
    InvalidInput(String),
    Database(String),
}

impl std::fmt::Display for GdprError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "{msg}"),
            Self::Database(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for GdprError {}

impl From<sqlx::Error> for GdprError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err.to_string())
    }
}

// ── Machine-readable export structs ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedAccount {
    pub user_address: String,
    pub role: String,
    pub status: String,
    pub suspended_reason: Option<String>,
    pub suspended_at: Option<DateTime<Utc>>,
    pub suspended_until: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedEmailPrefs {
    pub email: String,
    pub email_enabled: bool,
    pub verified: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedPushSubscription {
    pub id: i64,
    pub platform: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedNotification {
    pub id: i64,
    pub notif_type: String,
    pub title: String,
    pub message: String,
    pub pool_id: Option<i64>,
    pub read: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedPrediction {
    pub id: i64,
    pub pool_id: i64,
    pub outcome: i32,
    pub amount: i64,
    pub claimed: bool,
    pub claimed_amount: i64,
    pub claimed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedReferral {
    pub id: i64,
    pub referrer: String,
    pub user_address: String,
    pub pool_id: i64,
    pub amount: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedPoolTemplate {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub description: String,
    pub token: String,
    pub active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedWaitlistEntry {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExportedAuditLog {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub details_json: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DeletionRequestRecord {
    pub id: i64,
    pub user_address: String,
    pub anonymized_id: String,
    pub status: String,
    pub reason: Option<String>,
    pub requested_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub records_deleted: i64,
    pub records_anonymized: i64,
}

/// Complete GDPR Article 20 machine-readable user data export.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserDataExport {
    pub schema_version: String,
    pub exported_at: DateTime<Utc>,
    pub subject_address: String,
    pub account: Option<ExportedAccount>,
    pub email_preferences: Option<ExportedEmailPrefs>,
    pub interests: Vec<String>,
    pub push_subscriptions: Vec<ExportedPushSubscription>,
    pub notifications: Vec<ExportedNotification>,
    pub predictions: Vec<ExportedPrediction>,
    pub referrals_sent: Vec<ExportedReferral>,
    pub referrals_received: Vec<ExportedReferral>,
    pub pool_templates: Vec<ExportedPoolTemplate>,
    pub waitlist_entry: Option<ExportedWaitlistEntry>,
    pub audit_logs: Vec<ExportedAuditLog>,
    pub deletion_requests: Vec<DeletionRequestRecord>,
}

impl UserDataExport {
    /// Serialize the export bundle into pretty-printed, machine-readable JSON.
    pub fn to_machine_readable_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}

/// Summary of historical records anonymized while preserving aggregate analytics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnonymizationSummary {
    pub anonymized_id: String,
    pub predictions_anonymized: u64,
    pub referrals_anonymized: u64,
    pub pools_anonymized: u64,
    pub stats_records_anonymized: u64,
    pub total_anonymized: u64,
}

/// Result returned by [`request_data_deletion`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeletionResult {
    pub request_id: i64,
    pub status: String,
    pub anonymized_id: String,
    pub records_deleted: u64,
    pub anonymization: AnonymizationSummary,
    pub completed_at: DateTime<Utc>,
}

// ── Self-contained SHA-256 & HMAC-SHA256 for keyed pseudonymization ──────────

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for (&k, &wi) in SHA256_K.iter().zip(w.iter()) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k)
                .wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k_block = [0u8; 64];
    if key.len() > 64 {
        let digest = sha256(key);
        k_block[..32].copy_from_slice(&digest);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for ((ip, op), &kb) in ipad.iter_mut().zip(opad.iter_mut()).zip(k_block.iter()) {
        *ip ^= kb;
        *op ^= kb;
    }

    let mut inner = Vec::with_capacity(64 + msg.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(msg);
    let inner_hash = sha256(&inner);

    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&opad);
    outer[64..].copy_from_slice(&inner_hash);
    sha256(&outer)
}

/// Derive a deterministic, one-way, keyed pseudonymous identifier for
/// `user_address` (`anon_<48-hex>`, 53 characters total, fitting `VARCHAR(56)`).
pub fn anonymize_subject_id(secret: &str, user_address: &str) -> String {
    let mut msg = Vec::with_capacity(ANON_DOMAIN.len() + user_address.len());
    msg.extend_from_slice(ANON_DOMAIN);
    msg.extend_from_slice(user_address.as_bytes());
    let mac = hmac_sha256(secret.as_bytes(), &msg);

    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(ANON_ID_PREFIX.len() + 48);
    out.push_str(ANON_ID_PREFIX);
    for &byte in &mac[..24] {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

// ── Public GDPR service functions ────────────────────────────────────────────

/// Export all personal and activity records belonging to `user_address` across
/// all platform services in a structured, machine-readable format (GDPR Art. 20).
pub async fn export_user_data(
    pool: &PgPool,
    user_address: &str,
) -> Result<UserDataExport, GdprError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(GdprError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }

    let account = sqlx::query_as::<_, ExportedAccount>(
        r#"
        SELECT
            user_address, role, status, suspended_reason, suspended_at,
            suspended_until, deleted_at, created_at, updated_at
        FROM user_accounts
        WHERE user_address = $1
        "#,
    )
    .bind(address)
    .fetch_optional(pool)
    .await?;

    let email_preferences = sqlx::query_as::<_, ExportedEmailPrefs>(
        r#"
        SELECT email, email_enabled, verified, created_at, updated_at
        FROM user_emails
        WHERE user_address = $1
        "#,
    )
    .bind(address)
    .fetch_optional(pool)
    .await?;

    let interests: Vec<String> = sqlx::query_scalar::<_, String>(
        "SELECT interest FROM user_interests WHERE user_address = $1 ORDER BY interest ASC",
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let push_subscriptions = sqlx::query_as::<_, ExportedPushSubscription>(
        r#"
        SELECT id, platform, created_at
        FROM push_subscriptions
        WHERE user_address = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let notifications = sqlx::query_as::<_, ExportedNotification>(
        r#"
        SELECT id, notif_type, title, message, pool_id, read, created_at
        FROM notifications
        WHERE user_address = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let predictions = sqlx::query_as::<_, ExportedPrediction>(
        r#"
        SELECT
            id, pool_id, outcome, amount, claimed,
            claimed_amount::BIGINT AS claimed_amount,
            claimed_at, created_at
        FROM predictions
        WHERE user_address = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let referrals_sent = sqlx::query_as::<_, ExportedReferral>(
        r#"
        SELECT id, referrer, user_address, pool_id, amount, created_at
        FROM referrals
        WHERE referrer = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let referrals_received = sqlx::query_as::<_, ExportedReferral>(
        r#"
        SELECT id, referrer, user_address, pool_id, amount, created_at
        FROM referrals
        WHERE user_address = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let pool_templates = sqlx::query_as::<_, ExportedPoolTemplate>(
        r#"
        SELECT id, name, category, description, token, active, created_at
        FROM pool_templates
        WHERE creator = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let waitlist_entry = match email_preferences.as_ref() {
        Some(prefs) => {
            sqlx::query_as::<_, ExportedWaitlistEntry>(
                "SELECT id, name, email, created_at FROM waitlist WHERE email = lower($1)",
            )
            .bind(&prefs.email)
            .fetch_optional(pool)
            .await?
        }
        None => None,
    };

    let audit_logs = sqlx::query_as::<_, ExportedAuditLog>(
        r#"
        SELECT id, actor, action, details_json, created_at
        FROM user_audit_logs
        WHERE user_address = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    let deletion_requests = sqlx::query_as::<_, DeletionRequestRecord>(
        r#"
        SELECT
            id, user_address, anonymized_id, status, reason,
            requested_at, completed_at, records_deleted, records_anonymized
        FROM gdpr_deletion_requests
        WHERE user_address = $1
        ORDER BY requested_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    Ok(UserDataExport {
        schema_version: GDPR_EXPORT_SCHEMA_VERSION.to_string(),
        exported_at: Utc::now(),
        subject_address: address.to_string(),
        account,
        email_preferences,
        interests,
        push_subscriptions,
        notifications,
        predictions,
        referrals_sent,
        referrals_received,
        pool_templates,
        waitlist_entry,
        audit_logs,
        deletion_requests,
    })
}

/// Anonymize historical records for `user_address` across predictions,
/// referrals, pools, and aggregate stat tables while preserving platform-wide
/// analytics under a keyed pseudonymous ID (`anon_<48-hex>`).
pub async fn anonymize_historical_records(
    pool: &PgPool,
    user_address: &str,
    secret: &str,
) -> Result<AnonymizationSummary, GdprError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(GdprError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }
    if secret.is_empty() {
        return Err(GdprError::InvalidInput(
            "anonymization secret must not be empty".to_string(),
        ));
    }

    let anonymized_id = anonymize_subject_id(secret, address);
    let mut tx = pool.begin().await?;
    let summary = anonymize_historical_records_in_tx(&mut tx, address, &anonymized_id).await?;
    tx.commit().await?;
    Ok(summary)
}

/// Execute a GDPR right-to-deletion request for `user_address`:
///
/// 1. Records a `gdpr_deletion_requests` audit row.
/// 2. Soft-deletes `user_accounts` (`status = 'deleted'`, `deleted_at = NOW()`).
/// 3. Cascades deletion of direct PII across `user_emails`, `waitlist`,
///    `push_subscriptions`, `user_interests`, and `notifications` (including
///    `notification_delivery_log`).
/// 4. Deactivates and pseudonymizes `pool_templates`.
/// 5. Preserves anonymized platform analytics via [`anonymize_historical_records`].
pub async fn request_data_deletion(
    pool: &PgPool,
    user_address: &str,
    secret: &str,
    reason: Option<&str>,
) -> Result<DeletionResult, GdprError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(GdprError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }
    if secret.is_empty() {
        return Err(GdprError::InvalidInput(
            "anonymization secret must not be empty".to_string(),
        ));
    }

    let clean_reason = reason.map(str::trim).filter(|s| !s.is_empty());
    let anonymized_id = anonymize_subject_id(secret, address);

    let mut tx = pool.begin().await?;

    let request_id: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO gdpr_deletion_requests (user_address, anonymized_id, status, reason)
        VALUES ($1, $2, 'processing', $3)
        RETURNING id
        "#,
    )
    .bind(address)
    .bind(&anonymized_id)
    .bind(clean_reason)
    .fetch_one(&mut *tx)
    .await?;

    // Soft-delete account entry (preserving tombstone while removing suspension PII).
    sqlx::query(
        r#"
        INSERT INTO user_accounts (user_address, role, status, deleted_at, updated_at)
        VALUES ($1, 'user', 'deleted', NOW(), NOW())
        ON CONFLICT (user_address) DO UPDATE SET
            status = 'deleted',
            suspended_reason = NULL,
            suspended_at = NULL,
            suspended_until = NULL,
            deleted_at = COALESCE(user_accounts.deleted_at, NOW()),
            updated_at = NOW()
        "#,
    )
    .bind(address)
    .execute(&mut *tx)
    .await?;

    let mut records_deleted: u64 = 0;

    // Look up registered email so we can cascade deletion into the waitlist.
    let registered_email: Option<String> =
        sqlx::query_scalar("SELECT email FROM user_emails WHERE user_address = $1")
            .bind(address)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some(ref email) = registered_email {
        let res = sqlx::query("DELETE FROM waitlist WHERE email = lower($1)")
            .bind(email)
            .execute(&mut *tx)
            .await?;
        records_deleted = records_deleted.saturating_add(res.rows_affected());
    }

    for sql in [
        "DELETE FROM user_emails WHERE user_address = $1",
        "DELETE FROM push_subscriptions WHERE user_address = $1",
        "DELETE FROM user_interests WHERE user_address = $1",
        "DELETE FROM notifications WHERE user_address = $1",
    ] {
        let res = sqlx::query(sql).bind(address).execute(&mut *tx).await?;
        records_deleted = records_deleted.saturating_add(res.rows_affected());
    }

    // Deactivate recurring templates and replace creator PII with pseudonymous ID.
    let templates_res =
        sqlx::query("UPDATE pool_templates SET active = FALSE, creator = $1 WHERE creator = $2")
            .bind(&anonymized_id)
            .bind(address)
            .execute(&mut *tx)
            .await?;

    let mut anonymization =
        anonymize_historical_records_in_tx(&mut tx, address, &anonymized_id).await?;
    anonymization.total_anonymized = anonymization
        .total_anonymized
        .saturating_add(templates_res.rows_affected());

    // Scrub raw wallet address from prior user audit logs and append completion audit entry.
    let audit_res =
        sqlx::query("UPDATE user_audit_logs SET user_address = $1 WHERE user_address = $2")
            .bind(&anonymized_id)
            .bind(address)
            .execute(&mut *tx)
            .await?;
    anonymization.total_anonymized = anonymization
        .total_anonymized
        .saturating_add(audit_res.rows_affected());

    let audit_details = json!({
        "request_id": request_id,
        "records_deleted": records_deleted,
        "records_anonymized": anonymization.total_anonymized,
    })
    .to_string();
    sqlx::query(
        r#"
        INSERT INTO user_audit_logs (user_address, actor, action, details_json)
        VALUES ($1, 'gdpr_compliance', 'gdpr_deletion_completed', $2)
        "#,
    )
    .bind(&anonymized_id)
    .bind(&audit_details)
    .execute(&mut *tx)
    .await?;

    let completed_at: DateTime<Utc> = sqlx::query_scalar(
        r#"
        UPDATE gdpr_deletion_requests
        SET status = 'completed',
            completed_at = NOW(),
            records_deleted = $2,
            records_anonymized = $3
        WHERE id = $1
        RETURNING completed_at
        "#,
    )
    .bind(request_id)
    .bind(records_deleted as i64)
    .bind(anonymization.total_anonymized as i64)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(DeletionResult {
        request_id,
        status: "completed".to_string(),
        anonymized_id,
        records_deleted,
        anonymization,
        completed_at,
    })
}

/// Fetch GDPR deletion request history for `user_address`.
pub async fn list_deletion_requests(
    pool: &PgPool,
    user_address: &str,
) -> Result<Vec<DeletionRequestRecord>, GdprError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(GdprError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }

    let rows = sqlx::query_as::<_, DeletionRequestRecord>(
        r#"
        SELECT
            id, user_address, anonymized_id, status, reason,
            requested_at, completed_at, records_deleted, records_anonymized
        FROM gdpr_deletion_requests
        WHERE user_address = $1
        ORDER BY requested_at DESC
        "#,
    )
    .bind(address)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

async fn anonymize_historical_records_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    address: &str,
    anonymized_id: &str,
) -> Result<AnonymizationSummary, sqlx::Error> {
    // Snapshot aggregate user analytics into `gdpr_anonymized_analytics` before
    // scrubbing identifiers so platform-level totals and cohort analytics stay intact.
    sqlx::query(
        r#"
        INSERT INTO gdpr_anonymized_analytics (
            anonymized_id, prediction_count, total_volume, total_winnings,
            pools_created, referrals_made, anonymized_at
        )
        VALUES (
            $1,
            COALESCE((SELECT prediction_count FROM user_stats WHERE user_address = $2), 0),
            COALESCE((SELECT total_volume::BIGINT FROM user_stats WHERE user_address = $2), 0),
            COALESCE((SELECT total_winnings::BIGINT FROM user_stats WHERE user_address = $2), 0),
            COALESCE((SELECT pools_created FROM creator_stats WHERE creator = $2), 0),
            COALESCE((SELECT COUNT(*)::BIGINT FROM referrals WHERE referrer = $2), 0),
            NOW()
        )
        ON CONFLICT (anonymized_id) DO UPDATE SET
            prediction_count = GREATEST(gdpr_anonymized_analytics.prediction_count, EXCLUDED.prediction_count),
            total_volume = GREATEST(gdpr_anonymized_analytics.total_volume, EXCLUDED.total_volume),
            total_winnings = GREATEST(gdpr_anonymized_analytics.total_winnings, EXCLUDED.total_winnings),
            pools_created = GREATEST(gdpr_anonymized_analytics.pools_created, EXCLUDED.pools_created),
            referrals_made = GREATEST(gdpr_anonymized_analytics.referrals_made, EXCLUDED.referrals_made),
            anonymized_at = NOW()
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;

    let predictions_anonymized =
        sqlx::query("UPDATE predictions SET user_address = $1 WHERE user_address = $2")
            .bind(anonymized_id)
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected();

    let ref_user = sqlx::query("UPDATE referrals SET user_address = $1 WHERE user_address = $2")
        .bind(anonymized_id)
        .bind(address)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    let ref_sender = sqlx::query("UPDATE referrals SET referrer = $1 WHERE referrer = $2")
        .bind(anonymized_id)
        .bind(address)
        .execute(&mut **tx)
        .await?
        .rows_affected();
    let referrals_anonymized = ref_user.saturating_add(ref_sender);

    let pools_anonymized = sqlx::query("UPDATE pools SET creator = $1 WHERE creator = $2")
        .bind(anonymized_id)
        .bind(address)
        .execute(&mut **tx)
        .await?
        .rows_affected();

    // Migrate primary-keyed analytics tables idempotently to `anonymized_id`.
    let mut stats_records_anonymized: u64 = 0;

    sqlx::query(
        r#"
        INSERT INTO user_stats (
            user_address, total_volume, total_winnings, prediction_count,
            active_pools, last_prediction, last_updated
        )
        SELECT
            $1, total_volume, total_winnings, prediction_count,
            active_pools, last_prediction, NOW()
        FROM user_stats
        WHERE user_address = $2
        ON CONFLICT (user_address) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM user_stats WHERE user_address = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO user_pool_stats (
            user_address, pool_id, stake_amount, outcome, prediction_count, last_updated
        )
        SELECT $1, pool_id, stake_amount, outcome, prediction_count, NOW()
        FROM user_pool_stats
        WHERE user_address = $2
        ON CONFLICT (user_address, pool_id) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM user_pool_stats WHERE user_address = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO user_outcomes (
            user_address, pool_id, outcome, stake_count, last_updated
        )
        SELECT $1, pool_id, outcome, stake_count, NOW()
        FROM user_outcomes
        WHERE user_address = $2
        ON CONFLICT (user_address, pool_id, outcome) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM user_outcomes WHERE user_address = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO creator_stats (
            creator, pools_created, pools_reward_eligible, total_volume, updated_at
        )
        SELECT $1, pools_created, pools_reward_eligible, total_volume, NOW()
        FROM creator_stats
        WHERE creator = $2
        ON CONFLICT (creator) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM creator_stats WHERE creator = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO referrer_users (referrer, user_address)
        SELECT
            CASE WHEN referrer = $2 THEN $1 ELSE referrer END,
            CASE WHEN user_address = $2 THEN $1 ELSE user_address END
        FROM referrer_users
        WHERE referrer = $2 OR user_address = $2
        ON CONFLICT DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM referrer_users WHERE referrer = $1 OR user_address = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO referrer_stats (referrer, total_volume, unique_users, last_updated)
        SELECT $1, total_volume, unique_users, NOW()
        FROM referrer_stats
        WHERE referrer = $2
        ON CONFLICT (referrer) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM referrer_stats WHERE referrer = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    sqlx::query(
        r#"
        INSERT INTO referrer_pool_stats (
            referrer, pool_id, total_earned, referral_count, last_updated
        )
        SELECT $1, pool_id, total_earned, referral_count, NOW()
        FROM referrer_pool_stats
        WHERE referrer = $2
        ON CONFLICT (referrer, pool_id) DO NOTHING
        "#,
    )
    .bind(anonymized_id)
    .bind(address)
    .execute(&mut **tx)
    .await?;
    stats_records_anonymized = stats_records_anonymized.saturating_add(
        sqlx::query("DELETE FROM referrer_pool_stats WHERE referrer = $1")
            .bind(address)
            .execute(&mut **tx)
            .await?
            .rows_affected(),
    );

    let total_anonymized = predictions_anonymized
        .saturating_add(referrals_anonymized)
        .saturating_add(pools_anonymized)
        .saturating_add(stats_records_anonymized);

    Ok(AnonymizationSummary {
        anonymized_id: anonymized_id.to_string(),
        predictions_anonymized,
        referrals_anonymized,
        pools_anonymized,
        stats_records_anonymized,
        total_anonymized,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut s = String::with_capacity(bytes.len() * 2);
        for &b in bytes {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        s
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            to_hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            to_hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_vector_1() {
        let key = [0x0bu8; 20];
        let mac = hmac_sha256(&key, b"Hi There");
        assert_eq!(
            to_hex(&mac),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn anonymize_subject_id_is_deterministic_fits_varchar_56_and_hides_pii() {
        let addr = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
        let id1 = anonymize_subject_id("test-secret-key", addr);
        let id2 = anonymize_subject_id("test-secret-key", addr);
        let id_other_secret = anonymize_subject_id("different-secret", addr);

        assert_eq!(id1, id2);
        assert_ne!(id1, id_other_secret);
        assert!(id1.starts_with(ANON_ID_PREFIX));
        assert_eq!(id1.len(), 53);
        assert!(id1.len() <= 56);
        assert!(!id1.contains(addr));
    }

    #[test]
    fn user_data_export_serializes_to_machine_readable_json() {
        let export = UserDataExport {
            schema_version: GDPR_EXPORT_SCHEMA_VERSION.to_string(),
            exported_at: Utc::now(),
            subject_address: "GALICE123".to_string(),
            account: None,
            email_preferences: None,
            interests: vec!["Crypto".to_string()],
            push_subscriptions: vec![],
            notifications: vec![],
            predictions: vec![],
            referrals_sent: vec![],
            referrals_received: vec![],
            pool_templates: vec![],
            waitlist_entry: None,
            audit_logs: vec![],
            deletion_requests: vec![],
        };

        let json_str = export
            .to_machine_readable_json()
            .expect("export must serialize to JSON");
        let parsed: serde_json::Value =
            serde_json::from_str(&json_str).expect("serialized output must be valid JSON");
        assert_eq!(parsed["schema_version"], "1.0");
        assert_eq!(parsed["subject_address"], "GALICE123");
        assert_eq!(parsed["interests"][0], "Crypto");
    }
}
