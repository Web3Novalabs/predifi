pub(super) const DEFAULT_RPC_HEALTH_TIMEOUT_SECS: u64 = 2;
pub(super) const DEFAULT_RPC_HEALTH_RETRY_COUNT: u8 = 3;
pub(super) const DEFAULT_RPC_TIMEOUT_SECS: u64 = 30;
pub(super) const DEFAULT_STELLAR_RPC_URL: &str =
    "https://soroban-testnet.stellar.org";
pub(super) const DEFAULT_INDEXER_MAX_BATCH_SIZE: usize =
    crate::constants::DEFAULT_INDEXER_MAX_BATCH_SIZE;
pub(super) const DEFAULT_WS_PING_INTERVAL_SECS: u64 = 30;
pub(super) const DEFAULT_WS_MAX_MISSED_PONGS: u32 = 3;
pub(super) const DEFAULT_WS_MAX_SUBSCRIBER_LAG: u64 = 100;
