// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai crc32.

use std::io::Write;

use lyxvo_ai_crc32::*;

fn bitwise(data: &[u8], poly: u32) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ poly
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
fn check_values() {
    assert_eq!(crc32(b""), 0);
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    assert_eq!(
        crc32(b"The quick brown fox jumps over the lazy dog"),
        0x414f_a339
    );
    assert_eq!(crc32c(b""), 0);
    assert_eq!(crc32c(b"123456789"), 0xe306_9283);
    // RFC 3720 appendix B.4 test vectors.
    assert_eq!(crc32c(&[0u8; 32]), 0x8a91_36aa);
    assert_eq!(crc32c(&[0xffu8; 32]), 0x62a8_ab43);
    let ascending: Vec<u8> = (0..32).collect();
    assert_eq!(crc32c(&ascending), 0x46dd_794e);
}

#[test]
fn matches_bitwise_for_every_length() {
    let data: Vec<u8> = (0..300u32).map(|i| (i * 7 + 3) as u8).collect();
    for len in 0..data.len() {
        assert_eq!(
            crc32(&data[..len]),
            bitwise(&data[..len], 0xedb8_8320),
            "len {len}"
        );
        assert_eq!(
            crc32c(&data[..len]),
            bitwise(&data[..len], 0x82f6_3b78),
            "len {len}"
        );
    }
}

#[test]
fn streaming_and_resume() {
    let data = b"Lyxvo.ai by PT LYXVO DIGITAL TEKNOLOGI";
    for split in 0..data.len() {
        let mut crc = Crc32::new();
        crc.update(&data[..split]);
        let mut resumed = Crc32::resume(crc.finish());
        resumed.update(&data[split..]);
        crc.update(&data[split..]);
        assert_eq!(crc.finish(), crc32(data));
        assert_eq!(resumed.finish(), crc32(data));
    }
    let mut writer = Crc32c::default();
    writer.write_all(data).unwrap();
    writer.flush().unwrap();
    assert_eq!(writer.finish(), crc32c(data));
}
