use std::{collections::HashMap, env, fmt, num::ParseIntError};

const DEFAULT_HOST: &str = "0.0.0.0";
const PRODUCTION_ENV_VALUE: &str = "production";
const DEFAULT_PORT: u16 = 3000;
const DEFAULT_DATABASE_URL: &str = "postgres://postgres:postgres@localhost:5432/predifi";
const DEFAULT_DB_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_DB_MIN_CONNECTIONS: u32 = 1;
const DEFAULT_DB_ACQUIRE_TIMEOUT_SECS: u64 = 30;
const DEFAULT_DB_STATEMENT_TIMEOUT_SECS: u64 = 30;
const DEFAULT_DB_IDLE_TIMEOUT_SECS: u64 = 600;
const DEFAULT_DB_CONNECT_MAX_ATTEMPTS: u32 = 5;
const DEFAULT_DB_CONNECT_BASE_DELAY_MS: u64 = 200;
const DEFAULT_DB_CONNECT_MAX_DELAY_MS: u64 = 5_000;
const DEFAULT_DB_CONNECT_TIMEOUT_SECS: u64 = 10;
const DEFAULT_RPC_HEALTH_TIMEOUT_SECS: u64 = 2;
const DEFAULT_RPC_HEALTH_RETRY_COUNT: u8 = 3;
const DEFAULT_RPC_TIMEOUT_SECS: u64 = 30;
const DEFAULT_SHUTDOWN_TIMEOUT_SECS: u64 = crate::constants::DEFAULT_SHUTDOWN_TIMEOUT_SECS;
const DEFAULT_LOG_LEVEL: &str = "info";
const DEFAULT_STELLAR_RPC_URL: &str = "https://soroban-testnet.stellar.org";
const DEFAULT_TREASURY_FEE_BPS: u32 = 300;
const DEFAULT_REFERRAL_FEE_BPS: u32 = 5000;
const DEFAULT_REDIS_URL: &str = "redis://localhost:6379";
const DEFAULT_REDIS_REQUIRED: bool = false;
/// Default TTL, in seconds, for negative (pool-not-found) entries in the
/// in-memory pool cache. Deliberately lower than the pool cache's positive
/// TTL (10s, see `crate::pool_cache::POOL_CACHE_TTL`) per
/// `PoolCache::with_negative_ttl`'s contract.
const DEFAULT_POOL_NEGATIVE_CACHE_TTL_SECS: u64 = 5;
/// Positive-entry TTL of the pool cache (`crate::pool_cache::POOL_CACHE_TTL`);
/// the negative TTL must stay strictly below it.
const POOL_CACHE_POSITIVE_TTL_SECS: u64 = 10;
const DEFAULT_SECRET_KEY: &str = "predifi-dev-secret-do-not-use-in-production-32";
const DEFAULT_APP_ENV: &str = "development";
const DEFAULT_INDEXER_MAX_BATCH_SIZE: usize = crate::constants::DEFAULT_INDEXER_MAX_BATCH_SIZE;
const DEFAULT_WS_PING_INTERVAL_SECS: u64 = 30;
const DEFAULT_WS_MAX_MISSED_PONGS: u32 = 3;
const DEFAULT_WS_MAX_SUBSCRIBER_LAG: u64 = 100;

/// Origins allowed by default when `CORS_ALLOWED_ORIGINS` is not set.
pub const DEFAULT_CORS_ORIGINS: &[&str] = &[
    "http://localhost:3000",
    "http://localhost:5173",
    "https://predifi.app",
];

/// Runtime configuration loaded from environment variables.
///
/// All fields have compiled-in defaults so the server can start without any
/// environment variables set (useful for local development and unit tests).
/// Call [`Config::from_env`] at startup to populate the struct from the
/// process environment, or [`Config::from_map`] in tests to supply values
/// directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// IP address the HTTP server binds to (default `0.0.0.0`).
    pub host: String,
    /// TCP port the HTTP server listens on (default `3000`).
    pub port: u16,
    /// PostgreSQL connection string (default points to a local `predifi` DB).
    pub database_url: String,
    /// Maximum number of connections in the SQLx pool (default `10`).
    pub db_max_connections: u32,
    /// Minimum number of idle connections kept alive in the pool (default `1`).
    pub db_min_connections: u32,
    /// Seconds to wait when acquiring a connection from the pool (default `30`).
    ///
    /// Read from `PREDIFI_DB_ACQUIRE_TIMEOUT_SECS`. Bounds how long a caller
    /// waits for a free slot in an already-open pool before failing, so a
    /// saturated pool surfaces as a fast error rather than a hung request.
    pub db_acquire_timeout_secs: u64,
    /// Per-statement timeout in seconds applied to every query issued through
    /// the pool (default `30`).
    ///
    /// Read from `PREDIFI_DB_STATEMENT_TIMEOUT_SECS`. Without an explicit
    /// statement timeout a single slow query can hold a pooled connection
    /// indefinitely and exhaust the pool under load.
    pub db_statement_timeout_secs: u64,
    /// Seconds an idle pooled connection may remain open before it is closed
    /// and replaced (default `600`).
    ///
    /// Read from `PREDIFI_DB_IDLE_TIMEOUT_SECS`. Keeps stale connections from
    /// accumulating behind load balancers or firewalls that silently drop
    /// idle TCP sessions.
    pub db_idle_timeout_secs: u64,
    /// Max startup attempts when connecting to Postgres (default `5`).
    pub db_connect_max_attempts: u32,
    /// Initial backoff delay in ms between startup connection attempts (default `200`).
    pub db_connect_base_delay_ms: u64,
    /// Maximum backoff delay in ms between startup connection attempts (default `5000`).
    pub db_connect_max_delay_ms: u64,
    /// Per-connection TCP/TLS handshake timeout in seconds for each individual
    /// connection the pool creates (default `10`).  This is distinct from
    /// `db_acquire_timeout_secs`, which governs how long a caller waits for a
    /// slot in an already-open pool; this field controls how long sqlx waits
    /// for the underlying TCP connect + TLS handshake to complete when
    /// establishing a brand-new connection.
    pub db_connect_timeout_secs: u64,
    /// Per-attempt timeout in seconds for the Stellar RPC health check (default `2`).
    pub rpc_health_timeout_secs: u64,
    /// Number of times to retry the Stellar RPC health check before reporting failure (default `3`).
    pub rpc_health_retry_count: u8,
    /// Per-attempt timeout in seconds for general Stellar RPC calls (default `30`).
    pub rpc_timeout_secs: u64,
    /// Maximum number of seconds the HTTP server is allowed to spend
    /// draining in-flight requests after a termination signal is received.
    ///
    /// Once this window closes, any handlers that are still running are
    /// dropped, the database pool is asked to close, and the process exits.
    /// Default [`DEFAULT_SHUTDOWN_TIMEOUT_SECS`] (30 s).
    pub shutdown_timeout_secs: u64,
    /// Tracing log level passed to `RUST_LOG` / `EnvFilter` (default `"info"`).
    pub log_level: String,
    /// Protocol treasury fee in basis points (default `300` = 3 %).
    pub treasury_fee_bps: u32,
    /// Referral share of the protocol fee in basis points (default `5000` = 50 % of the fee).
    pub referral_fee_bps: u32,
    /// Stellar Soroban RPC endpoint URL (default: testnet).
    pub stellar_rpc_url: String,
    /// Stellar contract whose events are accepted by the listener.
    ///
    /// Read from `PREDIFI_CONTRACT_ID`. The listener is disabled when it is
    /// absent outside production.
    pub predifi_contract_id: Option<String>,
    /// Optional Sentry DSN for error reporting. `None` disables Sentry.
    pub sentry_dsn: Option<String>,
    /// Redis connection URL (default `redis://localhost:6379`).
    pub redis_url: String,
    /// Whether Redis is required for the service to be considered healthy
    /// (default `false`).
    ///
    /// Read from `PREDIFI_REDIS_REQUIRED` (`"true"`/`"false"`, case-insensitive).
    /// Controls startup behaviour when Redis is unreachable:
    /// - `true`: startup fails fast with a clear error and the process exits.
    /// - `false`: startup logs a single explicit warning and continues in a
    ///   degraded state, which is reflected by the `/ready` endpoint.
    pub redis_required: bool,
    /// TTL in seconds for negative (pool-not-found) entries in the in-memory
    /// pool cache (default `5`). Read from
    /// `PREDIFI_POOL_NEGATIVE_CACHE_TTL_SECS`. Kept separate from — and
    /// intended to be lower than — the pool cache's positive TTL, so a pool
    /// ID that turns out not to exist is reflected as a fast cached 404
    /// without hammering Postgres, while a pool created shortly after a
    /// negative lookup becomes visible again quickly.
    pub pool_negative_cache_ttl_secs: u64,
    /// Validated list of origins permitted by the CORS policy.
    ///
    /// Loaded from the `PREDIFI_CORS_ALLOWED_ORIGINS` environment variable as a
    /// comma-separated list of origins (e.g. `https://app.example.com,https://admin.example.com`).
    /// Each entry must be a valid `http://` or `https://` origin — scheme + host (+ optional port)
    /// with no path, query string, or fragment.  Invalid entries are rejected at startup.
    ///
    /// Falls back to [`DEFAULT_CORS_ORIGINS`] when the variable is absent.
    pub cors_allowed_origins: Vec<String>,
    /// HMAC secret used to verify JWT bearer tokens (default: dev-only placeholder).
    pub secret_key: String,
    /// Signing-key version embedded in issued JWTs. Bump to invalidate all
    /// outstanding tokens after a secret rotation.
    pub jwt_key_version: u64,
    /// Maximum number of Stellar events processed per indexer batch (default `500`).
    pub indexer_max_batch_size: usize,
    /// Shared secret required by the `x-indexer-key` header on indexer ingest routes.
    ///
    /// Read from `PREDIFI_INDEXER_API_KEY`; required when `PREDIFI_APP_ENV=production`.
    pub indexer_api_key: Option<String>,
    /// Deployment environment name (e.g. `"production"`, `"staging"`, `"development"`).
    ///
    /// Read from `PREDIFI_APP_ENV`. When set to `"production"`, additional
    /// hardening checks are applied at startup (e.g. the default dev secret key
    /// is rejected).  Defaults to `"development"` when the variable is absent.
    pub app_env: String,
    /// Validated list of origins permitted for WebSocket connections.
    ///
    /// Loaded from the `PREDIFI_WS_ALLOWED_ORIGINS` environment variable as a
    /// comma-separated list of origins. If empty, all origins are allowed (permissive mode).
    /// In production, this should be configured to restrict WebSocket connections to trusted domains.
    /// Uses the same validation logic as CORS origins.
    pub allowed_ws_origins: Vec<String>,
    /// Interval in seconds between WebSocket ping keepalive frames (default `30`).
    /// Read from `PREDIFI_WS_PING_INTERVAL_SECS`.
    pub ws_ping_interval_secs: u64,
    /// Maximum number of consecutive unacknowledged pings before disconnecting a WebSocket client (default `3`).
    /// Read from `PREDIFI_WS_MAX_MISSED_PONGS`.
    pub ws_max_missed_pongs: u32,
    /// Maximum number of missed broadcast messages allowed before disconnecting a slow subscriber (default `100`).
    /// Read from `PREDIFI_WS_MAX_SUBSCRIBER_LAG`.
    pub ws_max_subscriber_lag: u64,

    // ── Email delivery (#1929) ────────────────────────────────────────────
    /// Bearer token required to access `GET /metrics`.
    ///
    /// Read from `PREDIFI_METRICS_TOKEN`.  When `None` (the variable is unset
    /// or empty), the endpoint is open — safe for local development where
    /// Grafana/Prometheus scrape without credentials.  In production, set this
    /// to a long random string and pass it in the Prometheus `bearer_token`
    /// scrape config.  Comparison is constant-time to prevent timing attacks.
    pub metrics_token: Option<String>,

    /// Shared secret accepted by `PATCH /api/v1/admin/log-level` in the
    /// `x-admin-api-key` header. Loaded once from `PREDIFI_ADMIN_API_KEY`.
    pub admin_api_key: Option<String>,

    /// Whether forwarded client-IP headers (`X-Forwarded-For`, `X-Real-IP`,
    /// `Forwarded`) may be trusted for rate limiting (default `false`).
    pub trust_proxy_headers: bool,

    /// SMTP server hostname for outbound email delivery.  `None` disables
    /// email notifications.  Read from `PREDIFI_SMTP_HOST`.
    pub smtp_host: Option<String>,
    /// SMTP server port (default `587` for STARTTLS).
    pub smtp_port: u16,
    /// SMTP username.  Read from `PREDIFI_SMTP_USERNAME`.
    pub smtp_username: Option<String>,
    /// SMTP password.  Read from `PREDIFI_SMTP_PASSWORD`.
    pub smtp_password: Option<String>,
    /// "From" address used in outbound notification emails.
    /// Read from `PREDIFI_SMTP_FROM`, defaults to `"noreply@predifi.app"`.
    pub smtp_from: String,

    /// Push gateway endpoint for push notification delivery. `None` disables
    /// push. Read from `PREDIFI_PUSH_GATEWAY_URL`.
    pub push_gateway_url: Option<String>,
    /// Optional bearer token sent to the push gateway.
    /// Read from `PREDIFI_PUSH_GATEWAY_TOKEN`.
    pub push_gateway_token: Option<String>,
}

impl Config {
    /// Load all runtime settings from environment variables, with defaults.
    pub fn from_env() -> Result<Self, ConfigError> {
        let vars: HashMap<String, String> = env::vars().collect();
        Self::from_map(&vars)
    }

    pub(crate) fn from_map(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let host = get_string(vars, "PREDIFI_APP_HOST", DEFAULT_HOST);
        let port = get_u16(vars, "PREDIFI_APP_PORT", DEFAULT_PORT)?;
        let database_url = get_string(vars, "PREDIFI_DATABASE_URL", DEFAULT_DATABASE_URL);
        let db_max_connections = get_u32(
            vars,
            "PREDIFI_DB_MAX_CONNECTIONS",
            DEFAULT_DB_MAX_CONNECTIONS,
        )?;
        let db_min_connections = get_u32(
            vars,
            "PREDIFI_DB_MIN_CONNECTIONS",
            DEFAULT_DB_MIN_CONNECTIONS,
        )?;
        let db_acquire_timeout_secs = get_u64(
            vars,
            "PREDIFI_DB_ACQUIRE_TIMEOUT_SECS",
            DEFAULT_DB_ACQUIRE_TIMEOUT_SECS,
        )?;
        let db_statement_timeout_secs = get_u64(
            vars,
            "PREDIFI_DB_STATEMENT_TIMEOUT_SECS",
            DEFAULT_DB_STATEMENT_TIMEOUT_SECS,
        )?;
        let db_idle_timeout_secs = get_u64(
            vars,
            "PREDIFI_DB_IDLE_TIMEOUT_SECS",
            DEFAULT_DB_IDLE_TIMEOUT_SECS,
        )?;
        let db_connect_max_attempts = get_u32(
            vars,
            "PREDIFI_DB_CONNECT_MAX_ATTEMPTS",
            DEFAULT_DB_CONNECT_MAX_ATTEMPTS,
        )?;
        let db_connect_base_delay_ms = get_u64(
            vars,
            "PREDIFI_DB_CONNECT_BASE_DELAY_MS",
            DEFAULT_DB_CONNECT_BASE_DELAY_MS,
        )?;
        let db_connect_max_delay_ms = get_u64(
            vars,
            "PREDIFI_DB_CONNECT_MAX_DELAY_MS",
            DEFAULT_DB_CONNECT_MAX_DELAY_MS,
        )?;
        let db_connect_timeout_secs = get_u64(
            vars,
            "PREDIFI_DB_CONNECT_TIMEOUT_SECS",
            DEFAULT_DB_CONNECT_TIMEOUT_SECS,
        )?;
        let rpc_health_timeout_secs = get_u64(
            vars,
            "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
            DEFAULT_RPC_HEALTH_TIMEOUT_SECS,
        )?;
        let rpc_health_retry_count = get_u8(
            vars,
            "PREDIFI_RPC_HEALTH_RETRY_COUNT",
            DEFAULT_RPC_HEALTH_RETRY_COUNT,
        )?;
        let rpc_timeout_secs = get_u64(vars, "RPC_TIMEOUT_SECS", DEFAULT_RPC_TIMEOUT_SECS)?;
        let shutdown_timeout_secs = get_u64(
            vars,
            "PREDIFI_SHUTDOWN_TIMEOUT_SECS",
            DEFAULT_SHUTDOWN_TIMEOUT_SECS,
        )?;
        if shutdown_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SHUTDOWN_TIMEOUT_SECS",
                reason: String::from("must be greater than zero so in-flight requests can drain"),
            });
        }
        let log_level = get_string(vars, "RUST_LOG", DEFAULT_LOG_LEVEL);
        let treasury_fee_bps = get_u32(vars, "PREDIFI_TREASURY_FEE_BPS", DEFAULT_TREASURY_FEE_BPS)?;
        let referral_fee_bps = get_u32(vars, "PREDIFI_REFERRAL_FEE_BPS", DEFAULT_REFERRAL_FEE_BPS)?;
        let stellar_rpc_url = get_string(vars, "PREDIFI_STELLAR_RPC_URL", DEFAULT_STELLAR_RPC_URL);
        let predifi_contract_id = vars
            .get("PREDIFI_CONTRACT_ID")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        let sentry_dsn = vars.get("PREDIFI_SENTRY_DSN").cloned();
        let redis_url = get_string(vars, "PREDIFI_REDIS_URL", DEFAULT_REDIS_URL);
        let redis_required = get_bool(vars, "PREDIFI_REDIS_REQUIRED", DEFAULT_REDIS_REQUIRED)?;
        let pool_negative_cache_ttl_secs = get_u64(
            vars,
            "PREDIFI_POOL_NEGATIVE_CACHE_TTL_SECS",
            DEFAULT_POOL_NEGATIVE_CACHE_TTL_SECS,
        )?;

        // Parse and strictly validate CORS origins.
        let cors_allowed_origins = parse_cors_origins(vars)?;
        let secret_key = get_string(vars, "PREDIFI_SECRET_KEY", DEFAULT_SECRET_KEY);
        let jwt_key_version = get_u64(vars, "PREDIFI_JWT_KEY_VERSION", 0)?;
        let indexer_max_batch_size = get_usize(
            vars,
            "PREDIFI_INDEXER_MAX_BATCH_SIZE",
            DEFAULT_INDEXER_MAX_BATCH_SIZE,
        )?;
        let indexer_api_key = vars
            .get("PREDIFI_INDEXER_API_KEY")
            .cloned()
            .filter(|s| !s.is_empty());

        // Parse WebSocket allowed origins (optional, defaults to empty for permissive mode)
        let allowed_ws_origins = parse_ws_origins(vars)?;
        let ws_ping_interval_secs = get_u64(
            vars,
            "PREDIFI_WS_PING_INTERVAL_SECS",
            DEFAULT_WS_PING_INTERVAL_SECS,
        )?;
        let ws_max_missed_pongs = get_u32(
            vars,
            "PREDIFI_WS_MAX_MISSED_PONGS",
            DEFAULT_WS_MAX_MISSED_PONGS,
        )?;
        let ws_max_subscriber_lag = get_u64(
            vars,
            "PREDIFI_WS_MAX_SUBSCRIBER_LAG",
            DEFAULT_WS_MAX_SUBSCRIBER_LAG,
        )?;

        let app_env = get_string(vars, "PREDIFI_APP_ENV", DEFAULT_APP_ENV);

        // ── Metrics token (#2086) ─────────────────────────────────────────────
        let metrics_token = vars.get("PREDIFI_METRICS_TOKEN").cloned().filter(|s| !s.is_empty());
        let admin_api_key = vars
            .get("PREDIFI_ADMIN_API_KEY")
            .cloned()
            .filter(|s| !s.is_empty());
        let trust_proxy_headers = get_bool(vars, "PREDIFI_TRUST_PROXY_HEADERS", false)?;

        // ── Email (#1929) ─────────────────────────────────────────────────────
        let smtp_host = vars.get("PREDIFI_SMTP_HOST").cloned().filter(|s| !s.is_empty());
        let smtp_port = get_u16(vars, "PREDIFI_SMTP_PORT", 587)?;
        let smtp_username = vars.get("PREDIFI_SMTP_USERNAME").cloned().filter(|s| !s.is_empty());
        let smtp_password = vars.get("PREDIFI_SMTP_PASSWORD").cloned().filter(|s| !s.is_empty());
        let smtp_from = get_string(vars, "PREDIFI_SMTP_FROM", "noreply@predifi.app");

        // ── Push notifications ────────────────────────────────────────────────
        let push_gateway_url = vars
            .get("PREDIFI_PUSH_GATEWAY_URL")
            .cloned()
            .filter(|s| !s.trim().is_empty());
        let push_gateway_token = vars
            .get("PREDIFI_PUSH_GATEWAY_TOKEN")
            .cloned()
            .filter(|s| !s.is_empty());

        if db_min_connections > db_max_connections {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_MIN_CONNECTIONS",
                reason: format!(
                    "must be <= PREDIFI_DB_MAX_CONNECTIONS ({}), got {}",
                    db_max_connections, db_min_connections
                ),
            });
        }

        let config = Self {
            host,
            port,
            database_url,
            db_max_connections,
            db_min_connections,
            db_acquire_timeout_secs,
            db_statement_timeout_secs,
            db_idle_timeout_secs,
            db_connect_max_attempts,
            db_connect_base_delay_ms,
            db_connect_max_delay_ms,
            db_connect_timeout_secs,
            rpc_health_timeout_secs,
            rpc_health_retry_count,
            rpc_timeout_secs,
            shutdown_timeout_secs,
            log_level,
            treasury_fee_bps,
            referral_fee_bps,
            stellar_rpc_url,
            predifi_contract_id,
            sentry_dsn,
            redis_url,
            redis_required,
            pool_negative_cache_ttl_secs,
            cors_allowed_origins,
            secret_key,
            jwt_key_version,
            indexer_max_batch_size,
            indexer_api_key,
            app_env,
            allowed_ws_origins,
            ws_ping_interval_secs,
            ws_max_missed_pongs,
            ws_max_subscriber_lag,
            smtp_host,
            smtp_port,
            smtp_username,
            smtp_password,
            smtp_from,
            push_gateway_url,
            push_gateway_token,
            metrics_token,
            admin_api_key,
            trust_proxy_headers,
        };

        config.validate()?;
        // Fail fast on required variables that have no safe compiled-in
        // fallback: production must be handed an explicit database DSN.
        if config.is_production() && !vars.contains_key("PREDIFI_DATABASE_URL") {
            return Err(ConfigError::MissingRequired {
                key: "PREDIFI_DATABASE_URL",
                description: "PostgreSQL connection string used by the backend",
            });
        }
        if config.is_production() && config.predifi_contract_id.is_none() {
            return Err(ConfigError::MissingRequired {
                key: "PREDIFI_CONTRACT_ID",
                description: "Stellar contract ID whose events the listener processes",
            });
        }
        Ok(config)
    }

    /// Validate semantic constraints on a fully-built configuration.
    ///
    /// Called automatically by [`Self::from_map`] and again at application
    /// startup via [`crate::run_server`] so misconfiguration fails fast before
    /// any network listeners or background workers are started.
    pub fn validate(&self) -> Result<(), ConfigError> {
        // ── Host ─────────────────────────────────────────────────────────────
        if self.host.is_empty() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_APP_HOST",
                reason: String::from("must not be empty"),
            });
        }
        // #2241: port 0 would bind an OS-chosen ephemeral port, which no
        // client or load balancer can be pointed at.
        if self.port == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_APP_PORT",
                reason: String::from("must be a non-zero TCP port (1-65535)"),
            });
        }

        // ── Database URL ─────────────────────────────────────────────────────
        validate_url_scheme(
            &self.database_url,
            "PREDIFI_DATABASE_URL",
            &["postgres://", "postgresql://"],
        )?;
        validate_url_has_host(&self.database_url, "PREDIFI_DATABASE_URL")?;

        // ── Redis URL ────────────────────────────────────────────────────────
        validate_url_scheme(
            &self.redis_url,
            "PREDIFI_REDIS_URL",
            &["redis://", "rediss://"],
        )?;
        validate_url_has_host(&self.redis_url, "PREDIFI_REDIS_URL")?;

        // ── Stellar RPC URL ──────────────────────────────────────────────────
        validate_url_scheme(
            &self.stellar_rpc_url,
            "PREDIFI_STELLAR_RPC_URL",
            &["http://", "https://"],
        )?;
        validate_url_has_host(&self.stellar_rpc_url, "PREDIFI_STELLAR_RPC_URL")?;

        if self.listener_start_ledger == Some(0) {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_LISTENER_START_LEDGER",
                reason: String::from("must be greater than zero"),
            });
        }

        // ── Database pool ────────────────────────────────────────────────────
        if self.db_max_connections == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_MAX_CONNECTIONS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.db_min_connections == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_MIN_CONNECTIONS",
                reason: String::from("must be greater than zero"),
            });
        }
        // #2241: also enforced here (not only in `from_map`) so configs built
        // directly and re-validated in `run_server` fail fast too.
        if self.db_min_connections > self.db_max_connections {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_MIN_CONNECTIONS",
                reason: format!(
                    "must be <= PREDIFI_DB_MAX_CONNECTIONS ({}), got {}",
                    self.db_max_connections, self.db_min_connections
                ),
            });
        }
        if self.db_acquire_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_ACQUIRE_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.db_statement_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_STATEMENT_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.db_idle_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_IDLE_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }

        // ── Connection retry settings ────────────────────────────────────────
        if self.db_connect_max_attempts == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_MAX_ATTEMPTS",
                reason: String::from("must be at least one"),
            });
        }
        if self.db_connect_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        // base delay must not exceed max delay (when max_attempts > 1 the
        // first retry fires after base_delay; if base > max the cap would
        // never apply, which is a misconfiguration).
        if self.db_connect_max_attempts > 1
            && self.db_connect_base_delay_ms > self.db_connect_max_delay_ms
        {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_BASE_DELAY_MS",
                reason: format!(
                    "must be <= PREDIFI_DB_CONNECT_MAX_DELAY_MS ({}), got {}",
                    self.db_connect_max_delay_ms, self.db_connect_base_delay_ms
                ),
            });
        }

        // ── RPC timeouts ─────────────────────────────────────────────────────
        if self.rpc_health_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.rpc_health_retry_count == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_RPC_HEALTH_RETRY_COUNT",
                reason: String::from("must be at least one"),
            });
        }
        if self.rpc_timeout_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "RPC_TIMEOUT_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        // The health-check per-attempt timeout must be within the general RPC
        // budget; otherwise the health check would never complete before the
        // outer timeout fires.
        if self.rpc_health_timeout_secs > self.rpc_timeout_secs {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
                reason: format!(
                    "must be <= RPC_TIMEOUT_SECS ({}), got {}",
                    self.rpc_timeout_secs, self.rpc_health_timeout_secs
                ),
            });
        }

        // ── Fee basis points ─────────────────────────────────────────────────
        if self.treasury_fee_bps > 10_000 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_TREASURY_FEE_BPS",
                reason: String::from("must be <= 10000 (100%)"),
            });
        }
        if self.referral_fee_bps > 10_000 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_REFERRAL_FEE_BPS",
                reason: String::from("must be <= 10000 (100%)"),
            });
        }

        // ── CORS ─────────────────────────────────────────────────────────────
        if self.cors_allowed_origins.is_empty() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                reason: String::from("must contain at least one origin"),
            });
        }

        // ── JWT secret ───────────────────────────────────────────────────────
        if let Err(reason) = crate::jwt::verify_jwt_secret(&self.secret_key) {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SECRET_KEY",
                reason: reason.to_string(),
            });
        }
        // Reject the compiled-in dev placeholder in production.
        if self.is_production() && self.secret_key == DEFAULT_SECRET_KEY {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SECRET_KEY",
                reason: String::from(
                    "the default development secret must not be used in production; \
                     set PREDIFI_SECRET_KEY to a strong, randomly generated value",
                ),
            });
        }

        // ── WebSocket origins ────────────────────────────────────────────────
        // Fail closed in production: an empty allow-list would accept any Origin
        // and enable CSRF-style WebSocket hijacking.
        if self.is_production() && self.allowed_ws_origins.is_empty() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_WS_ALLOWED_ORIGINS",
                reason: String::from(
                    "must contain at least one origin in production to prevent WebSocket hijacking",
                ),
            });
        }

        // ── WebSocket keepalive and subscriber lag ───────────────────────────
        if self.ws_ping_interval_secs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_WS_PING_INTERVAL_SECS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.ws_max_missed_pongs == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_WS_MAX_MISSED_PONGS",
                reason: String::from("must be greater than zero"),
            });
        }
        if self.ws_max_subscriber_lag == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_WS_MAX_SUBSCRIBER_LAG",
                reason: String::from("must be greater than zero"),
            });
        }

        // ── Pool negative cache (#2241) ──────────────────────────────────────
        // Negative entries must expire before positive ones (10s), otherwise a
        // newly created pool stays "not found" longer than a stale hit lives.
        if self.pool_negative_cache_ttl_secs >= POOL_CACHE_POSITIVE_TTL_SECS {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_POOL_NEGATIVE_CACHE_TTL_SECS",
                reason: format!(
                    "must be < the positive pool cache TTL ({}s), got {}",
                    POOL_CACHE_POSITIVE_TTL_SECS, self.pool_negative_cache_ttl_secs
                ),
            });
        }

        // ── Sentry DSN (#2241) ───────────────────────────────────────────────
        // A malformed DSN would otherwise only surface as silently-dropped
        // error reports after startup.
        if let Some(dsn) = &self.sentry_dsn {
            validate_url_scheme(dsn, "PREDIFI_SENTRY_DSN", &["https://", "http://"])?;
            validate_url_has_host(dsn, "PREDIFI_SENTRY_DSN")?;
        }

        // ── Indexer ──────────────────────────────────────────────────────────
        if self.indexer_max_batch_size == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_INDEXER_MAX_BATCH_SIZE",
                reason: String::from("must be greater than zero"),
            });
        }

        // ── Log level ───────────────────────────────────────────────────────
        if let Err(reason) = validate_log_level(&self.log_level) {
            return Err(ConfigError::InvalidValue {
                key: "RUST_LOG",
                reason,
            });
        }

        // ── Admin API key (#2070) ────────────────────────────────────────────
        // A missing or weak key leaves the admin log-level endpoint unusable
        // (or trivially guessable). Report it once at startup in every
        // environment; the endpoint still fails closed with 401.
        let weak_admin_key = match &self.admin_api_key {
            None => true,
            Some(key) => key.len() < 32,
        };
        if weak_admin_key {
            tracing::warn!(
                production = self.is_production(),
                "PREDIFI_ADMIN_API_KEY is missing or shorter than 32 bytes; \
                 the admin log-level endpoint will reject all requests"
            );
        }

        // ── Email / SMTP (#1929) ────────────────────────────────────────────
        if self.smtp_port == 0 {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SMTP_PORT",
                reason: String::from("must be a non-zero TCP port (1-65535)"),
            });
        }
        // A host without credentials (or credentials without a host) is an
        // incompatible combination: it would fail only at first send time.
        if self.smtp_host.is_some() && self.smtp_username.is_some() && self.smtp_password.is_none() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SMTP_PASSWORD",
                reason: String::from(
                    "must be set when PREDIFI_SMTP_USERNAME is set (SMTP auth requires both)",
                ),
            });
        }
        if self.smtp_host.is_some() && self.smtp_username.is_none() && self.smtp_password.is_some() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SMTP_USERNAME",
                reason: String::from(
                    "must be set when PREDIFI_SMTP_PASSWORD is set (SMTP auth requires both)",
                ),
            });
        }
        if self.smtp_host.is_some() && self.smtp_from.trim().is_empty() {
            return Err(ConfigError::InvalidValue {
                key: "PREDIFI_SMTP_FROM",
                reason: String::from(
                    "must be a non-empty address when SMTP delivery is enabled",
                ),
            });
        }

        // ── Push gateway ─────────────────────────────────────────────────────
        if let Some(url) = &self.push_gateway_url {
            let is_https = url.starts_with("https://");
            let is_local_http = !self.is_production() && url.starts_with("http://");
            if !is_https && !is_local_http {
                return Err(ConfigError::InvalidValue {
                    key: "PREDIFI_PUSH_GATEWAY_URL",
                    reason: String::from("must be an https:// URL (http:// only outside production)"),
                });
            }
            validate_url_has_host(url, "PREDIFI_PUSH_GATEWAY_URL")?;
        }

        Ok(())
    }

    /// Return the `host:port` string used to bind the TCP listener.
    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// `true` when `PREDIFI_APP_ENV` is `production` (case-insensitive).
    pub fn is_production(&self) -> bool {
        self.app_env.eq_ignore_ascii_case(PRODUCTION_ENV_VALUE)
    }

    /// Build a minimal [`Config`] suitable for unit and integration tests.
    ///
    /// Uses `127.0.0.1:0` (OS-assigned port), an in-memory-style Postgres URL,
    /// and the compiled-in fee defaults so tests do not depend on environment
    /// variables.
    pub fn default_for_test() -> Self {
        Self {
            host: String::from("127.0.0.1"),
            port: 0,
            database_url: String::from("postgres://localhost/test"),
            db_max_connections: 1,
            db_min_connections: 1,
            db_acquire_timeout_secs: 1,
            db_statement_timeout_secs: 1,
            db_idle_timeout_secs: 60,
            db_connect_max_attempts: 1,
            db_connect_base_delay_ms: 0,
            db_connect_max_delay_ms: 0,
            db_connect_timeout_secs: 5,
            rpc_health_timeout_secs: 2,
            rpc_health_retry_count: 3,
            rpc_timeout_secs: 30,
            shutdown_timeout_secs: 5,
            log_level: String::from("debug"),
            treasury_fee_bps: DEFAULT_TREASURY_FEE_BPS,
            referral_fee_bps: DEFAULT_REFERRAL_FEE_BPS,
            stellar_rpc_url: String::from(DEFAULT_STELLAR_RPC_URL),
            predifi_contract_id: None,
            sentry_dsn: None,
            redis_url: String::from(DEFAULT_REDIS_URL),
            redis_required: DEFAULT_REDIS_REQUIRED,
            pool_negative_cache_ttl_secs: DEFAULT_POOL_NEGATIVE_CACHE_TTL_SECS,
            cors_allowed_origins: DEFAULT_CORS_ORIGINS.iter().map(|s| s.to_string()).collect(),
            secret_key: String::from(DEFAULT_SECRET_KEY),
            jwt_key_version: 0,
            indexer_max_batch_size: DEFAULT_INDEXER_MAX_BATCH_SIZE,
            indexer_api_key: None,
            app_env: String::from(DEFAULT_APP_ENV),
            allowed_ws_origins: Vec::new(), // Empty for permissive mode in tests
            ws_ping_interval_secs: DEFAULT_WS_PING_INTERVAL_SECS,
            ws_max_missed_pongs: DEFAULT_WS_MAX_MISSED_PONGS,
            ws_max_subscriber_lag: DEFAULT_WS_MAX_SUBSCRIBER_LAG,
            smtp_host: None,
            smtp_port: 587,
            smtp_username: None,
            smtp_password: None,
            smtp_from: String::from("noreply@predifi.app"),
            push_gateway_url: None,
            push_gateway_token: None,
            metrics_token: None,
            admin_api_key: None,
            trust_proxy_headers: false,
        }
    }
}

/// Error returned when a configuration value cannot be parsed or is logically invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// An environment variable was set but its value could not be parsed as the
    /// expected numeric type.
    InvalidNumber {
        /// Name of the environment variable.
        key: &'static str,
        /// The raw string value that failed to parse.
        value: String,
        /// Human-readable parse error from the standard library.
        reason: String,
    },
    /// An environment variable was set to a syntactically valid string but the
    /// value violates a semantic constraint (e.g. min > max, invalid URL).
    InvalidValue {
        /// Name of the environment variable.
        key: &'static str,
        /// Human-readable description of the constraint that was violated.
        reason: String,
    },
    /// A required environment variable is absent and has no compiled-in default.
    MissingRequired {
        /// Name of the missing environment variable.
        key: &'static str,
        /// Human-readable description of what the variable is used for.
        description: &'static str,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNumber { key, value, reason } => {
                write!(f, "invalid value for {}='{}': {}", key, value, reason)
            }
            Self::InvalidValue { key, reason } => {
                write!(f, "invalid value for {}: {}", key, reason)
            }
            Self::MissingRequired { key, description } => {
                write!(
                    f,
                    "required environment variable '{}' is not set ({})",
                    key, description
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Parse and strictly validate the `PREDIFI_CORS_ALLOWED_ORIGINS` environment variable.
///
/// The value must be a comma-separated list of origins.  Each origin must:
/// - Use the `http` or `https` scheme.
/// - Contain a non-empty host.
/// - Have **no** path component other than an optional trailing slash on the root.
/// - Have **no** query string or fragment.
///
/// Returns the default origins when the variable is absent.
fn parse_cors_origins(vars: &HashMap<String, String>) -> Result<Vec<String>, ConfigError> {
    let raw = match vars.get("PREDIFI_CORS_ALLOWED_ORIGINS") {
        Some(v) => v.clone(),
        None => {
            return Ok(DEFAULT_CORS_ORIGINS.iter().map(|s| s.to_string()).collect());
        }
    };

    let origins: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if origins.is_empty() {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: String::from("must contain at least one origin"),
        });
    }

    for origin in &origins {
        validate_cors_origin(origin)?;
    }

    Ok(origins)
}

/// Parse and validate the `PREDIFI_WS_ALLOWED_ORIGINS` environment variable.
///
/// The value must be a comma-separated list of origins using the same validation
/// rules as CORS origins. If the variable is absent, returns an empty vector
/// (permissive mode - allows any origin). This is intentional for WebSocket
/// origin validation to be optional in development while enforceable in production.
fn parse_ws_origins(vars: &HashMap<String, String>) -> Result<Vec<String>, ConfigError> {
    let raw = match vars.get("PREDIFI_WS_ALLOWED_ORIGINS") {
        Some(v) => v.clone(),
        None => {
            // Permissive mode when not configured
            return Ok(Vec::new());
        }
    };

    let origins: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // Empty string means explicitly disable restrictions (same as absent)
    if origins.is_empty() {
        return Ok(Vec::new());
    }

    for origin in &origins {
        validate_cors_origin(origin)?;
    }

    Ok(origins)
}

/// Validate a single CORS origin string.
///
/// A valid origin is `scheme://host` or `scheme://host:port` where:
/// - `scheme` is `http` or `https`
/// - `host` is non-empty
/// - There is no path (other than an empty path or bare `/`), no query, and no fragment.
fn validate_cors_origin(origin: &str) -> Result<(), ConfigError> {
    // Reject wildcards and the special `null` origin outright.
    if origin == "*" || origin.eq_ignore_ascii_case("null") {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: format!(
                "'{}' is not a valid origin — wildcards and 'null' are not permitted",
                origin
            ),
        });
    }

    // Split off the scheme.
    let rest = if let Some(r) = origin.strip_prefix("https://") {
        r
    } else if let Some(r) = origin.strip_prefix("http://") {
        r
    } else {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: format!(
                "'{}' is not a valid origin — must start with 'http://' or 'https://'",
                origin
            ),
        });
    };

    // Reject fragments and query strings.
    if rest.contains('#') || rest.contains('?') {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: format!(
                "'{}' is not a valid origin — must not contain a query string or fragment",
                origin
            ),
        });
    }

    // Split host[:port] from any path component.
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };

    // A path other than "" or "/" is not allowed in an origin.
    if !path.is_empty() && path != "/" {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: format!(
                "'{}' is not a valid origin — must not contain a path component",
                origin
            ),
        });
    }

    // The host part must be non-empty.
    let host = match authority.rfind(':') {
        // Possible port — strip it and validate.
        Some(colon_idx) => {
            let port_str = &authority[colon_idx + 1..];
            // Only treat it as a port if it's all digits; otherwise it's part of an IPv6 address.
            if port_str.chars().all(|c| c.is_ascii_digit()) {
                let port: u32 = port_str.parse().unwrap_or(u32::MAX);
                if port > 65535 {
                    return Err(ConfigError::InvalidValue {
                        key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                        reason: format!(
                            "'{}' is not a valid origin — port {} is out of range (0-65535)",
                            origin, port_str
                        ),
                    });
                }
                &authority[..colon_idx]
            } else {
                authority
            }
        }
        None => authority,
    };

    if host.is_empty() {
        return Err(ConfigError::InvalidValue {
            key: "PREDIFI_CORS_ALLOWED_ORIGINS",
            reason: format!(
                "'{}' is not a valid origin — host must not be empty",
                origin
            ),
        });
    }

    Ok(())
}

fn get_string(vars: &HashMap<String, String>, key: &'static str, default: &str) -> String {
    vars.get(key)
        .map_or_else(|| default.to_string(), |value| value.clone())
}

fn get_u16(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: u16,
) -> Result<u16, ConfigError> {
    match vars.get(key) {
        Some(value) => value
            .parse::<u16>()
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(default),
    }
}

fn get_u32(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: u32,
) -> Result<u32, ConfigError> {
    match vars.get(key) {
        Some(value) => value
            .parse::<u32>()
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(default),
    }
}

fn get_u8(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: u8,
) -> Result<u8, ConfigError> {
    match vars.get(key) {
        Some(value) => value
            .parse::<u8>()
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(default),
    }
}

fn get_u64(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: u64,
) -> Result<u64, ConfigError> {
    match vars.get(key) {
        Some(value) => value
            .parse::<u64>()
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(default),
    }
}

fn get_optional_u64(
    vars: &HashMap<String, String>,
    key: &'static str,
) -> Result<Option<u64>, ConfigError> {
    match vars
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => value
            .parse::<u64>()
            .map(Some)
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(None),
    }
}

fn get_bool(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: bool,
) -> Result<bool, ConfigError> {
    match vars.get(key) {
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Ok(true),
            "false" | "0" | "no" | "off" => Ok(false),
            _ => Err(ConfigError::InvalidValue {
                key,
                reason: format!("must be a boolean (true/false), got '{value}'"),
            }),
        },
        None => Ok(default),
    }
}

fn get_usize(
    vars: &HashMap<String, String>,
    key: &'static str,
    default: usize,
) -> Result<usize, ConfigError> {
    match vars.get(key) {
        Some(value) => value
            .parse::<usize>()
            .map_err(|err| to_number_error(key, value, err)),
        None => Ok(default),
    }
}

fn to_number_error(key: &'static str, value: &str, err: ParseIntError) -> ConfigError {
    ConfigError::InvalidNumber {
        key,
        value: value.to_string(),
        reason: err.to_string(),
    }
}

/// Ensure `url` begins with one of the allowed schemes.
fn validate_url_scheme(url: &str, key: &'static str, schemes: &[&str]) -> Result<(), ConfigError> {
    if schemes.iter().any(|scheme| url.starts_with(scheme)) {
        Ok(())
    } else {
        Err(ConfigError::InvalidValue {
            key,
            reason: format!("must start with one of: {}", schemes.join(", ")),
        })
    }
}

/// Ensure `url` has a non-empty host after the scheme.
///
/// This catches malformed URLs like `postgres:///dbname` or `redis:///` that
/// pass the scheme check but have no host, which would cause a confusing
/// runtime error at connection time.
fn validate_url_has_host(url: &str, key: &'static str) -> Result<(), ConfigError> {
    // Strip the scheme (e.g. "postgres://", "redis://", "https://").
    let after_scheme = match url.find("://") {
        Some(idx) => &url[idx + 3..],
        None => {
            // validate_url_scheme already caught this, but be defensive.
            return Err(ConfigError::InvalidValue {
                key,
                reason: String::from("missing '://' separator"),
            });
        }
    };

    // The authority ends at the first '/', '?', or '#'.
    let authority = match after_scheme.find(['/', '?', '#']) {
        Some(idx) => &after_scheme[..idx],
        None => after_scheme,
    };

    // Strip optional userinfo (user:pass@).
    let host_and_port = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };

    // Strip optional port.
    let host = match host_and_port.rfind(':') {
        Some(colon) => {
            let port_str = &host_and_port[colon + 1..];
            if port_str.chars().all(|c| c.is_ascii_digit()) {
                &host_and_port[..colon]
            } else {
                host_and_port
            }
        }
        None => host_and_port,
    };

    if host.is_empty() {
        return Err(ConfigError::InvalidValue {
            key,
            reason: format!("URL '{}' has no host — check for a missing hostname", url),
        });
    }

    Ok(())
}

/// Validate an `EnvFilter`-style log directive list at startup.
///
/// Accepts comma-separated directives such as `info`,
/// `predifi_backend=debug,warn`. When a directive carries `target=level`, the
/// level must be a known tracing level; a bare directive must be a known level
/// or a target name. Invalid values would otherwise surface only when the
/// tracing subscriber is built.
fn validate_log_level(value: &str) -> Result<(), String> {
    const LEVELS: [&str; 6] = ["error", "warn", "info", "debug", "trace", "off"];

    for directive in value.split(',') {
        let directive = directive.trim();
        if directive.is_empty() {
            return Err(String::from(
                "must be a comma-separated list of log directives with no empty entries \
                 (e.g. 'info' or 'predifi_backend=debug,warn')",
            ));
        }

        let level = match directive.rsplit_once('=') {
            Some((target, level)) => {
                if target.trim().is_empty() {
                    return Err(format!(
                        "directive '{}' is missing a target before '='",
                        directive
                    ));
                }
                level.trim()
            }
            // A bare directive is either a level or a target name.
            None => {
                if LEVELS.iter().any(|l| l.eq_ignore_ascii_case(directive)) {
                    continue;
                }
                if directive.contains(':')
                    && directive
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':'))
                {
                    continue;
                }
                return Err(format!(
                    "'{}' is not a valid log level or directive; expected one of {}",
                    directive,
                    LEVELS.join(", ")
                ));
            }
        };

        if !LEVELS.iter().any(|l| l.eq_ignore_ascii_case(level)) {
            return Err(format!(
                "'{}' is not a valid log level; expected one of {}",
                level,
                LEVELS.join(", ")
            ));
        }
    }

    Ok(())
}

/// Return the value of `key` from `vars`, or `Err(ConfigError::MissingRequired)` if absent.///
/// Use this for environment variables that **must** be explicitly set in
/// production deployments (i.e. variables with no safe compiled-in default).
#[allow(dead_code)]
fn get_required_string(
    vars: &HashMap<String, String>,
    key: &'static str,
    description: &'static str,
) -> Result<String, ConfigError> {
    vars.get(key)
        .cloned()
        .ok_or(ConfigError::MissingRequired { key, description })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_uses_defaults_when_env_is_missing() {
        let vars = HashMap::new();
        let config = Config::from_map(&vars).expect("defaults should build a valid config");

        assert_eq!(config.host, DEFAULT_HOST);
        assert_eq!(config.port, DEFAULT_PORT);
        assert_eq!(config.database_url, DEFAULT_DATABASE_URL);
        assert_eq!(config.db_max_connections, DEFAULT_DB_MAX_CONNECTIONS);
        assert_eq!(config.db_min_connections, DEFAULT_DB_MIN_CONNECTIONS);
        assert_eq!(
            config.db_acquire_timeout_secs,
            DEFAULT_DB_ACQUIRE_TIMEOUT_SECS
        );
        assert_eq!(
            config.db_statement_timeout_secs,
            DEFAULT_DB_STATEMENT_TIMEOUT_SECS
        );
        assert_eq!(config.db_idle_timeout_secs, DEFAULT_DB_IDLE_TIMEOUT_SECS);
        assert_eq!(config.log_level, DEFAULT_LOG_LEVEL);
        assert_eq!(config.treasury_fee_bps, DEFAULT_TREASURY_FEE_BPS);
        assert_eq!(config.referral_fee_bps, DEFAULT_REFERRAL_FEE_BPS);
        assert_eq!(config.redis_url, DEFAULT_REDIS_URL);
        assert_eq!(config.rpc_timeout_secs, DEFAULT_RPC_TIMEOUT_SECS);
    }

    #[test]
    fn config_rejects_non_numeric_port() {
        let vars = HashMap::from([(
            String::from("PREDIFI_APP_PORT"),
            String::from("not-a-number"),
        )]);
        let error = Config::from_map(&vars).expect_err("port must be numeric");

        assert!(
            matches!(
                error,
                ConfigError::InvalidNumber {
                    key: "PREDIFI_APP_PORT",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_rejects_min_connections_larger_than_max() {
        let vars = HashMap::from([
            (
                String::from("PREDIFI_DB_MIN_CONNECTIONS"),
                String::from("20"),
            ),
            (
                String::from("PREDIFI_DB_MAX_CONNECTIONS"),
                String::from("10"),
            ),
        ]);
        let error = Config::from_map(&vars).expect_err("min > max must be rejected");

        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_DB_MIN_CONNECTIONS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    // ── CORS origin validation ────────────────────────────────────────────────

    #[test]
    fn cors_defaults_when_env_absent() {
        let vars = HashMap::new();
        let config = Config::from_map(&vars).expect("defaults should be valid");
        let expected: Vec<String> = DEFAULT_CORS_ORIGINS.iter().map(|s| s.to_string()).collect();
        assert_eq!(config.cors_allowed_origins, expected);
    }

    #[test]
    fn cors_accepts_valid_https_origin() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com"),
        )]);
        let config = Config::from_map(&vars).expect("valid https origin should be accepted");
        assert_eq!(config.cors_allowed_origins, vec!["https://example.com"]);
    }

    #[test]
    fn cors_accepts_valid_http_origin_with_port() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("http://localhost:5173"),
        )]);
        let config = Config::from_map(&vars).expect("http origin with port should be accepted");
        assert_eq!(config.cors_allowed_origins, vec!["http://localhost:5173"]);
    }

    #[test]
    fn cors_accepts_multiple_valid_origins() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://app.example.com,https://admin.example.com"),
        )]);
        let config = Config::from_map(&vars).expect("multiple valid origins should be accepted");
        assert_eq!(
            config.cors_allowed_origins,
            vec!["https://app.example.com", "https://admin.example.com"]
        );
    }

    #[test]
    fn cors_trims_whitespace_around_origins() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("  https://app.example.com , https://admin.example.com  "),
        )]);
        let config = Config::from_map(&vars).expect("whitespace should be trimmed");
        assert_eq!(
            config.cors_allowed_origins,
            vec!["https://app.example.com", "https://admin.example.com"]
        );
    }

    #[test]
    fn cors_rejects_wildcard() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("*"),
        )]);
        let error = Config::from_map(&vars).expect_err("wildcard must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_null_origin() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("null"),
        )]);
        let error = Config::from_map(&vars).expect_err("null origin must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_missing_scheme() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("example.com"),
        )]);
        let error = Config::from_map(&vars).expect_err("origin without scheme must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_ftp_scheme() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("ftp://example.com"),
        )]);
        let error = Config::from_map(&vars).expect_err("ftp scheme must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_origin_with_path() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com/api"),
        )]);
        let error = Config::from_map(&vars).expect_err("origin with path must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_origin_with_query_string() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com?foo=bar"),
        )]);
        let error = Config::from_map(&vars).expect_err("origin with query string must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_origin_with_fragment() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com#section"),
        )]);
        let error = Config::from_map(&vars).expect_err("origin with fragment must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_port_out_of_range() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com:99999"),
        )]);
        let error = Config::from_map(&vars).expect_err("port > 65535 must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn cors_rejects_empty_list() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("   "),
        )]);
        let error = Config::from_map(&vars).expect_err("empty origin list must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_CORS_ALLOWED_ORIGINS",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    // ── Specific error codes for config (issue #976) ──────────────────────────

    /// `get_required_string` returns `MissingRequired` when the variable is absent.
    #[test]
    fn missing_required_error_when_variable_absent() {
        let vars = HashMap::new();
        let error = get_required_string(&vars, "PREDIFI_SECRET_KEY", "JWT signing secret")
            .expect_err("absent required variable must produce an error");

        assert!(
            matches!(
                error,
                ConfigError::MissingRequired {
                    key: "PREDIFI_SECRET_KEY",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    /// `get_required_string` succeeds when the variable is present.
    #[test]
    fn required_string_succeeds_when_variable_present() {
        let vars = HashMap::from([(
            String::from("PREDIFI_SECRET_KEY"),
            String::from("supersecret"),
        )]);
        let value = get_required_string(&vars, "PREDIFI_SECRET_KEY", "JWT signing secret")
            .expect("present required variable must succeed");
        assert_eq!(value, "supersecret");
    }

    /// `MissingRequired` display message includes the variable name and description.
    #[test]
    fn missing_required_display_includes_key_and_description() {
        let error = ConfigError::MissingRequired {
            key: "PREDIFI_SECRET_KEY",
            description: "JWT signing secret",
        };
        let msg = error.to_string();
        assert!(
            msg.contains("PREDIFI_SECRET_KEY"),
            "error message must contain the variable name, got: {msg}"
        );
        assert!(
            msg.contains("JWT signing secret"),
            "error message must contain the description, got: {msg}"
        );
    }

    /// `InvalidNumber` display message includes the variable name and bad value.
    #[test]
    fn invalid_number_display_includes_key_and_value() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_PORT"), String::from("not-a-port"))]);
        let error = Config::from_map(&vars).expect_err("non-numeric port must fail");
        let msg = error.to_string();
        assert!(
            msg.contains("PREDIFI_APP_PORT"),
            "error message must contain the variable name, got: {msg}"
        );
        assert!(
            msg.contains("not-a-port"),
            "error message must contain the bad value, got: {msg}"
        );
    }

    /// `InvalidValue` display message includes the variable name and reason.
    #[test]
    fn invalid_value_display_includes_key_and_reason() {
        let vars = HashMap::from([
            (
                String::from("PREDIFI_DB_MIN_CONNECTIONS"),
                String::from("50"),
            ),
            (
                String::from("PREDIFI_DB_MAX_CONNECTIONS"),
                String::from("10"),
            ),
        ]);
        let error = Config::from_map(&vars).expect_err("min > max must fail");
        let msg = error.to_string();
        assert!(
            msg.contains("PREDIFI_DB_MIN_CONNECTIONS"),
            "error message must contain the variable name, got: {msg}"
        );
    }

    // ── String field overrides ────────────────────────────────────────────────

    #[test]
    fn config_reads_host_from_env() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_HOST"), String::from("127.0.0.1"))]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.host, "127.0.0.1");
    }

    #[test]
    fn config_reads_database_url_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DATABASE_URL"),
            String::from("postgres://user:pass@db:5432/mydb"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.database_url, "postgres://user:pass@db:5432/mydb");
    }

    #[test]
    fn config_reads_stellar_rpc_url_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_STELLAR_RPC_URL"),
            String::from("https://my-rpc.example.com"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.stellar_rpc_url, "https://my-rpc.example.com");
    }

    #[test]
    fn config_reads_predifi_contract_id_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_CONTRACT_ID"),
            String::from(" CABC123 "),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.predifi_contract_id.as_deref(), Some("CABC123"));
    }

    #[test]
    fn config_reads_redis_url_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_REDIS_URL"),
            String::from("redis://redis-host:6380"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.redis_url, "redis://redis-host:6380");
    }

    #[test]
    fn config_reads_log_level_from_env() {
        let vars = HashMap::from([(String::from("RUST_LOG"), String::from("warn"))]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.log_level, "warn");
    }

    // ── Numeric field overrides and invalid-input rejection ───────────────────

    #[test]
    fn config_reads_port_from_env() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_PORT"), String::from("8080"))]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.port, 8080);
    }

    #[test]
    fn config_reads_db_max_connections_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_MAX_CONNECTIONS"),
            String::from("25"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.db_max_connections, 25);
    }

    #[test]
    fn config_rejects_non_numeric_db_max_connections() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_MAX_CONNECTIONS"),
            String::from("x"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_DB_MAX_CONNECTIONS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_db_acquire_timeout_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_ACQUIRE_TIMEOUT_SECS"),
            String::from("60"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.db_acquire_timeout_secs, 60);
    }

    #[test]
    fn config_rejects_non_numeric_db_acquire_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_ACQUIRE_TIMEOUT_SECS"),
            String::from("never"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_DB_ACQUIRE_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_db_statement_timeout_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_STATEMENT_TIMEOUT_SECS"),
            String::from("15"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.db_statement_timeout_secs, 15);
    }

    #[test]
    fn config_rejects_non_numeric_db_statement_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_STATEMENT_TIMEOUT_SECS"),
            String::from("slow"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_DB_STATEMENT_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_zero_db_statement_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_STATEMENT_TIMEOUT_SECS"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_STATEMENT_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_db_idle_timeout_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_IDLE_TIMEOUT_SECS"),
            String::from("120"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.db_idle_timeout_secs, 120);
    }

    #[test]
    fn config_rejects_non_numeric_db_idle_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_IDLE_TIMEOUT_SECS"),
            String::from("idle"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_DB_IDLE_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_zero_db_idle_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_IDLE_TIMEOUT_SECS"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_IDLE_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_zero_db_acquire_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_ACQUIRE_TIMEOUT_SECS"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_ACQUIRE_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_rpc_health_timeout_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_RPC_HEALTH_TIMEOUT_SECS"),
            String::from("5"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.rpc_health_timeout_secs, 5);
    }

    #[test]
    fn config_rejects_non_numeric_rpc_health_timeout() {
        let vars = HashMap::from([(
            String::from("PREDIFI_RPC_HEALTH_TIMEOUT_SECS"),
            String::from("fast"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_rpc_health_retry_count_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_RPC_HEALTH_RETRY_COUNT"),
            String::from("5"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.rpc_health_retry_count, 5);
    }

    #[test]
    fn config_rejects_rpc_health_retry_count_overflow() {
        // u8 max is 255; 300 overflows
        let vars = HashMap::from([(
            String::from("PREDIFI_RPC_HEALTH_RETRY_COUNT"),
            String::from("300"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_RPC_HEALTH_RETRY_COUNT",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_rpc_timeout_secs_from_env() {
        let vars = HashMap::from([(String::from("RPC_TIMEOUT_SECS"), String::from("30"))]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.rpc_timeout_secs, 30);
    }

    #[test]
    fn config_rejects_non_numeric_rpc_timeout() {
        let vars = HashMap::from([(String::from("RPC_TIMEOUT_SECS"), String::from("inf"))]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "RPC_TIMEOUT_SECS",
                ..
            })
        ));
    }

    // ── Graceful shutdown timeout ─────────────────────────────────────────────

    /// When `PREDIFI_SHUTDOWN_TIMEOUT_SECS` is absent we fall back to the
    /// compiled-in default.
    #[test]
    fn shutdown_timeout_defaults_when_env_absent() {
        let vars = HashMap::new();
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.shutdown_timeout_secs, DEFAULT_SHUTDOWN_TIMEOUT_SECS);
    }

    /// Operators can override the shutdown grace period.
    #[test]
    fn shutdown_timeout_reads_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_SHUTDOWN_TIMEOUT_SECS"),
            String::from("60"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.shutdown_timeout_secs, 60);
    }

    /// Reject a zero shutdown timeout — the server must allow at least one
    /// tick for in-flight requests to begin draining.
    #[test]
    fn shutdown_timeout_rejects_zero() {
        let vars = HashMap::from([(
            String::from("PREDIFI_SHUTDOWN_TIMEOUT_SECS"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_SHUTDOWN_TIMEOUT_SECS",
                ..
            })
        ));
    }

    /// Reject non-numeric shutdown timeout values.
    #[test]
    fn shutdown_timeout_rejects_non_numeric() {
        let vars = HashMap::from([(
            String::from("PREDIFI_SHUTDOWN_TIMEOUT_SECS"),
            String::from("fast"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_SHUTDOWN_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_treasury_fee_bps_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_TREASURY_FEE_BPS"),
            String::from("500"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.treasury_fee_bps, 500);
    }

    #[test]
    fn config_rejects_non_numeric_treasury_fee_bps() {
        let vars = HashMap::from([(
            String::from("PREDIFI_TREASURY_FEE_BPS"),
            String::from("high"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_TREASURY_FEE_BPS",
                ..
            })
        ));
    }

    #[test]
    fn config_reads_referral_fee_bps_from_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_REFERRAL_FEE_BPS"),
            String::from("3000"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.referral_fee_bps, 3000);
    }

    #[test]
    fn config_rejects_non_numeric_referral_fee_bps() {
        let vars = HashMap::from([(
            String::from("PREDIFI_REFERRAL_FEE_BPS"),
            String::from("lots"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidNumber {
                key: "PREDIFI_REFERRAL_FEE_BPS",
                ..
            })
        ));
    }

    // ── Optional fields ───────────────────────────────────────────────────────

    #[test]
    fn sentry_dsn_is_none_when_absent() {
        let vars = HashMap::new();
        let config = Config::from_map(&vars).unwrap();
        assert!(config.sentry_dsn.is_none());
    }

    #[test]
    fn sentry_dsn_is_some_when_set() {
        let vars = HashMap::from([(
            String::from("PREDIFI_SENTRY_DSN"),
            String::from("https://abc@sentry.io/123"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(
            config.sentry_dsn.as_deref(),
            Some("https://abc@sentry.io/123")
        );
    }

    // ── bind_address ──────────────────────────────────────────────────────────

    #[test]
    fn bind_address_combines_host_and_port() {
        let vars = HashMap::from([
            (String::from("PREDIFI_APP_HOST"), String::from("0.0.0.0")),
            (String::from("PREDIFI_APP_PORT"), String::from("9000")),
        ]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.bind_address(), "0.0.0.0:9000");
    }

    // ── CORS: additional edge cases ───────────────────────────────────────────

    #[test]
    fn cors_accepts_trailing_slash_on_root() {
        // A bare trailing slash (scheme://host/) is permitted — it is equivalent
        // to scheme://host and browsers may normalise to this form.
        let vars = HashMap::from([(
            String::from("PREDIFI_CORS_ALLOWED_ORIGINS"),
            String::from("https://example.com/"),
        )]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.cors_allowed_origins, vec!["https://example.com/"]);
    }

    #[test]
    fn validate_rejects_invalid_database_url_scheme() {
        let config = Config {
            database_url: String::from("mysql://localhost/db"),
            ..Config::default_for_test()
        };
        let error = config.validate().expect_err("mysql URL must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_DATABASE_URL",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn validate_rejects_treasury_fee_above_100_percent() {
        let config = Config {
            treasury_fee_bps: 10_001,
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_TREASURY_FEE_BPS",
                ..
            })
        ));
    }

    #[test]
    fn validate_accepts_default_for_test_config() {
        Config::default_for_test()
            .validate()
            .expect("default test config must be valid");
    }

    #[test]
    fn config_rejects_zero_listener_start_ledger() {
        let vars = HashMap::from([(
            String::from("PREDIFI_LISTENER_START_LEDGER"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_LISTENER_START_LEDGER",
                ..
            })
        ));
    }

    // ── New validations ───────────────────────────────────────────────────────

    // -- host --

    #[test]
    fn validate_rejects_empty_host() {
        let config = Config {
            host: String::new(),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_APP_HOST",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_empty_host_via_env() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_HOST"), String::new())]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_APP_HOST",
                ..
            })
        ));
    }

    // -- URL host presence --

    #[test]
    fn validate_rejects_database_url_without_host() {
        let config = Config {
            database_url: String::from("postgres:///dbname"),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DATABASE_URL",
                ..
            })
        ));
    }

    #[test]
    fn validate_rejects_redis_url_without_host() {
        let config = Config {
            redis_url: String::from("redis:///"),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_REDIS_URL",
                ..
            })
        ));
    }

    #[test]
    fn validate_rejects_stellar_rpc_url_without_host() {
        let config = Config {
            stellar_rpc_url: String::from("https:///rpc"),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_STELLAR_RPC_URL",
                ..
            })
        ));
    }

    #[test]
    fn validate_accepts_urls_with_userinfo() {
        // postgres://user:pass@host/db is a legitimate URL with userinfo — host must not be
        // mistakenly parsed as empty.
        let config = Config {
            database_url: String::from("postgres://user:pass@db-host:5432/predifi"),
            ..Config::default_for_test()
        };
        config
            .validate()
            .expect("URL with userinfo should be valid");
    }

    // -- db_connect_timeout_secs --

    #[test]
    fn validate_rejects_zero_db_connect_timeout_secs() {
        let config = Config {
            db_connect_timeout_secs: 0,
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_zero_db_connect_timeout_via_env() {
        let vars = HashMap::from([(
            String::from("PREDIFI_DB_CONNECT_TIMEOUT_SECS"),
            String::from("0"),
        )]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_TIMEOUT_SECS",
                ..
            })
        ));
    }

    // -- db_connect_base_delay_ms > db_connect_max_delay_ms --

    #[test]
    fn validate_rejects_base_delay_larger_than_max_delay_when_retries_enabled() {
        let config = Config {
            db_connect_max_attempts: 3,
            db_connect_base_delay_ms: 10_000,
            db_connect_max_delay_ms: 1_000,
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_BASE_DELAY_MS",
                ..
            })
        ));
    }

    #[test]
    fn validate_accepts_base_delay_larger_than_max_delay_when_only_one_attempt() {
        // With a single attempt there are no retries so the delay values are
        // never used — the constraint does not apply.
        let config = Config {
            db_connect_max_attempts: 1,
            db_connect_base_delay_ms: 10_000,
            db_connect_max_delay_ms: 0,
            ..Config::default_for_test()
        };
        config
            .validate()
            .expect("base > max delay is harmless when max_attempts == 1");
    }

    #[test]
    fn config_rejects_base_delay_larger_than_max_delay_via_env() {
        let vars = HashMap::from([
            (
                String::from("PREDIFI_DB_CONNECT_MAX_ATTEMPTS"),
                String::from("3"),
            ),
            (
                String::from("PREDIFI_DB_CONNECT_BASE_DELAY_MS"),
                String::from("9000"),
            ),
            (
                String::from("PREDIFI_DB_CONNECT_MAX_DELAY_MS"),
                String::from("1000"),
            ),
        ]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_DB_CONNECT_BASE_DELAY_MS",
                ..
            })
        ));
    }

    // -- rpc_health_timeout_secs > rpc_timeout_secs --

    #[test]
    fn validate_rejects_rpc_health_timeout_exceeding_rpc_timeout() {
        let config = Config {
            rpc_health_timeout_secs: 60,
            rpc_timeout_secs: 30,
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn validate_accepts_rpc_health_timeout_equal_to_rpc_timeout() {
        let config = Config {
            rpc_health_timeout_secs: 30,
            rpc_timeout_secs: 30,
            ..Config::default_for_test()
        };
        config
            .validate()
            .expect("health timeout equal to rpc timeout should be valid");
    }

    #[test]
    fn config_rejects_rpc_health_timeout_exceeding_rpc_timeout_via_env() {
        let vars = HashMap::from([
            (
                String::from("PREDIFI_RPC_HEALTH_TIMEOUT_SECS"),
                String::from("100"),
            ),
            (String::from("RPC_TIMEOUT_SECS"), String::from("30")),
        ]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_RPC_HEALTH_TIMEOUT_SECS",
                ..
            })
        ));
    }

    #[test]
    fn from_map_requires_indexer_api_key_in_production() {
        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("PREDIFI_APP_ENV".into(), "production".into());
        vars.insert(
            "PREDIFI_DATABASE_URL".into(),
            "postgres://localhost/predifi".into(),
        );
        vars.insert(
            "PREDIFI_SECRET_KEY".into(),
            "a-very-strong-production-secret-key-at-least-32-bytes".into(),
        );
        vars.insert(
            "PREDIFI_WS_ALLOWED_ORIGINS".into(),
            "https://app.predifi.com".into(),
        );

        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::MissingRequired {
                key: "PREDIFI_INDEXER_API_KEY",
                ..
            })
        ));

        vars.insert("PREDIFI_INDEXER_API_KEY".into(), "indexer-secret".into());
        let config = Config::from_map(&vars).expect("production config with indexer key");
        assert_eq!(config.indexer_api_key.as_deref(), Some("indexer-secret"));
    }

    // -- production dev secret rejection --

    #[test]
    fn validate_rejects_default_dev_secret_in_production() {
        let config = Config {
            app_env: String::from("production"),
            secret_key: String::from(DEFAULT_SECRET_KEY),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_SECRET_KEY",
                ..
            })
        ));
    }

    #[test]
    fn validate_accepts_default_dev_secret_outside_production() {
        // The dev secret is only banned in production; development/staging are fine.
        let config = Config {
            app_env: String::from("staging"),
            secret_key: String::from(DEFAULT_SECRET_KEY),
            ..Config::default_for_test()
        };
        config
            .validate()
            .expect("dev secret is allowed outside production");
    }

    #[test]
    fn validate_accepts_strong_secret_in_production() {
        let config = Config {
            app_env: String::from("production"),
            secret_key: String::from("a-very-strong-production-secret-key-at-least-32-bytes"),
            allowed_ws_origins: vec!["https://app.predifi.com".to_string()],
            ..Config::default_for_test()
        };
        config
            .validate()
            .expect("strong secret should be valid in production");
    }

    #[test]
    fn validate_rejects_empty_ws_origins_in_production() {
        let config = Config {
            app_env: String::from("production"),
            secret_key: String::from("a-very-strong-production-secret-key-at-least-32-bytes"),
            allowed_ws_origins: Vec::new(),
            ..Config::default_for_test()
        };
        assert!(matches!(
            config.validate(),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_WS_ALLOWED_ORIGINS",
                ..
            })
        ));
    }

    #[test]
    fn config_rejects_default_secret_in_production_via_env() {
        let vars = HashMap::from([
            (String::from("PREDIFI_APP_ENV"), String::from("production")),
            // Default secret key is not set, so from_map uses DEFAULT_SECRET_KEY.
        ]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue {
                key: "PREDIFI_SECRET_KEY",
                ..
            })
        ));
    }

    // -- app_env field --

    #[test]
    fn config_reads_app_env_from_env() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_ENV"), String::from("staging"))]);
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.app_env, "staging");
    }

    #[test]
    fn config_app_env_defaults_to_development() {
        let vars = HashMap::new();
        let config = Config::from_map(&vars).unwrap();
        assert_eq!(config.app_env, DEFAULT_APP_ENV);
    }

    // -- startup validation of log level, SMTP, and required vars (#1974) --

    #[test]
    fn config_rejects_invalid_log_level() {
        let vars = HashMap::from([(String::from("RUST_LOG"), String::from("verbose"))]);
        let error = Config::from_map(&vars).expect_err("unknown log level must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "RUST_LOG",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_accepts_target_log_directives() {
        let vars = HashMap::from([(
            String::from("RUST_LOG"),
            String::from("predifi_backend=debug,sqlx=info,warn"),
        )]);
        Config::from_map(&vars).expect("target=level directives are valid EnvFilter syntax");
    }

    #[test]
    fn config_rejects_invalid_level_after_target() {
        let vars = HashMap::from([(
            String::from("RUST_LOG"),
            String::from("predifi_backend=verbose"),
        )]);
        let error = Config::from_map(&vars).expect_err("bad level must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "RUST_LOG",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_rejects_smtp_username_without_password() {
        let vars = HashMap::from([
            (String::from("PREDIFI_SMTP_HOST"), String::from("smtp.example.com")),
            (String::from("PREDIFI_SMTP_USERNAME"), String::from("bot")),
        ]);
        let error = Config::from_map(&vars).expect_err("half-configured SMTP auth must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_SMTP_PASSWORD",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_rejects_zero_smtp_port() {
        let vars = HashMap::from([
            (String::from("PREDIFI_SMTP_HOST"), String::from("smtp.example.com")),
            (String::from("PREDIFI_SMTP_PORT"), String::from("0")),
        ]);
        let error = Config::from_map(&vars).expect_err("port 0 must be rejected");
        assert!(
            matches!(
                error,
                ConfigError::InvalidValue {
                    key: "PREDIFI_SMTP_PORT",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_requires_database_url_in_production() {
        let vars = HashMap::from([
            (String::from("PREDIFI_APP_ENV"), String::from("production")),
            (
                String::from("PREDIFI_SECRET_KEY"),
                String::from("a-very-strong-production-secret-key-at-least-32-bytes"),
            ),
            (
                String::from("PREDIFI_WS_ALLOWED_ORIGINS"),
                String::from("https://app.predifi.com"),
            ),
        ]);
        let error =
            Config::from_map(&vars).expect_err("production without PREDIFI_DATABASE_URL must fail");
        assert!(
            matches!(
                error,
                ConfigError::MissingRequired {
                    key: "PREDIFI_DATABASE_URL",
                    ..
                }
            ),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn config_requires_predifi_contract_id_in_production() {
        let vars = HashMap::from([
            (String::from("PREDIFI_APP_ENV"), String::from("production")),
            (
                String::from("PREDIFI_DATABASE_URL"),
                String::from("postgres://postgres@localhost/predifi"),
            ),
            (
                String::from("PREDIFI_SECRET_KEY"),
                String::from("a-very-strong-production-secret-key-at-least-32-bytes"),
            ),
            (
                String::from("PREDIFI_WS_ALLOWED_ORIGINS"),
                String::from("https://app.predifi.com"),
            ),
        ]);
        let error = Config::from_map(&vars)
            .expect_err("production without a PrediFi contract ID must fail");
        assert!(matches!(
            error,
            ConfigError::MissingRequired {
                key: "PREDIFI_CONTRACT_ID",
                ..
            }
        ));
    }

    // ── Startup validation additions (#2241) ──────────────────────────────────

    fn assert_invalid(config: Config, expected: &'static str) {
        match config.validate() {
            Err(ConfigError::InvalidValue { key, .. }) => assert_eq!(key, expected),
            other => panic!("expected InvalidValue for {expected}, got {other:?}"),
        }
    }

    #[test]
    fn validate_rejects_zero_port() {
        assert_invalid(Config { port: 0, ..Config::default_for_test() }, "PREDIFI_APP_PORT");
    }

    #[test]
    fn validate_rejects_min_connections_above_max_on_built_config() {
        let config = Config {
            db_min_connections: 20,
            db_max_connections: 10,
            ..Config::default_for_test()
        };
        assert_invalid(config, "PREDIFI_DB_MIN_CONNECTIONS");
    }

    #[test]
    fn validate_rejects_negative_cache_ttl_not_below_positive_ttl() {
        let config = Config {
            pool_negative_cache_ttl_secs: POOL_CACHE_POSITIVE_TTL_SECS,
            ..Config::default_for_test()
        };
        assert_invalid(config, "PREDIFI_POOL_NEGATIVE_CACHE_TTL_SECS");

        let ok = Config {
            pool_negative_cache_ttl_secs: POOL_CACHE_POSITIVE_TTL_SECS - 1,
            ..Config::default_for_test()
        };
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn validate_rejects_malformed_sentry_dsn() {
        for dsn in ["not-a-url", "ftp://key@sentry.io/1", "https:///42"] {
            let config = Config {
                sentry_dsn: Some(dsn.to_string()),
                ..Config::default_for_test()
            };
            assert_invalid(config, "PREDIFI_SENTRY_DSN");
        }
    }

    #[test]
    fn validate_accepts_well_formed_sentry_dsn() {
        let config = Config {
            sentry_dsn: Some(String::from("https://publickey@o0.ingest.sentry.io/42")),
            ..Config::default_for_test()
        };
        assert!(config.validate().is_ok());
    }

    #[test]
    fn validate_rejects_push_gateway_url_without_host() {
        let config = Config {
            push_gateway_url: Some(String::from("https:///push")),
            ..Config::default_for_test()
        };
        assert_invalid(config, "PREDIFI_PUSH_GATEWAY_URL");
    }

    #[test]
    fn config_rejects_zero_port_via_env() {
        let vars = HashMap::from([(String::from("PREDIFI_APP_PORT"), String::from("0"))]);
        assert!(matches!(
            Config::from_map(&vars),
            Err(ConfigError::InvalidValue { key: "PREDIFI_APP_PORT", .. })
        ));
    }
}
