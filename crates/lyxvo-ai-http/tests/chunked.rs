// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Chunked transfer coding tests.

use lyxvo_ai_http::{ChunkedDecoder, ErrorKind, encode_chunk, encode_last_chunk};

fn decode_all(input: &[u8]) -> Result<(Vec<u8>, usize), ErrorKind> {
    let mut decoder = ChunkedDecoder::new();
    let mut out = Vec::new();
    let used = decoder
        .decode(input, &mut out)
        .map_err(|error| error.kind())?;
    assert!(decoder.is_done(), "not done: {input:?}");
    Ok((out, used))
}

#[test]
fn decodes_chunks_extensions_and_trailers() {
    let input = b"4\r\nLyxv\r\n3;name=value;x\r\no.a\r\nB \r\n i by PT LY\r\n0\r\nX-Trailer: 1\r\nY: 2\r\n\r\nNEXT";
    let (body, used) = decode_all(input).unwrap();
    assert_eq!(body, b"Lyxvo.a i by PT LY");
    assert_eq!(&input[used..], b"NEXT");
}

#[test]
fn decodes_byte_by_byte() {
    let input = b"1a\r\nabcdefghijklmnopqrstuvwxyz\r\n0\r\n\r\n";
    let mut decoder = ChunkedDecoder::new();
    let mut out = Vec::new();
    for byte in input {
        assert_eq!(
            decoder
                .decode(std::slice::from_ref(byte), &mut out)
                .unwrap(),
            1
        );
    }
    assert!(decoder.is_done());
    assert_eq!(out, b"abcdefghijklmnopqrstuvwxyz");
    assert_eq!(decoder.decoded_len(), 26);
    assert_eq!(decoder.decode(b"more", &mut out).unwrap(), 0);
}

#[test]
fn rejects_malformed_chunks() {
    let cases: [&[u8]; 14] = [
        b"\r\n",
        b"x\r\n",
        b"-1\r\n",
        b"0x5\r\nhello\r\n0\r\n\r\n",
        b"5\nhello\r\n0\r\n\r\n",
        b"5\r\nhelloXX0\r\n\r\n",
        b"5\r\nhello\n0\r\n\r\n",
        b"5 x\r\n",
        b"5;a\nb\r\n",
        b"0\r\n\n",
        b"0\r\nX: 1\n\r\n",
        b"10000000000000000\r\n",
        b"0\r\nX: \x01\r\n\r\n",
        b"\t5\r\n",
    ];
    for case in cases {
        assert_eq!(
            decode_all(case).unwrap_err(),
            ErrorKind::InvalidChunk,
            "{case:?}"
        );
    }
}

#[test]
fn enforces_body_limit() {
    let mut decoder = ChunkedDecoder::with_limit(5);
    let mut out = Vec::new();
    let input = b"3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n";
    assert_eq!(
        decoder.decode(input, &mut out).unwrap_err().kind(),
        ErrorKind::BodyTooLarge
    );
    assert_eq!(out, b"abc");
}

#[test]
fn rejects_endless_extensions_and_trailers() {
    let mut extension = b"1;".to_vec();
    extension.extend(std::iter::repeat_n(b'a', 2000));
    assert_eq!(decode_all(&extension).unwrap_err(), ErrorKind::InvalidChunk);

    let mut trailers = b"0\r\n".to_vec();
    for _ in 0..1000 {
        trailers.extend_from_slice(b"X-Fill: 0123456789\r\n");
    }
    assert_eq!(decode_all(&trailers).unwrap_err(), ErrorKind::InvalidChunk);
}

#[test]
fn encoder_round_trip() {
    let mut encoded = Vec::new();
    encode_chunk(b"Lyxvo.ai", &mut encoded);
    encode_chunk(b"", &mut encoded);
    encode_chunk(&[7u8; 300], &mut encoded);
    encode_last_chunk(&mut encoded);
    assert!(encoded.starts_with(b"8\r\nLyxvo.ai\r\n12c\r\n"));

    let (body, used) = decode_all(&encoded).unwrap();
    assert_eq!(used, encoded.len());
    let mut expected = b"Lyxvo.ai".to_vec();
    expected.extend([7u8; 300]);
    assert_eq!(body, expected);
}
