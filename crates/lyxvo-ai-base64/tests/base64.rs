// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai base64.

use lyxvo_ai_base64::{DecodeError, decode, decode_url, encode, encode_url};

#[test]
fn rfc4648_vectors() {
    let cases = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    for (plain, coded) in cases {
        assert_eq!(encode(plain), coded);
        assert_eq!(decode(coded).unwrap(), plain.as_bytes());
        let unpadded = coded.trim_end_matches('=');
        assert_eq!(encode_url(plain), unpadded);
        assert_eq!(decode_url(unpadded).unwrap(), plain.as_bytes());
    }
}

#[test]
fn alphabets_differ_only_in_two_symbols() {
    let bytes = [0xfb, 0xef, 0xff];
    assert_eq!(encode(bytes), "++//");
    assert_eq!(encode_url(bytes), "--__");
    assert_eq!(decode("++//").unwrap(), bytes);
    assert_eq!(decode_url("--__").unwrap(), bytes);
    assert_eq!(decode("--__"), Err(DecodeError::InvalidCharacter(0)));
    assert_eq!(decode_url("++//"), Err(DecodeError::InvalidCharacter(0)));
}

#[test]
fn round_trips_every_length() {
    let data: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
    for length in 0..data.len() {
        let slice = &data[..length];
        assert_eq!(decode(encode(slice)).unwrap(), slice, "length {length}");
        assert_eq!(
            decode_url(encode_url(slice)).unwrap(),
            slice,
            "length {length}"
        );
    }
}

#[test]
fn strict_decoding() {
    assert_eq!(decode("Zg="), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zg"), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Z==="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("Zg=a"), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("=Zg="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode("Zm9v\n"), Err(DecodeError::InvalidLength));
    assert_eq!(decode("Zm 9"), Err(DecodeError::InvalidCharacter(2)));
    assert_eq!(decode("Zh=="), Err(DecodeError::NonCanonical));
    assert_eq!(decode("Zm9="), Err(DecodeError::NonCanonical));
    assert_eq!(decode_url("Zg=="), Err(DecodeError::InvalidPadding));
    assert_eq!(decode_url("Z"), Err(DecodeError::InvalidLength));
    assert_eq!(decode_url("Zh"), Err(DecodeError::NonCanonical));
    assert!(
        DecodeError::NonCanonical
            .to_string()
            .starts_with("[Lyxvo.ai]")
    );
}

#[test]
fn random_text_never_panics_and_decoded_text_is_canonical() {
    let mut state = 0x4C59_5856_4F2E_4149u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let symbols = b"ABCZabz09+/-_= \n";
    for _ in 0..50_000 {
        let length = (next() % 12) as usize;
        let text: Vec<u8> = (0..length)
            .map(|_| symbols[(next() % symbols.len() as u64) as usize])
            .collect();
        if let Ok(bytes) = decode(&text) {
            assert_eq!(encode(&bytes).as_bytes(), text);
        }
        if let Ok(bytes) = decode_url(&text) {
            assert_eq!(encode_url(&bytes).as_bytes(), text);
        }
    }
}
