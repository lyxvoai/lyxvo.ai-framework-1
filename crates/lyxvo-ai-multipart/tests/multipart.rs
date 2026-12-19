// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai multipart.

use lyxvo_ai_multipart::{Builder, Error, Limits, boundary, parse};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// A body produced by an independent encoder.
const ENCODED: &str = "2d2d58795a3132330d0a436f6e74656e742d446973706f736974696f6e3a20666f726d2d646174613b206e616d653d227469746c65220d0a0d0a4c7978766f2e616920e29c930d0a2d2d58795a3132330d0a436f6e74656e742d446973706f736974696f6e3a20666f726d2d646174613b206e616d653d22646f63223b2066696c656e616d653d227261253232706f72742e747874220d0a436f6e74656e742d547970653a20746578742f706c61696e0d0a0d0a6c696e65310d0a2d2d6e6f742d612d626f756e646172790d0a0d0a2d2d58795a3132330d0a436f6e74656e742d446973706f736974696f6e3a20666f726d2d646174613b206e616d653d22656d707479220d0a0d0a0d0a2d2d58795a3132332d2d0d0a";

#[test]
fn independent_encoder() {
    let body = hex(ENCODED);
    let parts = parse(&body, "XyZ123", Limits::default()).unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0].name, "title");
    assert_eq!(parts[0].text(), Some("Lyxvo.ai ✓"));
    assert!(!parts[0].is_file());
    assert_eq!(parts[1].filename.as_deref(), Some("ra\"port.txt"));
    assert_eq!(parts[1].content_type.as_deref(), Some("text/plain"));
    assert_eq!(parts[1].data, b"line1\r\n--not-a-boundary\r\n");
    assert_eq!(parts[2].data, b"");
}

#[test]
fn round_trip() {
    let file: Vec<u8> = (0..=255u8).cycle().take(100_000).collect();
    let form = Builder::new()
        .text("a\"b", "x\r\ny")
        .file(
            "upload",
            "../../etc/passwd",
            "application/octet-stream",
            &file,
        )
        .text("empty", "");
    let content_type = form.content_type();
    let body = form.finish();
    let parts = parse(&body, boundary(&content_type).unwrap(), Limits::default()).unwrap();
    assert_eq!(parts[0].name, "a\"b");
    assert_eq!(parts[0].data, b"x\r\ny");
    assert_eq!(parts[1].data, &file[..]);
    assert_eq!(parts[1].safe_filename().as_deref(), Some("passwd"));
    assert_eq!(parts[2].data, b"");
}

#[test]
fn boundaries() {
    assert_eq!(boundary("multipart/form-data; boundary=abc"), Some("abc"));
    assert_eq!(
        boundary("Multipart/Form-Data;charset=utf-8; BOUNDARY=\"a b\""),
        Some("a b")
    );
    assert_eq!(boundary("multipart/mixed; boundary=abc"), None);
    assert_eq!(boundary("multipart/form-data"), None);
    assert_eq!(
        boundary(&format!("multipart/form-data; boundary={}", "x".repeat(71))),
        None
    );
}

#[test]
fn browser_style_body() {
    let body = b"preamble\r\n------WebKitFormBoundary7MA4\r\nContent-Disposition: form-data; name=\"q\"\r\n\r\nLyxvo.ai\r\n------WebKitFormBoundary7MA4\r\ncontent-disposition: form-data; name=\"f\"; filename=\"C:\\Users\\me\\a;b.txt\"\r\nContent-Type: text/plain\r\n\r\nhi\r\n------WebKitFormBoundary7MA4--\r\nepilogue";
    let parts = parse(body, "----WebKitFormBoundary7MA4", Limits::default()).unwrap();
    assert_eq!(parts[0].text(), Some("Lyxvo.ai"));
    assert_eq!(parts[1].filename.as_deref(), Some("C:\\Users\\me\\a;b.txt"));
    assert_eq!(parts[1].safe_filename().as_deref(), Some("a;b.txt"));
}

#[test]
fn errors_and_limits() {
    let form = || {
        Builder::with_boundary("B")
            .text("a", "1")
            .text("b", "2")
            .finish()
    };
    let body = form();
    assert!(matches!(
        parse(
            &body,
            "B",
            Limits {
                max_parts: 1,
                ..Limits::default()
            }
        ),
        Err(Error::TooLarge(_))
    ));
    assert!(matches!(
        parse(
            &body,
            "B",
            Limits {
                max_part_bytes: 0,
                ..Limits::default()
            }
        ),
        Err(Error::TooLarge(_))
    ));
    assert!(matches!(
        parse(&body, "C", Limits::default()),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        parse(&body[..body.len() - 6], "B", Limits::default()),
        Err(Error::Invalid(_))
    ));
    let no_name = b"--B\r\nContent-Disposition: form-data\r\n\r\nx\r\n--B--";
    assert!(parse(no_name, "B", Limits::default()).is_err());
    let not_form = b"--B\r\nContent-Disposition: attachment; name=\"a\"\r\n\r\nx\r\n--B--";
    assert!(parse(not_form, "B", Limits::default()).is_err());
    let huge_header = format!("--B\r\nX: {}\r\n\r\nx\r\n--B--", "a".repeat(10_000));
    assert!(matches!(
        parse(huge_header.as_bytes(), "B", Limits::default()),
        Err(Error::TooLarge(_))
    ));
    // Damaged bodies never panic.
    for cut in 0..body.len() {
        let _ = parse(&body[..cut], "B", Limits::default());
        let mut broken = body.clone();
        broken[cut] ^= 0x55;
        let _ = parse(&broken, "B", Limits::default());
    }
}
