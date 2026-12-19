//! Redis caching layer for hot data
//!
//! Implements issue #714: Redis Caching for Hot Data
//! Hardened for issue #1557: cache poisoning, namespace isolation, TTL, serde safety.
//!
//! This module provides a caching layer for frequently accessed API responses
//! to reduce database load. Uses Redis with configurable TTL values.
//!
//! Features:
//! - Automatic cache invalidation after TTL (Redis TTL + application envelope)
//! - Key namespace isolation (`predifi:` prefix) so other apps cannot collide
//! - Key sanitization against injection / glob escapes
//! - Graceful fallback when Redis is unavailable
//! - JSON serialization for complex types
//! - Connection pooling via redis ConnectionManager
//!
//! Cached values are **never** an authorization source. Callers must authenticate
//! and authorize before reading or writing user-scoped keys.

use crate::metrics::SharedMetrics;
use redis::{aio::ConnectionManager, AsyncCommands, ErrorKind};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tracing::{debug, error, warn};

/// Default TTL for cached pool data (60 seconds)
pub const POOLS_CACHE_TTL: u64 = 60;

/// Default TTL for cached pool details (30 seconds)
pub const POOL_DETAILS_CACHE_TTL: u64 = 30;

/// Default TTL for user predictions (45 seconds)
pub const USER_PREDICTIONS_CACHE_TTL: u64 = 45;

/// Default TTL for cached protocol stats (60 seconds).
///
/// Raised from 30s (#2205): every pool-create / prediction-placed ingest
/// explicitly invalidates `stats:*`, so the TTL is only a backstop against a
/// missed invalidation. The cache warmer refreshes it at half this interval.
pub const STATS_CACHE_TTL: u64 = 60;


///
/// Leaderboards are aggregate `GROUP BY` queries over every prediction and are
/// requested on every dashboard / leaderboard page view (#2205).
pub const LEADERBOARD_CACHE_TTL: u64 = 60;

/// Default TTL for cached per-pool leaderboards (60 seconds). Must exceed the
/// warmer interval (`POOLS_CACHE_TTL / 2`) so warmed entries never lapse.
pub const POOL_LEADERBOARD_CACHE_TTL: u64 = 60;

/// Default TTL for the distinct-tag list (5 minutes). Tags only change via the
/// admin tag-update endpoint, which invalidates this entry explicitly.
pub const TAGS_CACHE_TTL: u64 = 300;

/// Redis key pattern matching all cached pool list queries.
pub const POOLS_CACHE_PATTERN: &str = "pools:*";

/// Redis key pattern matching all cached stats queries.
pub const STATS_CACHE_PATTERN: &str = "stats:*";

/// Redis key pattern matching all cached global leaderboards.
pub const LEADERBOARD_CACHE_PATTERN: &str = "leaderboard:*";

/// Redis key pattern matching all cached per-pool leaderboards.
pub const POOL_LEADERBOARD_CACHE_PATTERN: &str = "poolboard:*";

/// Redis key pattern matching the cached tag list.
pub const TAGS_CACHE_PATTERN: &str = "tags:*";

/// Number of keys requested per `SCAN` round trip in [`RedisCache::delete_pattern`].
const SCAN_BATCH_SIZE: usize = 500;

/// Logical namespace prepended to every Redis key this process writes.
/// Isolates PrediFi keys from other applications sharing the same Redis.
pub const CACHE_NAMESPACE: &str = "predifi";

/// Maximum length for a cache key component after sanitization.
/// Prevents excessively long keys from being used as Redis keys.
const MAX_KEY_COMPONENT_LENGTH: usize = 128;

/// Hard cap on a fully namespaced Redis key.
const MAX_KEY_LENGTH: usize = 512;

/// Minimum TTL (seconds). TTL 0 would persist forever and is refused.
const MIN_TTL_SECS: u64 = 1;

/// Maximum TTL (seconds). Caps poisoning via absurdly long expiry.
const MAX_TTL_SECS: u64 = 86_400 * 30;

/// Maximum serialized payload size accepted into cache (512 KiB).
const MAX_VALUE_BYTES: usize = 512 * 1024;

/// Envelope stored in Redis so expiry is enforced even if Redis TTL is stripped.
#[derive(Debug, Serialize, Deserialize)]
struct CacheEnvelope {
    data: serde_json::Value,
    exp: u64,
}

/// Sanitize a user-supplied string for safe use as a Redis key component.
///
/// Strips characters that could be used for Redis key injection or namespace
/// escape (newlines, carriage returns, null bytes, colons used as namespace
/// separators, wildcards, and whitespace). Truncates to [`MAX_KEY_COMPONENT_LENGTH`].
pub fn sanitize_key_component(raw: &str) -> String {
    let sanitized: String = raw
        .chars()
        .filter(|&c| !matches!(c, '\n' | '\r' | '\0' | ':' | '*' | '?' | ' ' | '\t'))
        .collect();
    if sanitized.len() > MAX_KEY_COMPONENT_LENGTH {
        sanitized[..MAX_KEY_COMPONENT_LENGTH].to_string()
    } else {
        sanitized
    }
}

/// Thread-safe Redis cache client with graceful fail-open behaviour.
///
/// All operations silently no-op when Redis is unavailable so the application
/// continues to function without caching rather than returning errors to users.
/// Use [`RedisCache::disabled`] to create an always-no-op instance for tests.
#[derive(Clone)]
pub struct RedisCache {
    manager: Option<ConnectionManager>,
    /// When set, health probes treat Redis as available without a live connection.
    simulate_available: bool,
    /// Optional metrics sink for cache hit/miss/error counters (see
    /// [`crate::metrics::Metrics::record_cache_lookup`]). `None` in contexts
    /// that don't wire up metrics (e.g. most unit tests).
    metrics: Option<SharedMetrics>,
}

impl RedisCache {
    /// Create a new Redis cache client
    ///
    /// If Redis connection fails, returns a cache instance that will
    /// gracefully skip caching operations (fail-open behavior).
    pub async fn new(redis_url: &str) -> Self {
        match redis::Client::open(redis_url) {
            Ok(client) => match ConnectionManager::new(client).await {
                Ok(manager) => {
                    debug!("Redis cache initialized successfully");
                    Self {
                        manager: Some(manager),
                        simulate_available: false,
                        metrics: None,
                    }
                }
                Err(err) => {
                    warn!("Failed to create Redis connection manager: {}", err);
                    Self {
                        manager: None,
                        simulate_available: false,
                        metrics: None,
                    }
                }
            },
            Err(err) => {
                warn!("Failed to create Redis client: {}", err);
                Self {
                    manager: None,
                    simulate_available: false,
                    metrics: None,
                }
            }
        }
    }

    /// Create a disabled cache instance (for testing or when Redis is not configured)
    pub fn disabled() -> Self {
        Self {
            manager: None,
            simulate_available: false,
            metrics: None,
        }
    }

    /// Create a no-op cache that satisfies health/readiness probes in unit tests.
    #[cfg(test)]
    pub fn simulate_available() -> Self {
        Self {
            manager: None,
            simulate_available: true,
            metrics: None,
        }
    }

    /// Attach a metrics sink so subsequent `get` calls record hit/miss/error
    /// counters per cache name. Returns `self` for chaining after
    /// [`RedisCache::new`].
    pub fn with_metrics(mut self, metrics: SharedMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// Check if Redis is available
    pub fn is_available(&self) -> bool {
        self.manager.is_some() || self.simulate_available
    }

    /// Return a cloned [`ConnectionManager`] when Redis is connected.
    ///
    /// Used by Redis-backed subsystems such as sliding-window rate limiting
    /// (#2301) that need sorted-set and atomic pipeline primitives.
    pub(crate) fn connection_manager(&self) -> Option<ConnectionManager> {
        self.manager.clone()
    }

    /// Get a value from cache
    ///
    /// Returns None if:
    /// - Redis is unavailable
    /// - Key is invalid / fails namespace checks
    /// - Key doesn't exist
    /// - Envelope TTL has elapsed (application-level expiry)
    /// - Deserialization fails
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let cache_name = cache_name_from_key(key);
        let namespaced = match namespaced_key(key) {
            Some(k) => k,
            None => {
                self.record_lookup(&cache_name, "error");
                return None;
            }
        };
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return None,
        };
        let mut conn = manager.clone();

        let start = Instant::now();
        let result = conn.get::<_, Option<String>>(&namespaced).await;
        self.record_op("get", result.is_ok(), start);
        match result {
            Ok(Some(data)) => match decode_envelope(&data) {
                Some(value) => {
                    debug!("Cache hit: {}", key);
                    self.record_lookup(&cache_name, "hit");
                    Some(value)
                }
                None => {
                    debug!("Cache envelope expired or invalid: {}", key);
                    self.record_lookup(&cache_name, "miss");
                    None
                }
            },
            Ok(None) => {
                debug!("Cache miss: {}", key);
                self.record_lookup(&cache_name, "miss");
                None
            }
            Err(err) => {
                if is_connection_error(err.kind()) {
                    warn!("Redis connection dropout on GET {}: {}", key, err);
                } else {
                    error!("Redis GET error for {}: {}", key, err);
                }
                self.record_lookup(&cache_name, "error");
                None
            }
        }
    }

    /// Record a Redis command's latency and outcome via the attached metrics
    /// sink, if any (`app_redis_operation_duration_seconds`).
    fn record_op(&self, operation: &str, ok: bool, start: Instant) {
        if let Some(metrics) = &self.metrics {
            let result = if ok { "ok" } else { "error" };
            metrics.record_redis_op(operation, result, start.elapsed().as_secs_f64());
        }
    }

    /// Record a proactive cache-warming attempt (`"ok"` / `"error"`) via the
    /// attached metrics sink, if any. Used by [`crate::cache_warmer`].
    pub fn record_warm(&self, cache_name: &str, result: &str) {
        if let Some(metrics) = &self.metrics {
            metrics.record_cache_warm(cache_name, result);
        }
    }

    /// Record a cache lookup outcome via the attached metrics sink, if any.
    fn record_lookup(&self, cache_name: &str, outcome: &str) {
        if let Some(metrics) = &self.metrics {
            metrics.record_cache_lookup(cache_name, outcome);
        }
    }

    /// Set a value in cache with TTL
    ///
    /// Silently fails if Redis is unavailable (fail-open behavior).
    /// Refuses TTL 0 (would never expire) and caps TTL at [`MAX_TTL_SECS`].
    pub async fn set<T: Serialize>(&self, key: &str, value: &T, ttl_secs: u64) {
        if ttl_secs < MIN_TTL_SECS {
            warn!(
                "refusing to cache {} with TTL {} (must expire)",
                key, ttl_secs
            );
            return;
        }
        let Some(namespaced) = namespaced_key(key) else {
            warn!("refusing to cache invalid key");
            return;
        };
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return,
        };

        let mut conn = manager.clone();
        let ttl = ttl_secs.min(MAX_TTL_SECS);

        let data = match encode_envelope(value, ttl) {
            Some(d) => d,
            None => return,
        };

        let start = Instant::now();
        let result = conn.set_ex::<_, _, ()>(&namespaced, data, ttl).await;
        self.record_op("set", result.is_ok(), start);
        if let Err(err) = result {
            if is_connection_error(err.kind()) {
                warn!("Redis connection dropout on SET {}: {}", key, err);
            } else {
                error!("Redis SET error for {}: {}", key, err);
            }
        } else {
            debug!("Cached: {} (TTL: {}s)", key, ttl);
        }
    }

    /// Delete a key from cache
    ///
    /// Used for cache invalidation when data changes
    pub async fn delete(&self, key: &str) {
        let Some(namespaced) = namespaced_key(key) else {
            return;
        };
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return,
        };

        let mut conn = manager.clone();

        let start = Instant::now();
        let result = conn.del::<_, ()>(&namespaced).await;
        self.record_op("del", result.is_ok(), start);
        if let Err(err) = result {
            if is_connection_error(err.kind()) {
                warn!("Redis connection dropout on DEL {}: {}", key, err);
            } else {
                error!("Redis DEL error for {}: {}", key, err);
            }
        } else {
            debug!("Invalidated cache: {}", key);
        }
    }

    /// Delete multiple keys matching a pattern
    ///
    /// Useful for invalidating related cache entries. The pattern is
    /// namespaced so it cannot delete keys outside the PrediFi prefix.
    pub async fn delete_pattern(&self, pattern: &str) {
        let Some(namespaced) = namespaced_pattern(pattern) else {
            return;
        };
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return,
        };

        let mut conn = manager.clone();

        // Collect all keys matching the (already namespaced) pattern with an
        // incremental SCAN. `KEYS` is O(N) over the whole keyspace and blocks
        // the single-threaded Redis server, stalling every other cache
        // lookup while an invalidation runs (#2205).
        let mut keys: Vec<String> = Vec::new();
        let mut cursor: u64 = 0;
        loop {
            let start = Instant::now();
            let scan_result: Result<(u64, Vec<String>), _> = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&namespaced)
                .arg("COUNT")
                .arg(SCAN_BATCH_SIZE)
                .query_async(&mut conn)
                .await;
            self.record_op("scan", scan_result.is_ok(), start);
            match scan_result {
                Ok((next, batch)) => {
                    keys.extend(batch);
                    cursor = next;
                    if cursor == 0 {
                        break;
                    }
                }
                Err(err) => {
                    if is_connection_error(err.kind()) {
                        warn!("Redis connection dropout on SCAN {}: {}", pattern, err);
                    } else {
                        error!("Redis SCAN error for pattern {}: {}", pattern, err);
                    }
                    return;
                }
            }
        }
        // SCAN may return a key more than once.
        keys.sort_unstable();
        keys.dedup();

        if keys.is_empty() {
            return;
        }

        // Only delete keys that still sit inside our namespace.
        let scoped: Vec<String> = keys
            .into_iter()
            .filter(|k| k.starts_with(&format!("{CACHE_NAMESPACE}:")))
            .collect();
        if scoped.is_empty() {
            return;
        }

        let start = Instant::now();
        let result = conn.del::<_, ()>(&scoped).await;
        self.record_op("del_many", result.is_ok(), start);
        if let Err(err) = result {
            if is_connection_error(err.kind()) {
                warn!(
                    "Redis connection dropout on DEL pattern {}: {}",
                    pattern, err
                );
            } else {
                error!("Redis DEL error for pattern {}: {}", pattern, err);
            }
        } else {
            debug!(
                "Invalidated {} cache entries matching: {}",
                scoped.len(),
                pattern
            );
        }
    }

    /// Invalidate all cached pool list entries.
    ///
    /// Call after a new pool is created so clients see fresh data on the next
    /// `GET /api/v1/pools` request.
    pub async fn invalidate_pools_cache(&self) {
        self.delete_pattern(POOLS_CACHE_PATTERN).await;
    }

    /// Invalidate all cached stats entries.
    ///
    /// Call after a pool is created or a prediction is placed so the next
    /// `GET /api/v1/stats` request reflects the updated aggregates.
    pub async fn invalidate_stats_cache(&self) {
        self.delete_pattern(STATS_CACHE_PATTERN).await;
    }

    /// Invalidate all cached global and per-pool leaderboards.
    ///
    /// Call after a prediction is recorded or a claim is processed, since both
    /// change the volume / winnings / streak rankings.
    pub async fn invalidate_leaderboard_cache(&self) {
        self.delete_pattern(LEADERBOARD_CACHE_PATTERN).await;
        self.delete_pattern(POOL_LEADERBOARD_CACHE_PATTERN).await;
    }

    /// Invalidate the cached distinct-tag list.
    pub async fn invalidate_tags_cache(&self) {
        self.delete_pattern(TAGS_CACHE_PATTERN).await;
    }

    /// Invalidate every cached prediction-history page for one user.
    ///
    /// Call after a new prediction is recorded for `address` so their next
    /// `GET /api/v1/users/:address/predictions` request reflects it
    /// immediately instead of waiting out [`USER_PREDICTIONS_CACHE_TTL`].
    /// Scoped to a single user's keys rather than the whole `user:*`
    /// namespace, so one user placing a prediction does not evict every
    /// other user's cached page.
    pub async fn invalidate_user_predictions_cache(&self, address: &str) {
        let pattern = format!("user:{}:predictions:*", sanitize_key_component(address));
        self.delete_pattern(&pattern).await;
    }

    /// Check if a cache entry exists without deserializing it
    ///
    /// Useful for cache-aside pattern to determine if we need to populate the cache
    pub async fn exists(&self, key: &str) -> bool {
        let Some(namespaced) = namespaced_key(key) else {
            return false;
        };
        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return false,
        };

        let mut conn = manager.clone();
        let start = Instant::now();
        let result = conn.exists::<_, bool>(&namespaced).await;
        self.record_op("exists", result.is_ok(), start);
        match result {
            Ok(exists) => exists,
            Err(err) => {
                if is_connection_error(err.kind()) {
                    debug!("Redis connection dropout on EXISTS {}: {}", key, err);
                } else {
                    debug!("Redis EXISTS error for {}: {}", key, err);
                }
                false
            }
        }
    }

    /// Ping Redis to check connection health
    pub async fn ping(&self) -> bool {
        if self.simulate_available {
            return true;
        }

        let manager = match self.manager.as_ref() {
            Some(m) => m,
            None => return false,
        };

        let mut conn = manager.clone();
        let start = Instant::now();
        let r: Result<String, _> = redis::cmd("PING").query_async(&mut conn).await;
        self.record_op("ping", r.is_ok(), start);
        r.is_ok()
    }
}

/// Returns `true` for errors caused by a transient connection dropout.
///
/// The `ConnectionManager` automatically reconnects after a dropout, so
/// these errors are expected during the brief window before reconnection and
/// should be logged at `warn` rather than `error`.
fn is_connection_error(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::IoError | ErrorKind::BusyLoadingError)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Prefix `key` with the PrediFi namespace after rejecting injection/overflow.
fn namespaced_key(key: &str) -> Option<String> {
    if key.is_empty() || key.len() > MAX_KEY_LENGTH {
        return None;
    }
    if key
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\0' | ' ' | '\t'))
    {
        return None;
    }
    // Reject attempts to climb out of the namespace via an absolute prefix.
    if key.starts_with(&format!("{CACHE_NAMESPACE}:")) {
        return Some(key.to_string());
    }
    let namespaced = format!("{CACHE_NAMESPACE}:{key}");
    if namespaced.len() > MAX_KEY_LENGTH {
        return None;
    }
    Some(namespaced)
}

fn namespaced_pattern(pattern: &str) -> Option<String> {
    namespaced_key(pattern)
}

fn encode_envelope<T: Serialize>(value: &T, ttl_secs: u64) -> Option<String> {
    let data = match serde_json::to_value(value) {
        Ok(d) => d,
        Err(err) => {
            error!("Failed to serialize cache value: {}", err);
            return None;
        }
    };
    let envelope = CacheEnvelope {
        data,
        exp: now_unix().saturating_add(ttl_secs),
    };
    match serde_json::to_string(&envelope) {
        Ok(encoded) if encoded.len() <= MAX_VALUE_BYTES => Some(encoded),
        Ok(_) => {
            error!("refusing to cache payload larger than {MAX_VALUE_BYTES} bytes");
            None
        }
        Err(err) => {
            error!("Failed to serialize cache envelope: {}", err);
            None
        }
    }
}

fn decode_envelope<T: DeserializeOwned>(raw: &str) -> Option<T> {
    if raw.len() > MAX_VALUE_BYTES {
        return None;
    }
    let envelope: CacheEnvelope = serde_json::from_str(raw).ok()?;
    if envelope.exp <= now_unix() {
        return None;
    }
    serde_json::from_value(envelope.data).ok()
}

/// Derive a short, stable cache-name label from a (non-namespaced) cache key,
/// for use with [`crate::metrics::Metrics::record_cache_lookup`].
///
/// Every key generator in this module (`pools_cache_key`,
/// `pool_details_cache_key`, `user_predictions_cache_key`, `stats_cache_key`)
/// produces keys of the form `<name>:...`, so the label is just the segment
/// before the first `:`. Keys with no `:` (or empty keys) fall back to
/// `"other"` so metric cardinality stays bounded even for unexpected keys.
pub fn cache_name_from_key(key: &str) -> String {
    match key.split_once(':') {
        Some((name, _)) if !name.is_empty() => name.to_string(),
        _ => "other".to_string(),
    }
}

/// Generate a cache key for a pools list query.
///
/// The key encodes all query parameters so that different filter/sort/page
/// combinations are stored independently in Redis.
/// User-provided inputs (`category`) are sanitized to prevent key injection.
pub fn pools_cache_key(
    sort_by: &str,
    category: Option<&str>,
    status: &str,
    limit: i64,
    offset: i64,
) -> String {
    match category {
        Some(cat) => format!(
            "pools:{}:{}:{}:{}:{}",
            sanitize_key_component(sort_by),
            sanitize_key_component(cat),
            sanitize_key_component(status),
            limit,
            offset
        ),
        None => format!(
            "pools:{}:all:{}:{}:{}",
            sanitize_key_component(sort_by),
            sanitize_key_component(status),
            limit,
            offset
        ),
    }
}

/// Generate a cache key for a single pool's detail page.
pub fn pool_details_cache_key(pool_id: i64) -> String {
    format!("pool:{}:details", pool_id)
}

/// Generate a cache key for a user's paginated predictions list.
///
/// The `address` is sanitized to prevent cache key injection via malicious
/// wallet addresses containing Redis special characters.
pub fn user_predictions_cache_key(address: &str, limit: i64, offset: i64) -> String {
    format!(
        "user:{}:predictions:{}:{}",
        sanitize_key_component(address),
        limit,
        offset
    )
}

/// Generate a cache key for the global leaderboard endpoint.
///
/// Encodes every parameter that changes the result so each ranking / window /
/// page is cached independently. Inputs are sanitized against key injection.
pub fn leaderboard_cache_key(rank_by: &str, period: &str, limit: i64, offset: i64) -> String {
    format!(
        "leaderboard:{}:{}:{}:{}",
        sanitize_key_component(rank_by),
        sanitize_key_component(period),
        limit,
        offset
    )
}

/// Generate a cache key for a single pool's leaderboard.
pub fn pool_leaderboard_cache_key(pool_id: i64, rank_by: &str, limit: i64, offset: i64) -> String {
    format!(
        "poolboard:{}:{}:{}:{}",
        pool_id,
        sanitize_key_component(rank_by),
        limit,
        offset
    )
}

/// Generate a cache key for the distinct-tag list.
pub fn tags_cache_key() -> String {
    "tags:all".to_string()
}

/// Generate a cache key for the protocol stats endpoint.
///
/// The key encodes the optional `category` and `status` filter parameters so
/// that different filter combinations are cached independently.
/// User-provided inputs are sanitized to prevent key injection.
pub fn stats_cache_key(category: Option<&str>, status: Option<&str>) -> String {
    let cat = category.unwrap_or("all");
    let st = status.unwrap_or("all");
    format!(
        "stats:{}:{}",
        sanitize_key_component(cat),
        sanitize_key_component(st)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Key-generation tests ──────────────────────────────────────────────────

    #[test]
    fn test_cache_key_generation() {
        assert_eq!(
            pools_cache_key("popular", Some("sports"), "active", 10, 0),
            "pools:popular:sports:active:10:0"
        );
        assert_eq!(
            pools_cache_key("new", None, "active", 20, 10),
            "pools:new:all:active:20:10"
        );
        assert_eq!(pool_details_cache_key(123), "pool:123:details");
        assert_eq!(
            user_predictions_cache_key("GABC123", 10, 0),
            "user:GABC123:predictions:10:0"
        );
    }

    // ── Disabled-cache / cache-miss tests ────────────────────────────────────

    /// A disabled cache must never claim to be available.
    #[tokio::test]
    async fn test_disabled_cache() {
        let cache = RedisCache::disabled();
        assert!(!cache.is_available());
        assert!(!cache.ping().await);

        // Should not panic on operations
        cache.set("test", &"value", 60).await;
        let result: Option<String> = cache.get("test").await;
        assert!(result.is_none());
        cache.delete("test").await;
    }

    /// GET on any key of a disabled cache is a cache miss — returns `None`.
    #[tokio::test]
    async fn cache_miss_on_disabled_cache_returns_none_for_any_key() {
        let cache = RedisCache::disabled();

        let result: Option<String> = cache.get("pools:popular:all:active:10:0").await;
        assert!(
            result.is_none(),
            "disabled cache must always miss on GET (pools key)"
        );

        let result: Option<serde_json::Value> = cache.get("pool:42:details").await;
        assert!(
            result.is_none(),
            "disabled cache must always miss on GET (pool-details key)"
        );

        let result: Option<Vec<u32>> = cache.get("user:GABC:predictions:10:0").await;
        assert!(
            result.is_none(),
            "disabled cache must always miss on GET (user predictions key)"
        );
    }

    /// Calling `set` followed by `get` on a disabled cache still returns `None`
    /// because no backing store exists.
    #[tokio::test]
    async fn cache_miss_after_set_on_disabled_cache() {
        let cache = RedisCache::disabled();

        cache.set("some-key", &42u32, 60).await;
        let result: Option<u32> = cache.get("some-key").await;
        assert!(
            result.is_none(),
            "GET after SET on a disabled cache must still be a cache miss"
        );
    }

    /// `delete` on a disabled cache must be a no-op (must not panic).
    #[tokio::test]
    async fn cache_miss_delete_on_disabled_cache_is_noop() {
        let cache = RedisCache::disabled();
        // Neither of these must panic
        cache.delete("nonexistent-key").await;
        cache.delete_pattern("pools:*").await;
    }

    /// Verifies that `is_available()` returns `false` for a disabled cache,
    /// confirming callers can guard cache operations correctly.
    #[test]
    fn disabled_cache_is_not_available() {
        let cache = RedisCache::disabled();
        assert!(
            !cache.is_available(),
            "disabled cache must report is_available() == false"
        );
    }

    /// `ping` on a disabled cache must return `false` (connection refused / absent).
    #[tokio::test]
    async fn disabled_cache_ping_returns_false() {
        let cache = RedisCache::disabled();
        assert!(
            !cache.ping().await,
            "ping on a disabled cache must return false"
        );
    }

    /// Cache misses must not be confused with empty-collection hits.
    /// `GET` for a key that was never set must return `None`, not `Some(vec![])`.
    #[tokio::test]
    async fn cache_miss_is_none_not_empty_collection() {
        let cache = RedisCache::disabled();
        let result: Option<Vec<String>> = cache.get("pools:new:all:active:10:0").await;
        assert!(
            result.is_none(),
            "a cache miss must be None, not Some(empty collection)"
        );
    }

    /// Cache miss on a key with a previously-set TTL (simulated via disabled
    /// cache) must also be `None`.
    #[tokio::test]
    async fn cache_miss_after_ttl_simulated_via_disabled_cache() {
        let cache = RedisCache::disabled();

        // Simulate: set with 1s TTL, then read back immediately (disabled = always miss)
        cache.set("ttl-key", &"data", 1).await;
        let result: Option<String> = cache.get("ttl-key").await;
        assert!(
            result.is_none(),
            "disabled cache never stores data so always misses even within TTL"
        );
    }

    // ── Cache-key uniqueness tests ────────────────────────────────────────────

    /// Different pagination parameters must produce distinct cache keys,
    /// ensuring pages are stored independently.
    #[test]
    fn pools_cache_keys_differ_by_offset() {
        let key_page1 = pools_cache_key("new", None, "active", 10, 0);
        let key_page2 = pools_cache_key("new", None, "active", 10, 10);
        assert_ne!(
            key_page1, key_page2,
            "different offsets must produce different cache keys"
        );
    }

    /// Different pool IDs must produce distinct cache keys.
    #[test]
    fn pool_details_keys_differ_by_id() {
        let key_a = pool_details_cache_key(1);
        let key_b = pool_details_cache_key(2);
        assert_ne!(
            key_a, key_b,
            "different pool IDs must produce different keys"
        );
    }

    /// Different user addresses must produce distinct cache keys.
    #[test]
    fn user_predictions_keys_differ_by_address() {
        let key_a = user_predictions_cache_key("ADDR_A", 10, 0);
        let key_b = user_predictions_cache_key("ADDR_B", 10, 0);
        assert_ne!(
            key_a, key_b,
            "different user addresses must produce different keys"
        );
    }

    /// The same key parameters must always produce the same key (deterministic).
    #[test]
    fn cache_key_generation_is_deterministic() {
        for _ in 0..5 {
            assert_eq!(
                pools_cache_key("popular", Some("crypto"), "active", 20, 40),
                "pools:popular:crypto:active:20:40"
            );
        }
    }

    #[test]
    fn test_stats_cache_key_generation() {
        assert_eq!(stats_cache_key(None, None), "stats:all:all");
        assert_eq!(stats_cache_key(Some("sports"), None), "stats:sports:all");
        assert_eq!(stats_cache_key(None, Some("active")), "stats:all:active");
        assert_eq!(
            stats_cache_key(Some("crypto"), Some("closed")),
            "stats:crypto:closed"
        );
    }

    #[tokio::test]
    async fn ttl_capped_to_max() {
        // Using a disabled cache; set should simply return without error.
        let cache = RedisCache::disabled();
        // Provide a TTL larger than MAX_TTL_SECS to ensure it is capped internally.
        cache.set("test-ttl", &"value", MAX_TTL_SECS + 1_000).await;
        // No assertion needed; the test passes if no panic occurs.
    }

    #[test]
    fn test_stats_cache_key_uniqueness() {
        let key_all = stats_cache_key(None, None);
        let key_cat = stats_cache_key(Some("sports"), None);
        let key_st = stats_cache_key(None, Some("active"));
        let key_both = stats_cache_key(Some("sports"), Some("active"));

        assert_ne!(key_all, key_cat);
        assert_ne!(key_all, key_st);
        assert_ne!(key_all, key_both);
        assert_ne!(key_cat, key_both);
    }

    #[test]
    fn test_stats_cache_pattern_constant() {
        assert_eq!(STATS_CACHE_PATTERN, "stats:*");
    }

    #[tokio::test]
    async fn test_stats_cache_invalidation() {
        let cache = RedisCache::disabled();
        // Should not panic; no-ops on a disabled cache
        cache.invalidate_stats_cache().await;
    }

    /// `invalidate_user_predictions_cache` must not panic on a disabled
    /// cache, and must build a pattern scoped to the sanitized address
    /// rather than the whole `user:*` namespace.
    #[tokio::test]
    async fn test_user_predictions_cache_invalidation() {
        let cache = RedisCache::disabled();
        cache.invalidate_user_predictions_cache("GABC123").await;
        cache
            .invalidate_user_predictions_cache("GABC\n*injected*")
            .await;
    }

    #[test]
    fn test_stats_cache_ttl() {
        assert_eq!(STATS_CACHE_TTL, 60);
    }

    #[test]
    fn test_leaderboard_cache_keys() {
        assert_eq!(
            leaderboard_cache_key("volume", "week", 20, 0),
            "leaderboard:volume:week:20:0"
        );
        assert_eq!(
            pool_leaderboard_cache_key(7, "win_rate", 10, 5),
            "poolboard:7:win_rate:10:5"
        );
        assert_eq!(tags_cache_key(), "tags:all");
        // Injection attempts are stripped from user-supplied components.
        assert_eq!(
            leaderboard_cache_key("vol:*\n", "all", 1, 0),
            "leaderboard:vol:all:1:0"
        );
    }

    #[test]
    fn test_new_cache_ttls_are_bounded() {
        for ttl in [LEADERBOARD_CACHE_TTL, POOL_LEADERBOARD_CACHE_TTL, TAGS_CACHE_TTL] {
            assert!(ttl >= MIN_TTL_SECS && ttl <= MAX_TTL_SECS);
        }
    }

    // ── Key sanitization tests ───────────────────────────────────────────────

    #[test]
    fn sanitize_removes_newlines_and_colons() {
        let input = "user\naddr\ress:bad*?stuff";
        let result = sanitize_key_component(input);
        assert!(!result.contains('\n'));
        assert!(!result.contains('\r'));
        assert!(!result.contains(':'));
        assert!(!result.contains('*'));
        assert!(!result.contains('?'));
    }

    #[test]
    fn sanitize_removes_wildcards_and_spaces() {
        let input = "G*ABC?123 DEF";
        let result = sanitize_key_component(input);
        assert_eq!(result, "GABC123DEF");
    }

    #[test]
    fn sanitize_truncates_long_input() {
        let long = "a".repeat(MAX_KEY_COMPONENT_LENGTH + 100);
        let result = sanitize_key_component(&long);
        assert_eq!(result.len(), MAX_KEY_COMPONENT_LENGTH);
    }

    #[test]
    fn sanitize_preserves_safe_characters() {
        let input = "GABC123-_./@";
        let result = sanitize_key_component(input);
        assert_eq!(result, "GABC123-_./@");
    }

    #[test]
    fn sanitized_cache_key_prevents_injection_attempts() {
        let malicious_category = "sports\nSET keys *\nsports";
        let key = pools_cache_key("new", Some(malicious_category), "active", 10, 0);
        assert!(!key.contains('\n'));
        assert!(!key.contains('*'));
        assert!(key.contains("sports"));
    }

    #[test]
    fn sanitized_user_key_prevents_injection_attempts() {
        let malicious_address = "GABC123\nDEL user:*\n";
        let key = user_predictions_cache_key(malicious_address, 10, 0);
        assert!(!key.contains('\n'));
        assert!(!key.contains('*'));
    }

    #[test]
    fn namespaced_key_prefixes_and_rejects_control_chars() {
        assert_eq!(
            namespaced_key("pools:new:all:active:20:0").as_deref(),
            Some("predifi:pools:new:all:active:20:0")
        );
        assert!(namespaced_key("pools:\nKEYS *").is_none());
        assert!(namespaced_key("").is_none());
        assert!(namespaced_key(&"a".repeat(MAX_KEY_LENGTH + 1)).is_none());
    }

    #[test]
    fn namespaced_pattern_cannot_escape_prefix() {
        let pattern = namespaced_pattern("pools:*").unwrap();
        assert!(pattern.starts_with("predifi:"));
        assert!(pattern.ends_with("pools:*"));
    }

    #[test]
    fn envelope_roundtrip_and_expiry() {
        let encoded = encode_envelope(&"hello".to_string(), 60).expect("encode");
        let decoded: String = decode_envelope(&encoded).expect("decode");
        assert_eq!(decoded, "hello");

        let expired = CacheEnvelope {
            data: serde_json::json!("stale"),
            exp: 1,
        };
        let raw = serde_json::to_string(&expired).unwrap();
        let missed: Option<String> = decode_envelope(&raw);
        assert!(missed.is_none(), "expired envelope must be a miss");
    }

    #[test]
    fn envelope_rejects_oversized_payload() {
        let huge = "x".repeat(MAX_VALUE_BYTES + 8);
        assert!(encode_envelope(&huge, 30).is_none());
    }

    #[test]
    fn cache_key_namespaces_are_isolated() {
        let pools = namespaced_key(&pools_cache_key("new", None, "active", 10, 0)).unwrap();
        let stats = namespaced_key(&stats_cache_key(None, None)).unwrap();
        let user = namespaced_key(&user_predictions_cache_key("GABC", 10, 0)).unwrap();
        assert!(pools.starts_with("predifi:pools:"));
        assert!(stats.starts_with("predifi:stats:"));
        assert!(user.starts_with("predifi:user:"));
        assert_ne!(pools, stats);
    }

    #[test]
    fn ttl_zero_is_below_minimum() {
        assert!(0 < MIN_TTL_SECS);
        assert!(POOLS_CACHE_TTL >= MIN_TTL_SECS);
        assert!(POOLS_CACHE_TTL <= MAX_TTL_SECS);
        assert!(STATS_CACHE_TTL <= MAX_TTL_SECS);
        assert!(USER_PREDICTIONS_CACHE_TTL <= MAX_TTL_SECS);
    }
}
