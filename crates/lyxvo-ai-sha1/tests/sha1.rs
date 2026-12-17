// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai SHA-1.

use lyxvo_ai_hex::encode;
use lyxvo_ai_sha1::{Sha1, digest};

#[test]
fn fips_vectors() {
    assert_eq!(
        encode(digest(b"")),
        "da39a3ee5e6b4b0d3255bfef95601890afd80709"
    );
    assert_eq!(
        encode(digest(b"abc")),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    assert_eq!(
        encode(digest(
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"
        )),
        "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
    );
    assert_eq!(
        encode(digest(
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
        )),
        "a49b2446a02c645bf419f995b67091253a04a259"
    );
}

#[test]
fn million_a() {
    let mut hasher = Sha1::new();
    for _ in 0..1000 {
        hasher.update([b'a'; 1000]);
    }
    assert_eq!(
        encode(hasher.finalize()),
        "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
    );
}

#[test]
fn websocket_accept_key() {
    // RFC 6455 section 1.3.
    let digest = digest(b"dGhlIHNhbXBsZSBub25jZQ==258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    assert_eq!(encode(digest), "b37a4f2cc0624f1690f64606cf385945b2bec4ea");
}

#[test]
fn split_updates_match_one_shot() {
    let data: Vec<u8> = (0..300u32).map(|i| (i * 31) as u8).collect();
    for len in [0, 1, 55, 56, 63, 64, 65, 119, 120, 128, 300] {
        let expected = digest(&data[..len]);
        for split in 0..=len {
            let hasher = Sha1::new().chain(&data[..split]).chain(&data[split..len]);
            assert_eq!(hasher.finalize(), expected, "len {len} split {split}");
        }
    }
}
