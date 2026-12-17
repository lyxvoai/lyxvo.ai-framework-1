// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai MIME.

use lyxvo_ai_mime::{MediaType, OCTET_STREAM, from_extension, from_path, is_compressible};

#[test]
fn extensions_and_paths() {
    assert_eq!(from_extension("HTML"), Some("text/html; charset=utf-8"));
    assert_eq!(from_extension("woff2"), Some("font/woff2"));
    assert_eq!(from_extension("wasm"), Some("application/wasm"));
    assert_eq!(from_extension("nope"), None);
    assert_eq!(
        from_path("/srv/site/index.html"),
        "text/html; charset=utf-8"
    );
    assert_eq!(from_path("bundle.min.CSS"), "text/css; charset=utf-8");
    assert_eq!(from_path("photo.jpeg"), "image/jpeg");
    assert_eq!(from_path("README"), OCTET_STREAM);
    assert_eq!(from_path(".hidden"), OCTET_STREAM);
}

#[test]
fn every_known_type_parses() {
    for extension in [
        "html",
        "css",
        "js",
        "txt",
        "md",
        "csv",
        "xml",
        "rss",
        "json",
        "jsonld",
        "webmanifest",
        "wasm",
        "pdf",
        "zip",
        "docx",
        "png",
        "jpg",
        "gif",
        "webp",
        "avif",
        "svg",
        "ico",
        "woff",
        "woff2",
        "ttf",
        "mp3",
        "mp4",
        "webm",
    ] {
        let content_type = from_extension(extension).unwrap();
        let media = MediaType::parse(content_type).unwrap();
        assert_eq!(media.to_string(), content_type, "{extension}");
    }
}

#[test]
fn parsing_content_types() {
    let media = MediaType::parse("multipart/form-data; boundary=\"----Lyxvo.ai; part\"").unwrap();
    assert!(media.is("Multipart/Form-Data"));
    assert_eq!(media.param("BOUNDARY"), Some("----Lyxvo.ai; part"));
    assert_eq!(
        media.to_string(),
        "multipart/form-data; boundary=\"----Lyxvo.ai; part\""
    );

    let media = MediaType::parse("application/json;charset=utf-8 ; q=1").unwrap();
    assert_eq!(media.essence(), "application/json");
    assert_eq!(media.params().len(), 2);
    assert_eq!(media.param("q"), Some("1"));

    let media = MediaType::parse(r#"text/plain; name="a \"quoted\" \\ value""#).unwrap();
    assert_eq!(media.param("name"), Some(r#"a "quoted" \ value"#));

    assert_eq!(MediaType::parse("text/html;").unwrap().params().len(), 0);
}

#[test]
fn invalid_media_types() {
    for text in [
        "",
        "text",
        "text/",
        "/html",
        "te xt/html",
        "text/html; charset",
        "text/html; =utf-8",
        "text/html; a=\"unclosed",
        "text/html; a=b c",
        "text/html x",
    ] {
        assert!(MediaType::parse(text).is_err(), "{text:?}");
    }
    assert!(
        MediaType::parse("x")
            .unwrap_err()
            .to_string()
            .starts_with("[Lyxvo.ai]")
    );
}

#[test]
fn compressibility() {
    assert!(is_compressible("text/html; charset=utf-8"));
    assert!(is_compressible("application/json"));
    assert!(is_compressible("application/ld+json"));
    assert!(is_compressible("image/svg+xml"));
    assert!(is_compressible("application/wasm"));
    assert!(!is_compressible("image/png"));
    assert!(!is_compressible("font/woff2"));
    assert!(!is_compressible("application/zip"));
    assert!(!is_compressible("video/mp4"));
    assert!(!is_compressible("garbage"));
}
