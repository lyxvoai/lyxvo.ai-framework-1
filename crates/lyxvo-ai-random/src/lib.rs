// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai random
//!
//! Random numbers for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! - The free functions ([`fill`], [`u64()`], [`token`], ...) read the operating
//!   system's random source, for session ids, CSRF tokens and keys.
//! - [`Rng`] is a fast, seedable generator for simulations, sampling and
//!   tests. It is predictable from its seed: never use it for secrets.
//!
//! ```
//! let session_id = lyxvo_ai_random::token(32);
//! assert_eq!(session_id.len(), 32);
//! assert!(session_id.bytes().all(|b| b.is_ascii_alphanumeric()));
//!
//! let mut rng = lyxvo_ai_random::Rng::seed_from_u64(2026);
//! let roll = rng.below(6) + 1;
//! assert!((1..=6).contains(&roll));
//! ```
//!
//! ## Source
//!
//! On Unix systems, bytes come from `/dev/urandom`. Where that is not
//! available, a SipHash stream keyed by the standard library's
//! OS-seeded hash keys is used instead; [`source`] reports which one is
//! active.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod os;
mod rng;

pub use os::{Source, fill, source};
pub use rng::Rng;

/// Returns `N` random bytes from the OS source.
pub fn array<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    fill(&mut bytes);
    bytes
}

/// Returns a random `u64` from the OS source.
pub fn u64() -> u64 {
    u64::from_le_bytes(array())
}

/// Returns a random `u32` from the OS source.
pub fn u32() -> u32 {
    u32::from_le_bytes(array())
}

/// Returns a uniformly distributed number in `0..bound` from the OS source.
///
/// # Panics
///
/// Panics if `bound` is zero.
pub fn below(bound: u64) -> u64 {
    rng::below_with(bound, u64)
}

const ALPHANUMERIC: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// Returns a random string of `len` ASCII letters and digits from the OS source.
///
/// Each character carries about 5.95 bits, so 22 characters exceed 128 bits.
pub fn token(len: usize) -> String {
    let mut out = String::with_capacity(len);
    let mut buf = [0u8; 64];
    while out.len() < len {
        fill(&mut buf);
        for &byte in &buf {
            // 248 = 4 * 62: rejecting larger bytes keeps every character equally likely.
            if byte < 248 && out.len() < len {
                out.push(char::from(ALPHANUMERIC[usize::from(byte % 62)]));
            }
        }
    }
    out
}
