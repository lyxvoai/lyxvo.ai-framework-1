// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! RFC 4231 test vectors for Lyxvo.ai HMAC-SHA256.

use lyxvo_ai_hex::{decode, encode};
use lyxvo_ai_hmac::{HmacSha256, constant_time_eq, sign, verify};

#[test]
fn rfc4231_vectors() {
    let long_key = vec![0xaa; 131];
    let cases: [(Vec<u8>, Vec<u8>, &str); 6] = [
        (
            vec![0x0b; 20],
            b"Hi There".to_vec(),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
        ),
        (
            b"Jefe".to_vec(),
            b"what do ya want for nothing?".to_vec(),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
        ),
        (
            vec![0xaa; 20],
            vec![0xdd; 50],
            "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe",
        ),
        (
            (1..=25).collect(),
            vec![0xcd; 50],
            "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b",
        ),
        (
            long_key.clone(),
            b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
        ),
        (
            long_key,
            b"This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed before being used by the HMAC algorithm.".to_vec(),
            "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2",
        ),
    ];
    for (key, message, expected) in cases {
        assert_eq!(encode(sign(&key, &message)), expected);
        assert!(verify(&key, &message, &decode(expected).unwrap()));
    }
}

#[test]
fn truncated_tag_case_5() {
    let tag = decode("a3b6167473100ee06e0c796c2955552b").unwrap();
    assert!(verify([0x0c; 20], b"Test With Truncation", &tag));
}

#[test]
fn verify_rejects_tampering() {
    let key = b"lyxvo.ai secret key, 32 bytes!!!";
    let tag = sign(key, b"session=abc");
    assert!(verify(key, b"session=abc", &tag));
    assert!(!verify(key, b"session=abd", &tag));
    assert!(!verify(b"other key", b"session=abc", &tag));
    for index in 0..tag.len() {
        let mut bad = tag;
        bad[index] ^= 1;
        assert!(!verify(key, b"session=abc", &bad), "byte {index}");
    }
    assert!(!verify(key, b"session=abc", &tag[..15]));
    assert!(!verify(key, b"session=abc", &[]));
    let mut long = tag.to_vec();
    long.push(0);
    assert!(!verify(key, b"session=abc", &long));
}

#[test]
fn streaming_matches_one_shot() {
    let mut mac = HmacSha256::new(b"key");
    mac.update(b"Lyxvo");
    mac.update(b".ai");
    assert_eq!(mac.finalize(), sign(b"key", b"Lyxvo.ai"));
}

#[test]
fn constant_time_comparison() {
    assert!(constant_time_eq(b"", b""));
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"ab"));
}
