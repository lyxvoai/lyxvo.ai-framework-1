// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai HMAC
//!
//! HMAC-SHA256 (RFC 2104) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library and
//! `lyxvo-ai-sha256`. Lyxvo.ai uses it to sign cookies, sessions and
//! CSRF tokens.
//!
//! ```
//! use lyxvo_ai_hmac::{sign, verify};
//!
//! let key = b"a long random secret key";
//! let tag = sign(key, b"user=42");
//! assert!(verify(key, b"user=42", &tag));
//! assert!(!verify(key, b"user=1", &tag));
//! ```
//!
//! Always check tags with [`verify`] or [`HmacSha256::verify`], never
//! with `==`: they compare in constant time, so an attacker cannot
//! learn a valid tag from response timing.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::hint::black_box;

use lyxvo_ai_sha256::{BLOCK_LEN, DIGEST_LEN, Sha256};

/// Size of an HMAC-SHA256 tag, in bytes.
pub const TAG_LEN: usize = DIGEST_LEN;

/// HMAC-SHA256 that takes the message in pieces.
#[derive(Clone)]
pub struct HmacSha256 {
    inner: Sha256,
    outer: Sha256,
}

impl HmacSha256 {
    /// Starts a MAC with `key`. Keys longer than 64 bytes are hashed first,
    /// as the standard requires. Use at least 32 random bytes.
    pub fn new(key: impl AsRef<[u8]>) -> Self {
        let key = key.as_ref();
        let mut block = [0u8; BLOCK_LEN];
        if key.len() > BLOCK_LEN {
            block[..DIGEST_LEN].copy_from_slice(&lyxvo_ai_sha256::digest(key));
        } else {
            block[..key.len()].copy_from_slice(key);
        }

        let mut inner_pad = [0x36u8; BLOCK_LEN];
        let mut outer_pad = [0x5cu8; BLOCK_LEN];
        for index in 0..BLOCK_LEN {
            inner_pad[index] ^= block[index];
            outer_pad[index] ^= block[index];
        }
        HmacSha256 {
            inner: Sha256::new().chain(inner_pad),
            outer: Sha256::new().chain(outer_pad),
        }
    }

    /// Adds message data.
    pub fn update(&mut self, data: impl AsRef<[u8]>) {
        self.inner.update(data);
    }

    /// Adds message data and returns the MAC, for chaining.
    pub fn chain(mut self, data: impl AsRef<[u8]>) -> Self {
        self.update(data);
        self
    }

    /// Finishes and returns the 32-byte tag.
    pub fn finalize(self) -> [u8; TAG_LEN] {
        let inner = self.inner.finalize();
        self.outer.chain(inner).finalize()
    }

    /// Finishes and checks `tag` in constant time. A tag shorter than 32
    /// bytes is accepted if it matches the start of the full tag and is
    /// at least 16 bytes long.
    pub fn verify(self, tag: &[u8]) -> bool {
        let expected = self.finalize();
        tag.len() >= 16 && tag.len() <= TAG_LEN && constant_time_eq(&expected[..tag.len()], tag)
    }
}

impl std::fmt::Debug for HmacSha256 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HmacSha256").finish_non_exhaustive()
    }
}

/// Signs `message` with `key` and returns the 32-byte tag.
pub fn sign(key: impl AsRef<[u8]>, message: impl AsRef<[u8]>) -> [u8; TAG_LEN] {
    HmacSha256::new(key).chain(message).finalize()
}

/// Checks a tag made by [`sign`], in constant time.
pub fn verify(key: impl AsRef<[u8]>, message: impl AsRef<[u8]>, tag: &[u8]) -> bool {
    HmacSha256::new(key).chain(message).verify(tag)
}

/// Compares two byte strings in time that depends only on their length.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= black_box(a ^ b);
    }
    black_box(difference) == 0
}
