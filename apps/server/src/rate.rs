//! A simple per-address request limit: at most N requests a minute.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Counts requests per address in one-minute windows.
// shortcut: counts live in this one server's memory; move them to the database or Redis when more than one server runs.
#[derive(Debug)]
pub struct RateLimit {
    per_minute: u32,
    seen: Mutex<HashMap<IpAddr, (Instant, u32)>>,
}

impl RateLimit {
    /// Allow `per_minute` requests a minute from each address.
    pub fn new(per_minute: u32) -> RateLimit {
        RateLimit {
            per_minute,
            seen: Mutex::new(HashMap::new()),
        }
    }

    /// May `ip` make a request at `now`?
    ///
    /// ```
    /// use std::time::Instant;
    /// let limit = musicmate_server::rate::RateLimit::new(2);
    /// let (ip, now) = ("10.0.0.1".parse().unwrap(), Instant::now());
    /// assert!(limit.allow(ip, now) && limit.allow(ip, now));
    /// assert!(!limit.allow(ip, now));
    /// ```
    pub fn allow(&self, ip: IpAddr, now: Instant) -> bool {
        let Ok(mut seen) = self.seen.lock() else {
            return true;
        };
        if seen.len() > 100_000 {
            seen.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(60));
        }
        let entry = seen.entry(ip).or_insert((now, 0));
        if now.duration_since(entry.0) >= Duration::from_secs(60) {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= self.per_minute
    }
}
