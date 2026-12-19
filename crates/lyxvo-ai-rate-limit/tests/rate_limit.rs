// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai rate limit.

use lyxvo_ai_rate_limit::{Decision, Quota, RateLimiter};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MS: Duration = Duration::from_millis(1);

#[test]
fn burst_then_refill() {
    let limiter: RateLimiter = RateLimiter::new(Quota::per_second(10));
    let t = Instant::now();
    for expected in (0..10).rev() {
        assert_eq!(
            limiter.check_at("a", t),
            Decision::Allowed {
                remaining: expected,
                reset: MS * 100 * (10 - expected)
            }
        );
    }
    assert_eq!(
        limiter.check_at("a", t),
        Decision::Limited {
            retry_after: MS * 100
        }
    );
    assert_eq!(
        limiter.check_at("a", t + MS * 50),
        Decision::Limited {
            retry_after: MS * 50
        }
    );
    assert!(limiter.check_at("a", t + MS * 100).is_allowed());
    assert!(!limiter.check_at("a", t + MS * 100).is_allowed());
    // After a full period the whole quota is back.
    for _ in 0..10 {
        assert!(limiter.check_at("a", t + MS * 1200).is_allowed());
    }
    assert!(!limiter.check_at("a", t + MS * 1200).is_allowed());
}

#[test]
fn steady_rate() {
    let limiter: RateLimiter = RateLimiter::new(Quota::per_minute(60).burst(1));
    let t = Instant::now();
    assert!(limiter.check_at("k", t).is_allowed());
    assert!(!limiter.check_at("k", t + MS * 999).is_allowed());
    assert!(limiter.check_at("k", t + MS * 1000).is_allowed());
    let mut allowed = 0;
    for i in 0..60_000u32 {
        if limiter.check_at("k", t + MS * (1000 + i)).is_allowed() {
            allowed += 1;
        }
    }
    // One per second for 60 seconds, minus the request already made at t + 1s.
    assert_eq!(allowed, 59);
}

#[test]
fn keys_are_independent_and_bounded() {
    let limiter: RateLimiter<u32> = RateLimiter::with_max_keys(Quota::per_second(1), 32);
    let t = Instant::now();
    // Each of the 16 shards holds at most 2 keys, so at most 32 are tracked
    // and the rest are refused until old entries are restored.
    let allowed = (0..1000u32)
        .filter(|key| limiter.check_at(key, t).is_allowed())
        .count();
    assert!(allowed > 0 && allowed <= 32, "{allowed}");
    assert_eq!(limiter.len(), allowed);
    limiter.cleanup_at(t + Duration::from_secs(2));
    assert!(limiter.is_empty());
    assert!(
        limiter
            .check_at(&100, t + Duration::from_secs(2))
            .is_allowed()
    );
}

#[test]
fn headers() {
    let quota = Quota::per_minute(100);
    let allowed = Decision::Allowed {
        remaining: 42,
        reset: Duration::from_millis(1500),
    };
    assert_eq!(
        allowed.headers(&quota),
        [
            ("RateLimit-Limit", "100".to_string()),
            ("RateLimit-Remaining", "42".to_string()),
            ("RateLimit-Reset", "2".to_string())
        ]
    );
    let limited = Decision::Limited {
        retry_after: Duration::from_millis(10),
    };
    assert_eq!(limited.headers(&quota)[3], ("Retry-After", "1".to_string()));
}

#[test]
fn threads_share_a_limiter() {
    let limiter: Arc<RateLimiter> = Arc::new(RateLimiter::new(Quota::per_hour(1000)));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let limiter = Arc::clone(&limiter);
            std::thread::spawn(move || {
                (0..500)
                    .filter(|_| limiter.check("shared").is_allowed())
                    .count()
            })
        })
        .collect();
    let total: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
    assert_eq!(total, 1000);
}
