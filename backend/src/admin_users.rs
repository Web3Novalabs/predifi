//! Platform-wide admin user management: search, filtering, role assignment,
//! account suspension, and immutable activity audit logs (Issue #2318).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool};

/// Default page size for admin user search results.
pub const DEFAULT_USER_SEARCH_LIMIT: i64 = 25;
/// Maximum page size for admin user search results.
pub const MAX_USER_SEARCH_LIMIT: i64 = 100;
/// Maximum length for administrative reason strings.
pub const MAX_REASON_LEN: usize = 512;

/// Platform role assignable to a user account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Moderator,
    Operator,
    Admin,
}

impl UserRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Moderator => "moderator",
            Self::Operator => "operator",
            Self::Admin => "admin",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "user" => Some(Self::User),
            "moderator" => Some(Self::Moderator),
            "operator" => Some(Self::Operator),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
}

/// Lifecycle status of a platform user account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Active,
    Suspended,
    Deleted,
}

impl AccountStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Deleted => "deleted",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            "deleted" => Some(Self::Deleted),
            _ => None,
        }
    }
}

/// Filter and pagination parameters for [`search_users`].
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UserSearchFilter {
    /// Optional substring matched case-insensitively against wallet address or email.
    pub query: Option<String>,
    /// Optional exact role filter.
    pub role: Option<UserRole>,
    /// Optional exact status filter.
    pub status: Option<AccountStatus>,
    /// Maximum rows to return (clamped to `1..=MAX_USER_SEARCH_LIMIT`).
    pub limit: Option<i64>,
    /// Zero-based pagination offset (clamped to `>= 0`).
    pub offset: Option<i64>,
}

/// Managed user account view returned to the admin dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct ManagedUser {
    pub user_address: String,
    pub email: Option<String>,
    pub role: String,
    pub status: String,
    pub suspended_reason: Option<String>,
    pub suspended_at: Option<DateTime<Utc>>,
    pub suspended_until: Option<DateTime<Utc>>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub prediction_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Paginated response returned by [`search_users`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSearchResult {
    pub users: Vec<ManagedUser>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// Immutable audit log record for administrative account changes.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct UserAuditLog {
    pub id: i64,
    pub user_address: String,
    pub actor: String,
    pub action: String,
    pub details_json: String,
    pub created_at: DateTime<Utc>,
}

/// Validation errors returned before hitting the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdminUserError {
    InvalidInput(String),
    Database(String),
}

impl std::fmt::Display for AdminUserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "{msg}"),
            Self::Database(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for AdminUserError {}

impl From<sqlx::Error> for AdminUserError {
    fn from(err: sqlx::Error) -> Self {
        Self::Database(err.to_string())
    }
}

/// Clamp pagination parameters to safe bounds.
pub fn normalize_pagination(limit: Option<i64>, offset: Option<i64>) -> (i64, i64) {
    let clamped_limit = limit
        .unwrap_or(DEFAULT_USER_SEARCH_LIMIT)
        .clamp(1, MAX_USER_SEARCH_LIMIT);
    let clamped_offset = offset.unwrap_or(0).max(0);
    (clamped_limit, clamped_offset)
}

/// Escape SQL `LIKE`/`ILIKE` metacharacters (`\`, `%`, `_`) so user search terms
/// are treated as literal substrings.
pub fn escape_like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len() + 2);
    escaped.push('%');
    for ch in input.trim().chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    escaped.push('%');
    escaped
}

fn validate_reason(reason: &str, required: bool) -> Result<String, AdminUserError> {
    let trimmed = reason.trim();
    if required && trimmed.is_empty() {
        return Err(AdminUserError::InvalidInput(
            "reason must not be empty".to_string(),
        ));
    }
    if trimmed.len() > MAX_REASON_LEN {
        return Err(AdminUserError::InvalidInput(format!(
            "reason exceeds maximum length of {MAX_REASON_LEN} bytes"
        )));
    }
    Ok(trimmed.to_string())
}

/// Search and filter platform users across `user_accounts`, `user_emails`, and
/// `user_stats`, returning paginated user records along with the total match count.
pub async fn search_users(
    pool: &PgPool,
    filter: &UserSearchFilter,
) -> Result<UserSearchResult, AdminUserError> {
    let (limit, offset) = normalize_pagination(filter.limit, filter.offset);
    let query_pattern: Option<String> = filter
        .query
        .as_deref()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(escape_like_pattern);
    let role_filter: Option<&str> = filter.role.map(UserRole::as_str);
    let status_filter: Option<&str> = filter.status.map(AccountStatus::as_str);

    let total: (i64,) = crate::metrics::observe_db(
        "admin_search_users_count",
        sqlx::query_as::<_, (i64,)>(
            r#"
            WITH all_addresses AS (
                SELECT user_address FROM user_accounts
                UNION
                SELECT user_address FROM user_emails
                UNION
                SELECT user_address FROM user_stats
            ),
            directory AS (
                SELECT
                    a.user_address,
                    ue.email,
                    COALESCE(ua.role, 'user') AS role,
                    COALESCE(ua.status, 'active') AS status
                FROM all_addresses a
                LEFT JOIN user_accounts ua ON ua.user_address = a.user_address
                LEFT JOIN user_emails ue ON ue.user_address = a.user_address
            )
            SELECT COUNT(*)::BIGINT
            FROM directory d
            WHERE ($1::TEXT IS NULL OR d.user_address ILIKE $1 ESCAPE '\' OR COALESCE(d.email, '') ILIKE $1 ESCAPE '\')
              AND ($2::TEXT IS NULL OR d.role = $2)
              AND ($3::TEXT IS NULL OR d.status = $3)
            "#,
        )
        .bind(query_pattern.as_deref())
        .bind(role_filter)
        .bind(status_filter)
        .fetch_one(pool),
    )
    .await?;

    let users = crate::metrics::observe_db(
        "admin_search_users",
        sqlx::query_as::<_, ManagedUser>(
            r#"
            WITH all_addresses AS (
                SELECT user_address FROM user_accounts
                UNION
                SELECT user_address FROM user_emails
                UNION
                SELECT user_address FROM user_stats
            ),
            directory AS (
                SELECT
                    a.user_address,
                    ue.email,
                    COALESCE(ua.role, 'user') AS role,
                    COALESCE(ua.status, 'active') AS status,
                    ua.suspended_reason,
                    ua.suspended_at,
                    ua.suspended_until,
                    ua.deleted_at,
                    COALESCE(us.prediction_count, 0)::BIGINT AS prediction_count,
                    COALESCE(ua.created_at, ue.created_at, us.last_updated, NOW()) AS created_at,
                    COALESCE(ua.updated_at, ue.updated_at, us.last_updated, NOW()) AS updated_at
                FROM all_addresses a
                LEFT JOIN user_accounts ua ON ua.user_address = a.user_address
                LEFT JOIN user_emails ue ON ue.user_address = a.user_address
                LEFT JOIN user_stats us ON us.user_address = a.user_address
            )
            SELECT
                user_address,
                email,
                role,
                status,
                suspended_reason,
                suspended_at,
                suspended_until,
                deleted_at,
                prediction_count,
                created_at,
                updated_at
            FROM directory d
            WHERE ($1::TEXT IS NULL OR d.user_address ILIKE $1 ESCAPE '\' OR COALESCE(d.email, '') ILIKE $1 ESCAPE '\')
              AND ($2::TEXT IS NULL OR d.role = $2)
              AND ($3::TEXT IS NULL OR d.status = $3)
            ORDER BY d.updated_at DESC, d.user_address ASC
            LIMIT $4 OFFSET $5
            "#,
        )
        .bind(query_pattern.as_deref())
        .bind(role_filter)
        .bind(status_filter)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool),
    )
    .await?;

    Ok(UserSearchResult {
        users,
        total: total.0,
        limit,
        offset,
    })
}

/// Assign or update the platform role for `user_address` and append an
/// immutable entry to `user_audit_logs`.
pub async fn update_user_role(
    pool: &PgPool,
    user_address: &str,
    new_role: UserRole,
    actor: &str,
    reason: Option<&str>,
) -> Result<ManagedUser, AdminUserError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(AdminUserError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }
    let actor = actor.trim();
    if actor.is_empty() {
        return Err(AdminUserError::InvalidInput(
            "actor must not be empty".to_string(),
        ));
    }
    let clean_reason = match reason {
        Some(r) => Some(validate_reason(r, false)?),
        None => None,
    };

    let mut tx = pool.begin().await?;

    let existing: Option<(String, String)> =
        sqlx::query_as("SELECT role, status FROM user_accounts WHERE user_address = $1 FOR UPDATE")
            .bind(address)
            .fetch_optional(&mut *tx)
            .await?;

    if matches!(existing, Some((_, ref s)) if s == AccountStatus::Deleted.as_str()) {
        return Err(AdminUserError::InvalidInput(
            "cannot update role of a deleted user account".to_string(),
        ));
    }

    let previous_role = existing
        .map(|(r, _)| r)
        .unwrap_or_else(|| UserRole::User.as_str().to_string());

    sqlx::query(
        r#"
        INSERT INTO user_accounts (user_address, role, status, updated_at)
        VALUES ($1, $2, 'active', NOW())
        ON CONFLICT (user_address) DO UPDATE SET
            role = EXCLUDED.role,
            updated_at = NOW()
        "#,
    )
    .bind(address)
    .bind(new_role.as_str())
    .execute(&mut *tx)
    .await?;

    let details = json!({
        "previous_role": previous_role,
        "new_role": new_role.as_str(),
        "reason": clean_reason,
    })
    .to_string();

    sqlx::query(
        r#"
        INSERT INTO user_audit_logs (user_address, actor, action, details_json)
        VALUES ($1, $2, 'role_updated', $3)
        "#,
    )
    .bind(address)
    .bind(actor)
    .bind(&details)
    .execute(&mut *tx)
    .await?;

    let updated = fetch_managed_user_in_tx(&mut tx, address).await?;
    tx.commit().await?;
    Ok(updated)
}

/// Suspend or reinstate a user account, recording an immutable audit entry.
///
/// When `suspend` is `true`, `reason` must be non-empty and the account status
/// transitions to `suspended` (with optional expiry `suspended_until`). When
/// `suspend` is `false`, the account is reinstated to `active`.
pub async fn suspend_user_account(
    pool: &PgPool,
    user_address: &str,
    suspend: bool,
    reason: &str,
    suspended_until: Option<DateTime<Utc>>,
    actor: &str,
) -> Result<ManagedUser, AdminUserError> {
    let address = user_address.trim();
    if address.is_empty() {
        return Err(AdminUserError::InvalidInput(
            "user_address must not be empty".to_string(),
        ));
    }
    let actor = actor.trim();
    if actor.is_empty() {
        return Err(AdminUserError::InvalidInput(
            "actor must not be empty".to_string(),
        ));
    }
    let clean_reason = validate_reason(reason, suspend)?;

    let mut tx = pool.begin().await?;

    let existing_status: Option<(String,)> =
        sqlx::query_as("SELECT status FROM user_accounts WHERE user_address = $1 FOR UPDATE")
            .bind(address)
            .fetch_optional(&mut *tx)
            .await?;

    if matches!(existing_status, Some((ref s,)) if s == AccountStatus::Deleted.as_str()) {
        return Err(AdminUserError::InvalidInput(
            "cannot modify suspension state of a deleted user account".to_string(),
        ));
    }

    if suspend {
        sqlx::query(
            r#"
            INSERT INTO user_accounts (
                user_address, role, status, suspended_reason, suspended_at, suspended_until, updated_at
            )
            VALUES ($1, 'user', 'suspended', $2, NOW(), $3, NOW())
            ON CONFLICT (user_address) DO UPDATE SET
                status = 'suspended',
                suspended_reason = EXCLUDED.suspended_reason,
                suspended_at = NOW(),
                suspended_until = EXCLUDED.suspended_until,
                updated_at = NOW()
            "#,
        )
        .bind(address)
        .bind(&clean_reason)
        .bind(suspended_until)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            r#"
            INSERT INTO user_accounts (user_address, role, status, updated_at)
            VALUES ($1, 'user', 'active', NOW())
            ON CONFLICT (user_address) DO UPDATE SET
                status = 'active',
                suspended_reason = NULL,
                suspended_at = NULL,
                suspended_until = NULL,
                updated_at = NOW()
            "#,
        )
        .bind(address)
        .execute(&mut *tx)
        .await?;
    }

    let action = if suspend {
        "account_suspended"
    } else {
        "account_reinstated"
    };
    let details = json!({
        "suspended": suspend,
        "reason": clean_reason,
        "suspended_until": suspended_until,
    })
    .to_string();

    sqlx::query(
        r#"
        INSERT INTO user_audit_logs (user_address, actor, action, details_json)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(address)
    .bind(actor)
    .bind(action)
    .bind(&details)
    .execute(&mut *tx)
    .await?;

    let updated = fetch_managed_user_in_tx(&mut tx, address).await?;
    tx.commit().await?;
    Ok(updated)
}

/// List recent activity audit logs, optionally scoped to a single `user_address`.
pub async fn list_user_audit_logs(
    pool: &PgPool,
    user_address: Option<&str>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<UserAuditLog>, AdminUserError> {
    let (limit, offset) = normalize_pagination(limit, offset);
    let address = user_address.map(str::trim).filter(|s| !s.is_empty());

    let logs = crate::metrics::observe_db(
        "admin_list_user_audit_logs",
        sqlx::query_as::<_, UserAuditLog>(
            r#"
            SELECT id, user_address, actor, action, details_json, created_at
            FROM user_audit_logs
            WHERE ($1::TEXT IS NULL OR user_address = $1)
            ORDER BY created_at DESC, id DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(address)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool),
    )
    .await?;

    Ok(logs)
}

async fn fetch_managed_user_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    address: &str,
) -> Result<ManagedUser, sqlx::Error> {
    sqlx::query_as::<_, ManagedUser>(
        r#"
        SELECT
            ua.user_address,
            ue.email,
            ua.role,
            ua.status,
            ua.suspended_reason,
            ua.suspended_at,
            ua.suspended_until,
            ua.deleted_at,
            COALESCE(us.prediction_count, 0)::BIGINT AS prediction_count,
            ua.created_at,
            ua.updated_at
        FROM user_accounts ua
        LEFT JOIN user_emails ue ON ue.user_address = ua.user_address
        LEFT JOIN user_stats us ON us.user_address = ua.user_address
        WHERE ua.user_address = $1
        "#,
    )
    .bind(address)
    .fetch_one(&mut **tx)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_role_roundtrip_parsing() {
        for (raw, expected) in [
            ("user", UserRole::User),
            ("MODERATOR", UserRole::Moderator),
            (" Operator ", UserRole::Operator),
            ("admin", UserRole::Admin),
        ] {
            let parsed = UserRole::parse(raw).expect("valid role");
            assert_eq!(parsed, expected);
            assert_eq!(UserRole::parse(parsed.as_str()), Some(expected));
        }
        assert_eq!(UserRole::parse("superadmin"), None);
    }

    #[test]
    fn account_status_roundtrip_parsing() {
        assert_eq!(AccountStatus::parse("active"), Some(AccountStatus::Active));
        assert_eq!(
            AccountStatus::parse("SUSPENDED"),
            Some(AccountStatus::Suspended)
        );
        assert_eq!(
            AccountStatus::parse("deleted"),
            Some(AccountStatus::Deleted)
        );
        assert_eq!(AccountStatus::parse("banned"), None);
    }

    #[test]
    fn pagination_clamps_out_of_bounds_values() {
        assert_eq!(
            normalize_pagination(None, None),
            (DEFAULT_USER_SEARCH_LIMIT, 0)
        );
        assert_eq!(normalize_pagination(Some(0), Some(-5)), (1, 0));
        assert_eq!(
            normalize_pagination(Some(500), Some(20)),
            (MAX_USER_SEARCH_LIMIT, 20)
        );
    }

    #[test]
    fn escape_like_pattern_neutralizes_wildcards() {
        assert_eq!(escape_like_pattern("alice"), "%alice%");
        assert_eq!(escape_like_pattern("100%_a\\b"), "%100\\%\\_a\\\\b%");
    }

    #[test]
    fn validate_reason_enforces_required_and_length() {
        assert!(validate_reason("   ", true).is_err());
        assert_eq!(validate_reason("   ", false).unwrap(), "");
        assert_eq!(validate_reason("  abuse  ", true).unwrap(), "abuse");
        let oversized = "x".repeat(MAX_REASON_LEN + 1);
        assert!(validate_reason(&oversized, true).is_err());
    }
}
