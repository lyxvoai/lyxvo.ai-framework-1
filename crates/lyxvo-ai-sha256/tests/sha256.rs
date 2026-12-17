// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! FIPS 180-4 and NIST test vectors for Lyxvo.ai SHA-256.

use lyxvo_ai_hex::encode;
use lyxvo_ai_sha256::{Sha256, digest};

#[test]
fn nist_vectors() {
    let cases: [(&[u8], &str); 4] = [
        (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(encode(digest(input)), expected);
    }
}

#[test]
fn one_million_a() {
    let mut hasher = Sha256::new();
    let chunk = [b'a'; 1000];
    for _ in 0..1000 {
        hasher.update(chunk);
    }
    assert_eq!(
        encode(hasher.finalize()),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn padding_boundaries() {
    // Lengths around the 55/56/64-byte padding edges.
    let known = [
        (
            55,
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        ),
        (
            56,
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        ),
        (
            63,
            "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
        ),
        (
            64,
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        ),
    ];
    for (length, expected) in known {
        assert_eq!(
            encode(digest(vec![b'a'; length])),
            expected,
            "length {length}"
        );
    }
}

#[test]
fn any_split_gives_the_same_digest() {
    let data: Vec<u8> = (0..300u32).map(|value| (value * 7 + 3) as u8).collect();
    let expected = digest(&data);
    for split in 0..data.len() {
        let (left, right) = data.split_at(split);
        let mut hasher = Sha256::new();
        hasher.update(left);
        hasher.update(right);
        assert_eq!(hasher.finalize(), expected, "split {split}");
    }
    let mut hasher = Sha256::new();
    for byte in &data {
        hasher.update([*byte]);
    }
    assert_eq!(hasher.finalize(), expected);
}
