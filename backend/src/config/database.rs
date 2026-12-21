pub(super) const DEFAULT_DATABASE_URL: &str =
    "postgres://postgres:postgres@localhost:5432/predifi";
pub(super) const DEFAULT_DB_MAX_CONNECTIONS: u32 = 10;
pub(super) const DEFAULT_DB_MIN_CONNECTIONS: u32 = 1;
pub(super) const DEFAULT_DB_ACQUIRE_TIMEOUT_SECS: u64 = 30;
pub(super) const DEFAULT_DB_STATEMENT_TIMEOUT_SECS: u64 = 30;
pub(super) const DEFAULT_DB_IDLE_TIMEOUT_SECS: u64 = 600;
pub(super) const DEFAULT_DB_CONNECT_MAX_ATTEMPTS: u32 = 5;
pub(super) const DEFAULT_DB_CONNECT_BASE_DELAY_MS: u64 = 200;
pub(super) const DEFAULT_DB_CONNECT_MAX_DELAY_MS: u64 = 5_000;
pub(super) const DEFAULT_DB_CONNECT_TIMEOUT_SECS: u64 = 10;
