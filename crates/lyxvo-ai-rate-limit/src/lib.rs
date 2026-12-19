// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai rate limit
//!
//! Keyed rate limiting for Lyxvo.ai, built from scratch by PT LYXVO DIGITAL
//! TEKNOLOGI on the Rust standard library. It uses the generic cell rate
//! algorithm (GCRA): one timestamp per key, exact limits, smooth refill,
//! and no background thread.
//!
//! ```
//! use lyxvo_ai_rate_limit::{Decision, Quota, RateLimiter};
//! use std::time::Duration;
//!
//! // 5 requests per second per client, all at once if they like.
//! let limiter = RateLimiter::new(Quota::new(5, Duration::from_secs(1)));
//! for _ in 0..5 {
//!     assert!(limiter.check("203.0.113.7").is_allowed());
//! }
//! match limiter.check("203.0.113.7") {
//!     Decision::Limited { retry_after } => assert!(retry_after <= Duration::from_millis(200)),
//!     Decision::Allowed { .. } => unreachable!(),
//! }
//! assert!(limiter.check("198.51.100.1").is_allowed());
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const SHARDS: usize = 16;

/// How many requests are allowed over how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quota {
    limit: u32,
    period: Duration,
    burst: u32,
}

impl Quota {
    /// `limit` requests per `period`; the whole quota may be used at once.
    ///
    /// # Panics
    ///
    /// If `limit` is zero or `period` is zero.
    pub fn new(limit: u32, period: Duration) -> Quota {
        assert!(
            limit > 0 && !period.is_zero(),
            "[Lyxvo.ai] a quota needs a limit and a period"
        );
        Quota {
            limit,
            period,
            burst: limit,
        }
    }

    /// `limit` requests per second.
    pub fn per_second(limit: u32) -> Quota {
        Quota::new(limit, Duration::from_secs(1))
    }

    /// `limit` requests per minute.
    pub fn per_minute(limit: u32) -> Quota {
        Quota::new(limit, Duration::from_secs(60))
    }

    /// `limit` requests per hour.
    pub fn per_hour(limit: u32) -> Quota {
        Quota::new(limit, Duration::from_secs(3600))
    }

    /// Caps how many requests may arrive back to back (default: the limit).
    ///
    /// # Panics
    ///
    /// If `burst` is zero.
    pub fn burst(mut self, burst: u32) -> Quota {
        assert!(burst > 0, "[Lyxvo.ai] burst must be at least 1");
        self.burst = burst;
        self
    }

    /// The configured limit.
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// The configured period.
    pub fn period(&self) -> Duration {
        self.period
    }

    fn interval(&self) -> Duration {
        self.period / self.limit
    }

    fn tolerance(&self) -> Duration {
        self.interval() * (self.burst - 1)
    }
}

/// The result of a check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Serve the request.
    Allowed {
        /// Requests that could still be made right now.
        remaining: u32,
        /// Time until the quota is fully restored.
        reset: Duration,
    },
    /// Refuse with `429 Too Many Requests`.
    Limited {
        /// When a request would next be allowed.
        retry_after: Duration,
    },
}

impl Decision {
    /// Whether the request is allowed.
    pub fn is_allowed(&self) -> bool {
        matches!(self, Decision::Allowed { .. })
    }

    /// Response headers describing the limit: `RateLimit-Limit`,
    /// `RateLimit-Remaining` and `RateLimit-Reset`, plus `Retry-After` when
    /// limited. Seconds are rounded up.
    pub fn headers(&self, quota: &Quota) -> Vec<(&'static str, String)> {
        let ceil = |d: Duration| d.as_secs() + u64::from(d.subsec_nanos() > 0);
        let mut out = vec![("RateLimit-Limit", quota.limit.to_string())];
        match *self {
            Decision::Allowed { remaining, reset } => {
                out.push(("RateLimit-Remaining", remaining.to_string()));
                out.push(("RateLimit-Reset", ceil(reset).to_string()));
            }
            Decision::Limited { retry_after } => {
                out.push(("RateLimit-Remaining", "0".to_string()));
                out.push(("RateLimit-Reset", ceil(retry_after).to_string()));
                out.push(("Retry-After", ceil(retry_after).max(1).to_string()));
            }
        }
        out
    }
}

/// A rate limiter for many keys, such as client addresses or user ids.
/// It is safe to share between threads.
#[derive(Debug)]
pub struct RateLimiter<K: Hash + Eq = String> {
    quota: Quota,
    max_keys: usize,
    hasher: RandomState,
    shards: Vec<Mutex<HashMap<K, Instant>>>,
}

impl<K: Hash + Eq + Clone> RateLimiter<K> {
    /// A limiter tracking at most 1,000,000 keys.
    pub fn new(quota: Quota) -> RateLimiter<K> {
        RateLimiter::with_max_keys(quota, 1_000_000)
    }

    /// A limiter tracking at most `max_keys` keys. When full, keys whose
    /// quota is fully restored are dropped; if none can be, new keys are
    /// refused, so memory stays bounded under attack.
    pub fn with_max_keys(quota: Quota, max_keys: usize) -> RateLimiter<K> {
        RateLimiter {
            quota,
            max_keys: max_keys.div_ceil(SHARDS).max(1),
            hasher: RandomState::new(),
            shards: (0..SHARDS).map(|_| Mutex::new(HashMap::new())).collect(),
        }
    }

    /// The quota.
    pub fn quota(&self) -> &Quota {
        &self.quota
    }

    /// Checks and counts one request for `key` now.
    pub fn check<Q>(&self, key: &Q) -> Decision
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ToOwned<Owned = K> + ?Sized,
    {
        self.check_at(key, Instant::now())
    }

    /// Checks and counts one request for `key` at `now`.
    pub fn check_at<Q>(&self, key: &Q, now: Instant) -> Decision
    where
        K: std::borrow::Borrow<Q>,
        Q: Hash + Eq + ToOwned<Owned = K> + ?Sized,
    {
        let shard = &self.shards[(self.hasher.hash_one(key) as usize) % SHARDS];
        let mut map = shard
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let interval = self.quota.interval();
        let tolerance = self.quota.tolerance();
        let tat = map.get(key).copied().unwrap_or(now).max(now);
        let ahead = tat - now;
        if ahead > tolerance {
            return Decision::Limited {
                retry_after: ahead - tolerance,
            };
        }
        if !map.contains_key(key) && map.len() >= self.max_keys {
            map.retain(|_, tat| *tat > now);
            if map.len() >= self.max_keys {
                return Decision::Limited {
                    retry_after: interval,
                };
            }
        }
        let new_tat = tat + interval;
        map.insert(key.to_owned(), new_tat);
        let used = new_tat - now;
        let remaining = ((tolerance + interval).saturating_sub(used).as_nanos()
            / interval.as_nanos().max(1)) as u32;
        Decision::Allowed {
            remaining,
            reset: used,
        }
    }

    /// Drops keys whose quota is fully restored. Call it now and then to
    /// free memory; the limiter also does this when it fills up.
    pub fn cleanup(&self) {
        self.cleanup_at(Instant::now());
    }

    /// [`RateLimiter::cleanup`] at a given time.
    pub fn cleanup_at(&self, now: Instant) {
        for shard in &self.shards {
            shard
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .retain(|_, tat| *tat > now);
        }
    }

    /// How many keys are tracked.
    pub fn len(&self) -> usize {
        self.shards
            .iter()
            .map(|s| s.lock().unwrap_or_else(|p| p.into_inner()).len())
            .sum()
    }

    /// Whether no keys are tracked.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
