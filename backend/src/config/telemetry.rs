pub(super) const DEFAULT_SHUTDOWN_TIMEOUT_SECS: u64 =
    crate::constants::DEFAULT_SHUTDOWN_TIMEOUT_SECS;
pub(super) const DEFAULT_LOG_LEVEL: &str = "info";
pub(super) const DEFAULT_APP_ENV: &str = "development";

pub const DEFAULT_CORS_ORIGINS: &[&str] = &[
    "http://localhost:3000",
    "http://localhost:5173",
    "https://predifi.app",
];
