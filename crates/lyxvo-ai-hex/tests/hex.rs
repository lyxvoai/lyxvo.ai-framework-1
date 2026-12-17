// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai hex.

use lyxvo_ai_hex::{DecodeError, decode, decode_array, decode_to_slice, encode, encode_upper};

#[test]
fn rfc4648_vectors() {
    let cases = [
        ("", ""),
        ("f", "66"),
        ("fo", "666f"),
        ("foo", "666f6f"),
        ("foob", "666f6f62"),
        ("fooba", "666f6f6261"),
        ("foobar", "666f6f626172"),
    ];
    for (plain, hex) in cases {
        assert_eq!(encode(plain), hex);
        assert_eq!(encode_upper(plain), hex.to_uppercase());
        assert_eq!(decode(hex).unwrap(), plain.as_bytes());
        assert_eq!(decode(hex.to_uppercase()).unwrap(), plain.as_bytes());
    }
}

#[test]
fn every_byte_round_trips() {
    let all: Vec<u8> = (0..=255).collect();
    assert_eq!(decode(encode(&all)).unwrap(), all);
    assert_eq!(decode(encode_upper(&all)).unwrap(), all);
}

#[test]
fn errors() {
    assert_eq!(decode("abc"), Err(DecodeError::OddLength));
    assert_eq!(decode("0g"), Err(DecodeError::InvalidCharacter(1)));
    assert_eq!(decode("zz"), Err(DecodeError::InvalidCharacter(0)));
    assert_eq!(decode(" 0"), Err(DecodeError::InvalidCharacter(0)));
    assert_eq!(decode_array::<3>("0000"), Err(DecodeError::WrongLength));
    let mut out = [0u8; 1];
    assert_eq!(
        decode_to_slice("0102", &mut out),
        Err(DecodeError::WrongLength)
    );
    assert!(DecodeError::OddLength.to_string().starts_with("[Lyxvo.ai]"));
}
