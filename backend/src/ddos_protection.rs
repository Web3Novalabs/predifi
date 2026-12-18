//! Configurable per-IP and per-API-key sliding-window rate limiting and DDoS
//! protection backed by Redis (Issue #2301).
//!
//! Each client scope (`ip:<addr>` or `api_key:<key>`) is tracked with a
//! millisecond-precision sliding window stored in a Redis Sorted Set
//! (`ZREMRANGEBYSCORE` + `ZADD` + `ZCARD` + `PEXPIRE` inside an atomic
//! pipeline). Abusive IPs that repeatedly breach rate limits—or are explicitly
//! banned by operators—are stored in a Redis blocklist with TTL expiry.
//!
//! When Redis is unavailable (e.g., transient connection drop or unit tests
//! using [`RedisCache::disabled`]), the limiter seamlessly falls back to a
//! thread-safe local in-memory sliding window and blocklist so DDoS protection
//! remains active rather than failing completely open.
//!
//! Core entry points:
//! * [`check_rate_limit`] — evaluate blocklist status plus per-IP and
//!   per-API-key sliding-window quotas, automatically blocking repeat abusers.
//! * [`increment_request_counter`] — atomically prune expired timestamps and
//!   record a new request in the sliding window.
//! * [`block_abusive_ip`] — block an abusive IP address for a configured TTL
//!   duration with a recorded reason.

use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::redis_cache::{sanitize_key_component, RedisCache, CACHE_NAMESPACE};

/// Default per-IP rate limit: 60 requests per 60-second sliding window.
pub const DEFAULT_IP_MAX_REQUESTS: u64 = 60;
pub const DEFAULT_IP_WINDOW_SECS: u64 = 60;

/// Default per-API-key rate limit: 300 requests per 60-second sliding window.
pub const DEFAULT_API_KEY_MAX_REQUESTS: u64 = 300;
pub const DEFAULT_API_KEY_WINDOW_SECS: u64 = 60;

/// Default number of rate-limit violations within a single window before an IP
/// is automatically blocked.
pub const DEFAULT_ABUSE_VIOLATION_THRESHOLD: u64 = 10;

/// Default auto-block duration for abusive IPs (15 minutes).
pub const DEFAULT_BLOCK_DURATION_SECS: u64 = 900;

/// Maximum allowed manual or automatic IP block duration (7 days).
pub const MAX_BLOCK_DURATION_SECS: u64 = 86_400 * 7;

/// Scope under which a sliding-window counter is tracked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RateLimitScope {
    /// Client IP address.
    Ip(IpAddr),
    /// Public API key identifier.
    ApiKey(String),
    /// Rate-limit violation counter for an IP (used to trigger auto-blocking).
    Violation(IpAddr),
}

impl RateLimitScope {
    /// Build a sanitized, namespaced Redis key for this scope.
    pub fn redis_key(&self) -> String {
        match self {
            RateLimitScope::Ip(ip) => {
                format!(
                    "{CACHE_NAMESPACE}:rl:sw:ip:{}",
                    sanitize_key_component(&ip.to_string())
                )
            }
            RateLimitScope::ApiKey(key) => {
                format!(
                    "{CACHE_NAMESPACE}:rl:sw:apikey:{}",
                    sanitize_key_component(key)
                )
            }
            RateLimitScope::Violation(ip) => {
                format!(
                    "{CACHE_NAMESPACE}:rl:violations:ip:{}",
                    sanitize_key_component(&ip.to_string())
                )
            }
        }
    }
}

/// Sliding-window quota rule (`max_requests` allowed within `window_secs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlidingWindowRule {
    pub max_requests: u64,
    pub window_secs: u64,
}

impl SlidingWindowRule {
    /// Create a validated rule (clamping zero values to at least 1).
    pub fn new(max_requests: u64, window_secs: u64) -> Self {
        Self {
            max_requests: max_requests.max(1),
            window_secs: window_secs.max(1),
        }
    }
}

/// Runtime configuration for sliding-window rate limiting and DDoS protection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DdosProtectionConfig {
    /// Default rule applied per client IP address.
    pub default_ip_rule: SlidingWindowRule,
    /// Default rule applied per API key when no override matches.
    pub default_api_key_rule: SlidingWindowRule,
    /// Custom per-API-key rate-limit overrides (e.g. partner / enterprise tiers).
    pub per_api_key_overrides: HashMap<String, SlidingWindowRule>,
    /// Number of rate-limit breaches within the IP window that trigger an
    /// automatic IP block via [`block_abusive_ip`]. `0` disables auto-blocking.
    pub abuse_violation_threshold: u64,
    /// Duration (seconds) for automatic IP blocks.
    pub default_block_duration_secs: u64,
    /// IPs exempt from blocking (e.g. internal health-check probes).
    pub allowlisted_ips: Vec<IpAddr>,
}

impl Default for DdosProtectionConfig {
    fn default() -> Self {
        Self {
            default_ip_rule: SlidingWindowRule::new(
                DEFAULT_IP_MAX_REQUESTS,
                DEFAULT_IP_WINDOW_SECS,
            ),
            default_api_key_rule: SlidingWindowRule::new(
                DEFAULT_API_KEY_MAX_REQUESTS,
                DEFAULT_API_KEY_WINDOW_SECS,
            ),
            per_api_key_overrides: HashMap::new(),
            abuse_violation_threshold: DEFAULT_ABUSE_VIOLATION_THRESHOLD,
            default_block_duration_secs: DEFAULT_BLOCK_DURATION_SECS,
            allowlisted_ips: Vec::new(),
        }
    }
}

impl DdosProtectionConfig {
    /// Resolve the active rule for `api_key`, checking custom overrides first.
    pub fn rule_for_api_key(&self, api_key: &str) -> SlidingWindowRule {
        self.per_api_key_overrides
            .get(api_key)
            .copied()
            .unwrap_or(self.default_api_key_rule)
    }

    /// Returns true if `ip` is explicitly allowlisted.
    pub fn is_allowlisted(&self, ip: IpAddr) -> bool {
        self.allowlisted_ips.contains(&ip)
    }
}

/// Snapshot returned by [`increment_request_counter`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterSnapshot {
    /// Fully qualified counter key.
    pub key: String,
    /// Number of requests currently recorded inside the sliding window.
    pub count: u64,
    /// Sliding window duration in seconds.
    pub window_secs: u64,
    /// Timestamp (ms since Unix epoch) of this request.
    pub timestamp_ms: u64,
}

/// Persistent / cached record of a blocked IP address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpBlockRecord {
    pub ip: String,
    pub reason: String,
    pub blocked_at_unix: u64,
    pub expires_at_unix: u64,
    pub duration_secs: u64,
}

/// Outcome returned by [`check_rate_limit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateLimitDecision {
    /// Whether the request is permitted to proceed.
    pub allowed: bool,
    /// Active quota limit for the tightest evaluated scope.
    pub limit: u64,
    /// Remaining requests in the current sliding window.
    pub remaining: u64,
    /// Current request count in the sliding window.
    pub current_count: u64,
    /// Seconds until the current sliding window resets.
    pub reset_after_secs: u64,
    /// True when the client IP is actively blocked.
    pub blocked: bool,
    /// Human-readable reason if blocked or rejected.
    pub block_reason: Option<String>,
    /// Suggested `Retry-After` header value in seconds when rejected.
    pub retry_after_secs: Option<u64>,
}

impl RateLimitDecision {
    /// Build standard HTTP rate-limit response header pairs.
    pub fn response_headers(&self) -> Vec<(&'static str, String)> {
        let mut headers = vec![
            ("X-RateLimit-Limit", self.limit.to_string()),
            ("X-RateLimit-Remaining", self.remaining.to_string()),
            ("X-RateLimit-Reset", self.reset_after_secs.to_string()),
        ];
        if let Some(retry_after) = self.retry_after_secs {
            headers.push(("Retry-After", retry_after.to_string()));
        }
        headers
    }
}

#[derive(Default)]
struct InMemoryStore {
    /// Sliding-window timestamps (ms) per namespaced Redis key.
    windows: HashMap<String, VecDeque<u64>>,
    /// Active IP block records keyed by blocklist Redis key.
    blocks: HashMap<String, IpBlockRecord>,
}

/// Redis-backed sliding-window rate limiter with an in-memory fallback store.
#[derive(Clone)]
pub struct SlidingWindowRateLimiter {
    redis: RedisCache,
    config: Arc<DdosProtectionConfig>,
    fallback: Arc<Mutex<InMemoryStore>>,
    seq: Arc<AtomicU64>,
}

impl SlidingWindowRateLimiter {
    /// Create a limiter backed by `redis` and configured with `config`.
    pub fn new(redis: RedisCache, config: DdosProtectionConfig) -> Self {
        Self {
            redis,
            config: Arc::new(config),
            fallback: Arc::new(Mutex::new(InMemoryStore::default())),
            seq: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Create an in-memory limiter (no Redis connection) for local tests.
    pub fn in_memory(config: DdosProtectionConfig) -> Self {
        Self::new(RedisCache::disabled(), config)
    }

    /// Access the active [`DdosProtectionConfig`].
    pub fn config(&self) -> &DdosProtectionConfig {
        &self.config
    }

    fn next_member(&self, now_ms: u64) -> String {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        format!("{now_ms}:{n}")
    }

    fn block_redis_key(ip: IpAddr) -> String {
        format!(
            "{CACHE_NAMESPACE}:rl:block:ip:{}",
            sanitize_key_component(&ip.to_string())
        )
    }

    /// Look up whether `ip` is currently blocked at `now_unix_secs`.
    pub async fn get_active_block(&self, ip: IpAddr, now_unix_secs: u64) -> Option<IpBlockRecord> {
        let key = Self::block_redis_key(ip);

        if let Some(mut conn) = self.redis.connection_manager() {
            let res: Result<Option<String>, _> =
                redis::cmd("GET").arg(&key).query_async(&mut conn).await;
            match res {
                Ok(Some(raw)) => {
                    if let Ok(record) = serde_json::from_str::<IpBlockRecord>(&raw) {
                        if record.expires_at_unix > now_unix_secs {
                            return Some(record);
                        }
                    }
                }
                Ok(None) => return None,
                Err(err) => {
                    warn!("Redis GET failed for blocklist key {key}: {err}; using fallback store");
                }
            }
        }

        let mut store = self.fallback.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(record) = store.blocks.get(&key).cloned() {
            if record.expires_at_unix > now_unix_secs {
                return Some(record);
            }
            store.blocks.remove(&key);
        }
        None
    }

    /// Remove an active block on `ip` (e.g. operator manual unblock).
    pub async fn unblock_ip(&self, ip: IpAddr) -> bool {
        let key = Self::block_redis_key(ip);
        let mut removed = false;

        if let Some(mut conn) = self.redis.connection_manager() {
            let res: Result<u64, _> = redis::cmd("DEL").arg(&key).query_async(&mut conn).await;
            if let Ok(deleted) = res {
                removed |= deleted > 0;
            }
        }

        let mut store = self.fallback.lock().unwrap_or_else(|e| e.into_inner());
        removed |= store.blocks.remove(&key).is_some();
        removed
    }

    /// Read the current sliding-window count without incrementing it.
    async fn current_window_count(&self, key: &str, window_secs: u64, now_ms: u64) -> u64 {
        let window_ms = window_secs.saturating_mul(1_000);
        let window_start_ms = now_ms.saturating_sub(window_ms);

        if let Some(mut conn) = self.redis.connection_manager() {
            let mut pipe = redis::pipe();
            pipe.atomic();
            pipe.cmd("ZREMRANGEBYSCORE")
                .arg(key)
                .arg(0u64)
                .arg(window_start_ms)
                .ignore();
            pipe.cmd("ZCARD").arg(key);
            let res: Result<(u64,), _> = pipe.query_async(&mut conn).await;
            match res {
                Ok((count,)) => return count,
                Err(err) => {
                    warn!("Redis sliding-window read failed for {key}: {err}; using fallback");
                }
            }
        }

        let mut store = self.fallback.lock().unwrap_or_else(|e| e.into_inner());
        let deque = store.windows.entry(key.to_string()).or_default();
        while let Some(&oldest) = deque.front() {
            if oldest <= window_start_ms {
                deque.pop_front();
            } else {
                break;
            }
        }
        deque.len() as u64
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// Atomically prune expired timestamps and record a new request in the sliding
/// window counter for `scope`.
///
/// Uses a Redis Sorted Set (`ZREMRANGEBYSCORE` + `ZADD` + `ZCARD` + `PEXPIRE`)
/// in an atomic pipeline when Redis is connected, falling back to an in-memory
/// sliding window otherwise.
pub async fn increment_request_counter(
    limiter: &SlidingWindowRateLimiter,
    scope: &RateLimitScope,
    window_secs: u64,
    now_ms: u64,
) -> CounterSnapshot {
    let effective_window_secs = window_secs.max(1);
    let key = scope.redis_key();
    let window_ms = effective_window_secs.saturating_mul(1_000);
    let window_start_ms = now_ms.saturating_sub(window_ms);
    let ttl_ms = window_ms.saturating_add(1_000);

    if let Some(mut conn) = limiter.redis.connection_manager() {
        let member = limiter.next_member(now_ms);
        let mut pipe = redis::pipe();
        pipe.atomic();
        pipe.cmd("ZREMRANGEBYSCORE")
            .arg(&key)
            .arg(0u64)
            .arg(window_start_ms)
            .ignore();
        pipe.cmd("ZADD").arg(&key).arg(now_ms).arg(&member).ignore();
        pipe.cmd("ZCARD").arg(&key);
        pipe.cmd("PEXPIRE").arg(&key).arg(ttl_ms).ignore();

        let res: Result<(u64,), _> = pipe.query_async(&mut conn).await;
        match res {
            Ok((count,)) => {
                debug!(key = %key, count, window_secs = effective_window_secs, "incremented redis sliding window");
                return CounterSnapshot {
                    key,
                    count,
                    window_secs: effective_window_secs,
                    timestamp_ms: now_ms,
                };
            }
            Err(err) => {
                warn!("Redis sliding-window increment failed for {key}: {err}; using fallback");
            }
        }
    }

    let mut store = limiter.fallback.lock().unwrap_or_else(|e| e.into_inner());
    let deque = store.windows.entry(key.clone()).or_default();
    while let Some(&oldest) = deque.front() {
        if oldest <= window_start_ms {
            deque.pop_front();
        } else {
            break;
        }
    }
    deque.push_back(now_ms);
    let count = deque.len() as u64;

    CounterSnapshot {
        key,
        count,
        window_secs: effective_window_secs,
        timestamp_ms: now_ms,
    }
}

/// Block an abusive IP address for `duration_secs` with an audit `reason`.
///
/// Writes the [`IpBlockRecord`] into Redis with TTL expiry (and updates the
/// local fallback store). Returns `Err` if the IP is allowlisted or if
/// `duration_secs` is `0`.
pub async fn block_abusive_ip(
    limiter: &SlidingWindowRateLimiter,
    ip: IpAddr,
    duration_secs: u64,
    reason: &str,
) -> Result<IpBlockRecord, &'static str> {
    block_abusive_ip_at(limiter, ip, duration_secs, reason, now_unix_ms() / 1_000).await
}

/// Deterministic timestamp variant of [`block_abusive_ip`] for testing.
pub async fn block_abusive_ip_at(
    limiter: &SlidingWindowRateLimiter,
    ip: IpAddr,
    duration_secs: u64,
    reason: &str,
    now_unix_secs: u64,
) -> Result<IpBlockRecord, &'static str> {
    if limiter.config.is_allowlisted(ip) {
        return Err("cannot block allowlisted IP address");
    }
    if duration_secs == 0 {
        return Err("block duration must be greater than zero");
    }
    let trimmed_reason = reason.trim();
    if trimmed_reason.is_empty() {
        return Err("block reason must not be empty");
    }

    let capped_duration = duration_secs.min(MAX_BLOCK_DURATION_SECS);
    let record = IpBlockRecord {
        ip: ip.to_string(),
        reason: trimmed_reason.to_string(),
        blocked_at_unix: now_unix_secs,
        expires_at_unix: now_unix_secs.saturating_add(capped_duration),
        duration_secs: capped_duration,
    };

    let key = SlidingWindowRateLimiter::block_redis_key(ip);
    if let Some(mut conn) = limiter.redis.connection_manager() {
        if let Ok(payload) = serde_json::to_string(&record) {
            let res: Result<String, _> = redis::cmd("SET")
                .arg(&key)
                .arg(&payload)
                .arg("EX")
                .arg(capped_duration)
                .query_async(&mut conn)
                .await;
            if let Err(err) = res {
                warn!("Redis SET failed when blocking IP {ip}: {err}; recording in fallback store");
            }
        }
    }

    {
        let mut store = limiter.fallback.lock().unwrap_or_else(|e| e.into_inner());
        store.blocks.insert(key, record.clone());
    }

    warn!(
        ip = %record.ip,
        duration_secs = record.duration_secs,
        reason = %record.reason,
        "blocked abusive IP address"
    );

    Ok(record)
}

/// Evaluate per-IP and optional per-API-key sliding-window rate limits and
/// active IP blocks for an incoming public API request.
///
/// * If `ip` is currently blocked (and not allowlisted), immediately rejects
///   with `blocked: true` and `retry_after_secs`.
/// * Evaluates the per-IP sliding window and, when `api_key` is present, the
///   per-API-key sliding window (honoring per-key overrides).
/// * If either quota is exceeded, records a rate-limit violation for `ip`; once
///   violations reach `config.abuse_violation_threshold`, automatically invokes
///   [`block_abusive_ip`] to mitigate DDoS traffic.
pub async fn check_rate_limit(
    limiter: &SlidingWindowRateLimiter,
    ip: IpAddr,
    api_key: Option<&str>,
) -> RateLimitDecision {
    check_rate_limit_at(limiter, ip, api_key, now_unix_ms()).await
}

/// Deterministic timestamp variant of [`check_rate_limit`] for testing.
pub async fn check_rate_limit_at(
    limiter: &SlidingWindowRateLimiter,
    ip: IpAddr,
    api_key: Option<&str>,
    now_ms: u64,
) -> RateLimitDecision {
    let now_secs = now_ms / 1_000;

    // 1. Allowlisted IPs are never blocked; still subject to visibility unless exempt.
    if !limiter.config.is_allowlisted(ip) {
        if let Some(block) = limiter.get_active_block(ip, now_secs).await {
            let retry_after = block.expires_at_unix.saturating_sub(now_secs).max(1);
            return RateLimitDecision {
                allowed: false,
                limit: limiter.config.default_ip_rule.max_requests,
                remaining: 0,
                current_count: limiter.config.default_ip_rule.max_requests,
                reset_after_secs: retry_after,
                blocked: true,
                block_reason: Some(block.reason),
                retry_after_secs: Some(retry_after),
            };
        }
    }

    let ip_rule = limiter.config.default_ip_rule;
    let ip_scope = RateLimitScope::Ip(ip);

    // 2. Check current counts before incrementing so an exceeded API-key quota
    //    doesn't consume IP tokens (or vice versa) unexpectedly.
    let current_ip_count = limiter
        .current_window_count(&ip_scope.redis_key(), ip_rule.window_secs, now_ms)
        .await;

    let normalized_api_key = api_key.map(str::trim).filter(|k| !k.is_empty());
    let api_key_check = if let Some(key) = normalized_api_key {
        let rule = limiter.config.rule_for_api_key(key);
        let scope = RateLimitScope::ApiKey(key.to_string());
        let count = limiter
            .current_window_count(&scope.redis_key(), rule.window_secs, now_ms)
            .await;
        Some((scope, rule, count))
    } else {
        None
    };

    let ip_exceeded = current_ip_count >= ip_rule.max_requests;
    let api_key_exceeded = api_key_check
        .as_ref()
        .map(|(_, rule, count)| *count >= rule.max_requests)
        .unwrap_or(false);

    if ip_exceeded || api_key_exceeded {
        let (limit, count, window_secs, reason) = if api_key_exceeded {
            let (_, rule, c) = api_key_check.as_ref().unwrap();
            (
                rule.max_requests,
                *c,
                rule.window_secs,
                "API key rate limit exceeded",
            )
        } else {
            (
                ip_rule.max_requests,
                current_ip_count,
                ip_rule.window_secs,
                "IP rate limit exceeded",
            )
        };

        // Track repeated violations for automatic DDoS IP blocking.
        let mut auto_blocked = false;
        let mut block_reason = Some(reason.to_string());
        let mut retry_after_secs = window_secs;

        let threshold = limiter.config.abuse_violation_threshold;
        if threshold > 0 && !limiter.config.is_allowlisted(ip) {
            let violation_snap = increment_request_counter(
                limiter,
                &RateLimitScope::Violation(ip),
                ip_rule.window_secs,
                now_ms,
            )
            .await;

            if violation_snap.count >= threshold {
                if let Ok(record) = block_abusive_ip_at(
                    limiter,
                    ip,
                    limiter.config.default_block_duration_secs,
                    "automatic DDoS protection: repeated rate-limit violations",
                    now_secs,
                )
                .await
                {
                    auto_blocked = true;
                    block_reason = Some(record.reason);
                    retry_after_secs = record.duration_secs;
                }
            }
        }

        return RateLimitDecision {
            allowed: false,
            limit,
            remaining: 0,
            current_count: count,
            reset_after_secs: retry_after_secs,
            blocked: auto_blocked,
            block_reason,
            retry_after_secs: Some(retry_after_secs),
        };
    }

    // 3. Request is allowed: increment applicable sliding-window counters.
    let ip_snap = increment_request_counter(limiter, &ip_scope, ip_rule.window_secs, now_ms).await;
    let ip_remaining = ip_rule.max_requests.saturating_sub(ip_snap.count);

    if let Some((api_scope, api_rule, _)) = api_key_check {
        let api_snap =
            increment_request_counter(limiter, &api_scope, api_rule.window_secs, now_ms).await;
        let api_remaining = api_rule.max_requests.saturating_sub(api_snap.count);

        // Surface the tighter remaining quota in response headers.
        if api_remaining <= ip_remaining {
            return RateLimitDecision {
                allowed: true,
                limit: api_rule.max_requests,
                remaining: api_remaining,
                current_count: api_snap.count,
                reset_after_secs: api_rule.window_secs,
                blocked: false,
                block_reason: None,
                retry_after_secs: None,
            };
        }
    }

    RateLimitDecision {
        allowed: true,
        limit: ip_rule.max_requests,
        remaining: ip_remaining,
        current_count: ip_snap.count,
        reset_after_secs: ip_rule.window_secs,
        blocked: false,
        block_reason: None,
        retry_after_secs: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn test_ip(last_octet: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(198, 51, 100, last_octet))
    }

    #[tokio::test]
    async fn sliding_window_evicts_expired_requests_continuously() {
        let limiter = SlidingWindowRateLimiter::in_memory(DdosProtectionConfig {
            default_ip_rule: SlidingWindowRule::new(3, 10),
            abuse_violation_threshold: 0,
            ..Default::default()
        });
        let ip = test_ip(10);

        // Requests at t=1000ms, 4000ms, 7000ms fill the 10-second window.
        let d1 = check_rate_limit_at(&limiter, ip, None, 1_000).await;
        let d2 = check_rate_limit_at(&limiter, ip, None, 4_000).await;
        let d3 = check_rate_limit_at(&limiter, ip, None, 7_000).await;
        assert!(d1.allowed && d1.remaining == 2);
        assert!(d2.allowed && d2.remaining == 1);
        assert!(d3.allowed && d3.remaining == 0);

        // At t=9000ms all 3 timestamps are still within (t - 10s, t], so rejected.
        let rejected = check_rate_limit_at(&limiter, ip, None, 9_000).await;
        assert!(!rejected.allowed);
        assert!(!rejected.blocked);
        assert_eq!(rejected.retry_after_secs, Some(10));

        // At t=11500ms the first request (t=1000ms) has slid out of the 10s window,
        // freeing 1 slot while 4000ms and 7000ms remain active.
        let allowed_again = check_rate_limit_at(&limiter, ip, None, 11_500).await;
        assert!(allowed_again.allowed);
        assert_eq!(allowed_again.current_count, 3);
        assert_eq!(allowed_again.remaining, 0);
    }

    #[tokio::test]
    async fn enforces_per_api_key_limits_and_custom_overrides() {
        let mut cfg = DdosProtectionConfig {
            default_ip_rule: SlidingWindowRule::new(100, 60),
            default_api_key_rule: SlidingWindowRule::new(2, 60),
            abuse_violation_threshold: 0,
            ..Default::default()
        };
        cfg.per_api_key_overrides
            .insert("vip-key".to_string(), SlidingWindowRule::new(4, 60));

        let limiter = SlidingWindowRateLimiter::in_memory(cfg);
        let ip = test_ip(20);

        // Standard API key hits limit after 2 requests.
        assert!(
            check_rate_limit_at(&limiter, ip, Some("std-key"), 10_000)
                .await
                .allowed
        );
        assert!(
            check_rate_limit_at(&limiter, ip, Some("std-key"), 10_100)
                .await
                .allowed
        );
        let over = check_rate_limit_at(&limiter, ip, Some("std-key"), 10_200).await;
        assert!(!over.allowed);
        assert_eq!(over.limit, 2);

        // VIP API key gets its custom override of 4 requests from the same IP.
        for i in 0..4 {
            let d = check_rate_limit_at(&limiter, ip, Some("vip-key"), 10_300 + i * 10).await;
            assert!(d.allowed);
            assert_eq!(d.limit, 4);
        }
        let vip_over = check_rate_limit_at(&limiter, ip, Some("vip-key"), 10_400).await;
        assert!(!vip_over.allowed);
        assert_eq!(vip_over.limit, 4);
    }

    #[tokio::test]
    async fn block_abusive_ip_blocks_and_expires_cleanly() {
        let limiter = SlidingWindowRateLimiter::in_memory(DdosProtectionConfig::default());
        let ip = IpAddr::V6("2001:db8::42".parse::<Ipv6Addr>().unwrap());

        let record = block_abusive_ip_at(&limiter, ip, 300, "credential stuffing", 1_000)
            .await
            .expect("blocking non-allowlisted IP must succeed");
        assert_eq!(record.expires_at_unix, 1_300);

        // Blocked at t=1100s (remaining 200s).
        let blocked = check_rate_limit_at(&limiter, ip, None, 1_100_000).await;
        assert!(!blocked.allowed);
        assert!(blocked.blocked);
        assert_eq!(blocked.retry_after_secs, Some(200));
        assert_eq!(blocked.block_reason.as_deref(), Some("credential stuffing"));

        // Expired at t=1305s -> requests are allowed again.
        let unblocked = check_rate_limit_at(&limiter, ip, None, 1_305_000).await;
        assert!(unblocked.allowed);
        assert!(!unblocked.blocked);
    }

    #[tokio::test]
    async fn auto_blocks_ip_after_abuse_violation_threshold() {
        let limiter = SlidingWindowRateLimiter::in_memory(DdosProtectionConfig {
            default_ip_rule: SlidingWindowRule::new(2, 60),
            abuse_violation_threshold: 3,
            default_block_duration_secs: 600,
            ..Default::default()
        });
        let ip = test_ip(99);

        // First 2 requests succeed.
        assert!(check_rate_limit_at(&limiter, ip, None, 1_000).await.allowed);
        assert!(check_rate_limit_at(&limiter, ip, None, 1_100).await.allowed);

        // Next 2 violations are rejected but not yet blocked.
        let v1 = check_rate_limit_at(&limiter, ip, None, 1_200).await;
        let v2 = check_rate_limit_at(&limiter, ip, None, 1_300).await;
        assert!(!v1.allowed && !v1.blocked);
        assert!(!v2.allowed && !v2.blocked);

        // 3rd violation triggers automatic DDoS IP block.
        let v3 = check_rate_limit_at(&limiter, ip, None, 1_400).await;
        assert!(!v3.allowed && v3.blocked);
        assert_eq!(v3.retry_after_secs, Some(600));

        // Subsequent request even after the 60s window passes is still blocked until 600s elapses.
        let still_blocked = check_rate_limit_at(&limiter, ip, None, 120_000).await;
        assert!(!still_blocked.allowed && still_blocked.blocked);
    }

    #[tokio::test]
    async fn allowlisted_ip_cannot_be_blocked() {
        let ip = test_ip(1);
        let limiter = SlidingWindowRateLimiter::in_memory(DdosProtectionConfig {
            allowlisted_ips: vec![ip],
            ..Default::default()
        });

        assert!(block_abusive_ip_at(&limiter, ip, 60, "test", 1_000)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn increment_request_counter_sanitizes_redis_keys() {
        let limiter = SlidingWindowRateLimiter::in_memory(DdosProtectionConfig::default());
        let scope = RateLimitScope::ApiKey("evil:key\r\n*?".to_string());
        let snap = increment_request_counter(&limiter, &scope, 30, 5_000).await;
        assert_eq!(snap.count, 1);
        assert_eq!(snap.key, format!("{CACHE_NAMESPACE}:rl:sw:apikey:evilkey"));
    }
}
