// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai gzip.

use lyxvo_ai_gzip::{Error, Level, adler32, deflate, gzip, zlib};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn samples() -> Vec<Vec<u8>> {
    let mut state: u64 = 0x2026;
    let mut noise = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as u8
    };
    let random: Vec<u8> = (0..70_000).map(|_| noise()).collect();
    let page = "<li><a href=\"/docs\">Lyxvo.ai docs</a></li>\n".repeat(3000);
    vec![
        Vec::new(),
        b"a".to_vec(),
        b"ab".to_vec(),
        vec![0; 100_000],
        (0..=255u8).collect(),
        random,
        page.into_bytes(),
        (0..200_000u32)
            .map(|i| (i % 251) as u8 ^ (i / 1000) as u8)
            .collect(),
    ]
}

#[test]
fn round_trips_every_level() {
    for data in samples() {
        for level in 0..=9 {
            let level = Level::new(level);
            let limit = data.len();
            assert_eq!(
                deflate::decompress(&deflate::compress(&data, level), limit).unwrap(),
                data
            );
            assert_eq!(
                gzip::decompress(&gzip::compress(&data, level), limit).unwrap(),
                data
            );
            assert_eq!(
                zlib::decompress(&zlib::compress(&data, level), limit).unwrap(),
                data
            );
        }
    }
}

#[test]
fn compresses_markup() {
    let page = "<li><a href=\"/docs\">Lyxvo.ai docs</a></li>\n".repeat(3000);
    let packed = gzip::compress(page.as_bytes(), Level::DEFAULT);
    assert!(packed.len() * 50 < page.len());
    // Output is deterministic.
    assert_eq!(packed, gzip::compress(page.as_bytes(), Level::DEFAULT));
}

#[test]
fn known_streams() {
    // A zlib stream and a gzip file with a file name, from a standard encoder.
    assert_eq!(
        zlib::decompress(&hex("789ccb48cdc9c95728cf2fca4901001a0b045d"), 64).unwrap(),
        b"hello world"
    );
    let file = hex(
        "1f8b08080000000002ff706167652e68746d6c00b3c930b4f3a9ac28cbd74bccb4d10772004ed340ab11000000",
    );
    assert_eq!(gzip::decompress(&file, 64).unwrap(), b"<h1>Lyxvo.ai</h1>");
    assert_eq!(
        zlib::compress(b"hello world", Level::DEFAULT),
        hex("789ccb48cdc9c95728cf2fca4901001a0b045d")
    );
}

#[test]
fn joins_members() {
    let mut both = gzip::compress(b"Lyxvo.ai ", Level::FAST);
    both.extend(gzip::compress(b"gzip", Level::BEST));
    assert_eq!(gzip::decompress(&both, 64).unwrap(), b"Lyxvo.ai gzip");
}

#[test]
fn enforces_the_limit() {
    let bomb = gzip::compress(&vec![0; 10 << 20], Level::BEST);
    assert!(bomb.len() < 20_000);
    assert_eq!(gzip::decompress(&bomb, 1 << 20), Err(Error::TooLarge));
    let stored = deflate::compress(&[7; 1000], Level::NONE);
    assert_eq!(deflate::decompress(&stored, 999), Err(Error::TooLarge));
    assert_eq!(deflate::decompress(&stored, 1000).unwrap().len(), 1000);
}

#[test]
fn rejects_damage() {
    let good = gzip::compress(b"Lyxvo.ai checks every byte", Level::DEFAULT);
    let mut bad_crc = good.clone();
    let n = bad_crc.len();
    bad_crc[n - 8] ^= 1;
    assert_eq!(gzip::decompress(&bad_crc, 64), Err(Error::Checksum));
    assert_eq!(
        gzip::decompress(&good[..good.len() - 1], 64),
        Err(Error::Truncated)
    );
    let mut extra = good.clone();
    extra.push(0);
    assert_eq!(gzip::decompress(&extra, 64), Err(Error::TrailingData));
    assert!(gzip::decompress(b"not gzip at all", 64).is_err());
    assert_eq!(
        deflate::decompress(&[0xff], 64),
        Err(Error::Invalid("reserved block type"))
    );

    let packed = zlib::compress(b"Lyxvo.ai", Level::DEFAULT);
    let mut bad = packed.clone();
    let n = bad.len();
    bad[n - 1] ^= 1;
    assert_eq!(zlib::decompress(&bad, 64), Err(Error::Checksum));
    assert!(zlib::decompress(&[0x78, 0x00], 64).is_err());
}

#[test]
fn damaged_input_never_panics() {
    let seed = gzip::compress(&"Lyxvo.ai ".repeat(500).into_bytes(), Level::BEST);
    let mut state: u64 = 99;
    for _ in 0..5000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let mut data = seed.clone();
        let at = (state as usize) % data.len();
        data[at] ^= 1 << (state >> 60 & 7);
        let _ = gzip::decompress(&data, 1 << 16);
        let _ = deflate::decompress(&data[at.min(data.len())..], 1 << 16);
    }
}

#[test]
fn adler32_vectors() {
    assert_eq!(adler32(b""), 1);
    assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    assert_eq!(adler32(&vec![0xff; 100_000]), {
        let (mut a, mut b) = (1u64, 0u64);
        for _ in 0..100_000 {
            a = (a + 255) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16 | a) as u32
    });
}
