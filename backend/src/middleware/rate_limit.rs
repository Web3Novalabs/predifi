use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Configuration for trusted reverse proxies.
/// Only when a request arrives from one of these addresses will forwarding
/// headers (X-Forwarded-For / X-Real-IP) be honored for client identity.
#[derive(Clone, Debug, Default)]
pub struct TrustedProxyConfig {
    trusted_proxies: Vec<IpAddr>,
}

impl TrustedProxyConfig {
    pub fn new(trusted_proxies: Vec<IpAddr>) -> Self {
        Self { trusted_proxies }
    }

    pub fn is_trusted(&self, addr: IpAddr) -> bool {
        self.trusted_proxies.contains(&addr)
    }
}

/// Extract the effective client IP for rate limiting.
///
/// Security: client-supplied headers are NEVER trusted unless the immediate
/// peer is a configured trusted proxy. When trusted, we take the *right-most*
/// untrusted address from X-Forwarded-For (the address appended by our own
/// proxy), preventing clients from spoofing arbitrary left-most values.
/// X-Real-IP is only used as a fallback when X-Forwarded-For is absent.
pub fn extract_client_ip(
    peer: SocketAddr,
    forwarded_for: Option<&str>,
    real_ip: Option<&str>,
    proxies: &TrustedProxyConfig,
) -> IpAddr {
    let peer_ip = peer.ip();
    if !proxies.is_trusted(peer_ip) {
        return peer_ip;
    }

    if let Some(xff) = forwarded_for {
        // Walk from right to left, skipping trusted proxies, and return the
        // first untrusted address. This is the address our proxy observed.
        for part in xff.rsplit(',').map(|s| s.trim()) {
            if let Ok(ip) = part.parse::<IpAddr>() {
                if !proxies.is_trusted(ip) {
                    return ip;
                }
            }
        }
    }

    if let Some(real) = real_ip {
        if let Ok(ip) = real.trim().parse::<IpAddr>() {
            if !proxies.is_trusted(ip) {
                return ip;
            }
        }
    }

    peer_ip
}

/// Simple fixed-window rate limiter keyed by client identity.
#[derive(Clone)]
pub struct RateLimiter {
    inner: Arc<Mutex<HashMap<String, Window>>>,
    max_requests: u32,
    window: Duration,
}

#[derive(Clone, Copy)]
struct Window {
    start: Instant,
    count: u32,
}

impl RateLimiter {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            max_requests,
            window,
        }
    }

    /// Returns true if the request is allowed, false if rate limited.
    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = self.inner.lock().unwrap();
        let entry = map.entry(key.to_string()).or_insert(Window {
            start: now,
            count: 0,
        });

        if now.duration_since(entry.start) >= self.window {
            entry.start = now;
            entry.count = 0;
        }

        if entry.count >= self.max_requests {
            return false;
        }

        entry.count += 1;
        true
    }

    /// Rate limit key for an HTTP request, using the resolved client IP.
    pub fn key_for_ip(ip: IpAddr) -> String {
        ip.to_string()
    }

    /// Rate limit key for a WebSocket connection, using the resolved client IP.
    /// WebSocket handshakes must be rate limited on connection establishment
    /// to prevent connection-flood bypasses.
    pub fn key_for_ws(ip: IpAddr) -> String {
        format!("ws:{}", ip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn addr(ip: Ipv4Addr, port: u16) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(ip), port)
    }

    #[test]
    fn ignores_forwarded_headers_from_untrusted_peer() {
        let proxies = TrustedProxyConfig::new(vec![]);
        let peer = addr(Ipv4Addr::new(203, 0, 113, 5), 1234);
        let ip = extract_client_ip(
            peer,
            Some("1.2.3.4"),
            Some("5.6.7.8"),
            &proxies,
        );
        assert_eq!(ip, IpAddr::V4(Ipv4Addr::new(203, 0, 113, 5)));
    }

    #[test]
    fn uses_rightmost_untrusted_from_trusted_proxy() {
        let proxy_ip = Ipv4Addr::new(10, 0, 0, 1);
        let proxies = TrustedProxyConfig::new(vec![IpAddr::V4(proxy_ip)]);
        let peer = addr(proxy_ip, 443);
        // Client spoofs left-most value; proxy appends real client 198.51.100.7.
        let ip = extract_client_ip(
            peer,
            Some("1.2.3.4, 198.51.100.7"),
            None,
            &proxies,
        );
        assert_eq!(ip, IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)));
    }

    #[test]
    fn falls_back_to_peer_when_headers_invalid() {
        let proxy_ip = Ipv4Addr::new(10, 0, 0, 1);
        let proxies = TrustedProxyConfig::new(vec![IpAddr::V4(proxy_ip)]);
        let peer = addr(proxy_ip, 443);
        let ip = extract_client_ip(peer, Some("not-an-ip"), Some("also-bad"), &proxies);
        assert_eq!(ip, IpAddr::V4(proxy_ip));
    }

    #[test]
    fn handles_ipv6_forwarded_addresses() {
        let proxy_ip = Ipv4Addr::new(10, 0, 0, 1);
        let proxies = TrustedProxyConfig::new(vec![IpAddr::V4(proxy_ip)]);
        let peer = addr(proxy_ip, 443);
        let client: Ipv6Addr = "2001:db8::1".parse().unwrap();
        let ip = extract_client_ip(peer, Some("2001:db8::1"), None, &proxies);
        assert_eq!(ip, IpAddr::V6(client));
    }

    #[test]
    fn enforces_limit_and_resets_after_window() {
        let limiter = RateLimiter::new(2, Duration::from_millis(50));
        let key = RateLimiter::key_for_ip(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1)));
        assert!(limiter.check(&key));
        assert!(limiter.check(&key));
        assert!(!limiter.check(&key));
        std::thread::sleep(Duration::from_millis(60));
        assert!(limiter.check(&key));
    }

    #[test]
    fn distributed_requests_from_distinct_ips_are_independent() {
        let limiter = RateLimiter::new(1, Duration::from_secs(60));
        let a = RateLimiter::key_for_ip(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1)));
        let b = RateLimiter::key_for_ip(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 2)));
        assert!(limiter.check(&a));
        assert!(limiter.check(&b));
        assert!(!limiter.check(&a));
    }

    #[test]
    fn websocket_connections_are_rate_limited() {
        let limiter = RateLimiter::new(1, Duration::from_secs(60));
        let key = RateLimiter::key_for_ws(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 9)));
        assert!(limiter.check(&key));
        assert!(!limiter.check(&key));
    }
}
