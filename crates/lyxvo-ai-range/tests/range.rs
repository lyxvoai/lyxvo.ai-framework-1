// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai Range.

use lyxvo_ai_range::{
    ByteRange, MAX_RANGES, Ranges, multipart_body, parse, unsatisfiable_content_range,
};

fn r(start: u64, end: u64) -> ByteRange {
    ByteRange { start, end }
}

fn ok(ranges: &[ByteRange]) -> Ranges {
    Ranges::Satisfiable(ranges.to_vec())
}

#[test]
fn rfc_examples() {
    // RFC 9110, section 14.1.2, with a 10000-byte body.
    assert_eq!(parse("bytes=0-499", 10000), ok(&[r(0, 499)]));
    assert_eq!(parse("bytes=500-999", 10000), ok(&[r(500, 999)]));
    assert_eq!(parse("bytes=-500", 10000), ok(&[r(9500, 9999)]));
    assert_eq!(parse("bytes=9500-", 10000), ok(&[r(9500, 9999)]));
    assert_eq!(parse("bytes=0-0,-1", 10000), ok(&[r(0, 0), r(9999, 9999)]));
    assert_eq!(
        parse("bytes= 0-999, 4500-5499, -1000", 10000),
        ok(&[r(0, 999), r(4500, 5499), r(9000, 9999)])
    );
    assert_eq!(parse("bytes=500-600,601-999", 10000), ok(&[r(500, 999)]));
    assert_eq!(parse("bytes=500-700,601-999", 10000), ok(&[r(500, 999)]));
}

#[test]
fn edges() {
    assert_eq!(parse("bytes=0-99999", 100), ok(&[r(0, 99)]));
    assert_eq!(parse("bytes=-99999", 100), ok(&[r(0, 99)]));
    assert_eq!(parse("bytes=100-", 100), Ranges::Unsatisfiable);
    assert_eq!(parse("bytes=-0", 100), Ranges::Unsatisfiable);
    assert_eq!(parse("bytes=0-", 0), Ranges::Unsatisfiable);
    assert_eq!(parse("bytes=200-300,50-60", 100), ok(&[r(50, 60)]));
    assert_eq!(parse("bytes=0-99999999999999999999999", 10), ok(&[r(0, 9)]));
}

#[test]
fn ignored() {
    for header in [
        "items=0-5",
        "bytes=",
        "bytes=5-1",
        "bytes=a-b",
        "bytes=1",
        "bytes=--5",
        "bytes=1-2-3",
        "bytes=+1-2",
        "0-5",
    ] {
        assert_eq!(parse(header, 100), Ranges::Ignore, "{header}");
    }
    let many = format!("bytes={}", vec!["1-1"; MAX_RANGES + 1].join(","));
    assert_eq!(parse(&many, 100), Ranges::Ignore);
}

#[test]
fn headers_and_bodies() {
    assert_eq!(r(0, 499).len(), 500);
    assert_eq!(r(0, 499).content_range(1234), "bytes 0-499/1234");
    assert_eq!(unsatisfiable_content_range(1234), "bytes */1234");
    let body = b"Lyxvo.ai range test";
    assert_eq!(&body[r(0, 7).to_usize_range()], b"Lyxvo.ai");
    let multi = multipart_body(body, &[r(0, 4), r(15, 18)], "text/plain", "LYXVOAI");
    let text = String::from_utf8(multi).unwrap();
    assert_eq!(
        text,
        "\r\n--LYXVOAI\r\nContent-Type: text/plain\r\nContent-Range: bytes 0-4/19\r\n\r\nLyxvo\
         \r\n--LYXVOAI\r\nContent-Type: text/plain\r\nContent-Range: bytes 15-18/19\r\n\r\ntest\
         \r\n--LYXVOAI--\r\n"
    );
}
