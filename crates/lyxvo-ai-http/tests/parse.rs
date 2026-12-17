// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Parsing and serialization tests, including request smuggling cases.

use std::time::{Duration, UNIX_EPOCH};

use lyxvo_ai_http::{
    ErrorKind, Framing, HeaderName, HeaderValue, Limits, Method, Parsed, RequestHead, ResponseHead,
    StatusCode, TargetForm, Version, http_date, parse_request_head, parse_response_head,
    write_request_head, write_response_head,
};

fn request(raw: &str) -> Result<RequestHead, ErrorKind> {
    match parse_request_head(raw.as_bytes(), &Limits::default()) {
        Ok(Parsed::Complete { value, consumed }) => {
            assert_eq!(consumed, raw.find("\r\n\r\n").unwrap() + 4);
            Ok(value)
        }
        Ok(Parsed::Partial) => panic!("unexpected partial for {raw:?}"),
        Err(error) => Err(error.kind()),
    }
}

fn rejected(raw: &str) -> ErrorKind {
    request(raw).expect_err(raw)
}

#[test]
fn parses_simple_get() {
    let head =
        request("GET /blog/post?page=2&q=a%20b HTTP/1.1\r\nHost: lyxvo.ai\r\nAccept: */*\r\n\r\n")
            .unwrap();
    assert_eq!(head.method, Method::Get);
    assert_eq!(head.version, Version::Http11);
    assert_eq!(head.target.form(), TargetForm::Origin);
    assert_eq!(head.target.path(), "/blog/post");
    assert_eq!(head.target.query(), Some("page=2&q=a%20b"));
    assert_eq!(head.host(), Some("lyxvo.ai"));
    assert_eq!(head.headers.get("ACCEPT").unwrap().as_bytes(), b"*/*");
    assert_eq!(head.framing().unwrap(), Framing::Empty);
    assert!(head.keep_alive());
}

#[test]
fn header_values_are_trimmed_and_names_lowercased() {
    let head = request(
        "GET / HTTP/1.1\r\nHost:  lyxvo.ai \t\r\nX-Custom-Name:\tvalue  with  spaces \r\n\r\n",
    )
    .unwrap();
    assert_eq!(head.headers.get("host").unwrap().as_bytes(), b"lyxvo.ai");
    let (name, value) = head.headers.iter().nth(1).unwrap();
    assert_eq!(name.as_str(), "x-custom-name");
    assert_eq!(value.as_bytes(), b"value  with  spaces");
}

#[test]
fn incremental_parsing_returns_partial() {
    let raw = b"POST /api HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\n\r\nabc";
    let limits = Limits::default();
    for end in 0..raw.len() - 3 {
        assert_eq!(
            parse_request_head(&raw[..end], &limits).unwrap(),
            Parsed::Partial,
            "prefix of {end} bytes"
        );
    }
    let Parsed::Complete { value, consumed } = parse_request_head(raw, &limits).unwrap() else {
        panic!("incomplete");
    };
    assert_eq!(consumed, raw.len() - 3);
    assert_eq!(value.framing().unwrap(), Framing::Length(3));
}

#[test]
fn leading_empty_lines_are_ignored() {
    let raw = "\r\n\r\nGET / HTTP/1.1\r\nHost: a\r\n\r\n";
    let Parsed::Complete { consumed, .. } =
        parse_request_head(raw.as_bytes(), &Limits::default()).unwrap()
    else {
        panic!("incomplete");
    };
    assert_eq!(consumed, raw.len());
}

#[test]
fn http10_without_host_is_allowed() {
    let head = request("GET / HTTP/1.0\r\n\r\n").unwrap();
    assert_eq!(head.version, Version::Http10);
    assert!(!head.keep_alive());
    let head = request("GET / HTTP/1.0\r\nConnection: Keep-Alive\r\n\r\n").unwrap();
    assert!(head.keep_alive());
}

#[test]
fn connection_close_and_expect_continue() {
    let head = request("PUT /f HTTP/1.1\r\nHost: a\r\nConnection: foo, Close\r\nExpect: 100-continue\r\nContent-Length: 1\r\n\r\n").unwrap();
    assert!(!head.keep_alive());
    assert!(head.expects_continue());
}

#[test]
fn target_forms() {
    let head = request("OPTIONS * HTTP/1.1\r\nHost: a\r\n\r\n").unwrap();
    assert_eq!(head.target.form(), TargetForm::Asterisk);

    let head = request("CONNECT lyxvo.ai:443 HTTP/1.1\r\nHost: lyxvo.ai:443\r\n\r\n").unwrap();
    assert_eq!(head.target.form(), TargetForm::Authority);
    assert_eq!(head.target.authority(), Some("lyxvo.ai:443"));

    let head =
        request("GET http://lyxvo.ai:8080/docs?x=1 HTTP/1.1\r\nHost: other\r\n\r\n").unwrap();
    assert_eq!(head.target.form(), TargetForm::Absolute);
    assert_eq!(head.target.path(), "/docs");
    assert_eq!(head.target.query(), Some("x=1"));
    assert_eq!(head.host(), Some("lyxvo.ai:8080"));

    let head = request("GET http://lyxvo.ai HTTP/1.1\r\nHost: lyxvo.ai\r\n\r\n").unwrap();
    assert_eq!(head.target.path(), "/");

    assert_eq!(
        rejected("GET * HTTP/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidTarget
    );
    assert_eq!(
        rejected("GET lyxvo.ai:443 HTTP/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidTarget
    );
    assert_eq!(
        rejected("CONNECT / HTTP/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidTarget
    );
}

#[test]
fn rejects_malformed_request_lines() {
    assert_eq!(
        rejected("GET  / HTTP/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidRequestLine
    );
    assert_eq!(
        rejected("GET / HTTP/1.1 \r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidRequestLine
    );
    assert_eq!(
        rejected("GET /\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidRequestLine
    );
    assert_eq!(
        rejected("G(T / HTTP/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidMethod
    );
    assert_eq!(
        rejected("GET / HTTP/2.0\r\nHost: a\r\n\r\n"),
        ErrorKind::UnsupportedVersion
    );
    assert_eq!(
        rejected("GET / HTTP/1.10\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidVersion
    );
    assert_eq!(
        rejected("GET / http/1.1\r\nHost: a\r\n\r\n"),
        ErrorKind::InvalidVersion
    );
}

#[test]
fn rejects_invalid_targets() {
    for target in [
        "/a b", "/a#frag", "/bad%zz", "/bad%2", "/é", "relative", "/a\"b", "/a<b>",
    ] {
        let raw = format!("GET {target} HTTP/1.1\r\nHost: a\r\n\r\n");
        let error = rejected(&raw);
        assert!(
            matches!(
                error,
                ErrorKind::InvalidTarget | ErrorKind::InvalidRequestLine
            ),
            "{target}: {error:?}"
        );
    }
}

#[test]
fn rejects_bad_line_endings() {
    assert_eq!(
        rejected("GET / HTTP/1.1\nHost: a\r\n\r\n"),
        ErrorKind::InvalidLineEnding
    );
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\n\r\n"),
        ErrorKind::InvalidLineEnding
    );
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\rX: b\r\n\r\n"),
        ErrorKind::InvalidLineEnding
    );
    assert_eq!(
        parse_request_head(b"\nGET / HTTP/1.1\r\n\r\n", &Limits::default())
            .unwrap_err()
            .kind(),
        ErrorKind::InvalidLineEnding
    );
}

#[test]
fn rejects_header_smuggling_tricks() {
    // Space before the colon.
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\r\nContent-Length : 5\r\n\r\n"),
        ErrorKind::InvalidHeaderName
    );
    // Obsolete line folding.
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\r\nX: 1\r\n continued\r\n\r\n"),
        ErrorKind::ObsoleteLineFolding
    );
    // No colon.
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\r\nBroken\r\n\r\n"),
        ErrorKind::InvalidHeaderName
    );
    // Control characters in a value.
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\r\nX: a\u{0}b\r\n\r\n"),
        ErrorKind::InvalidHeaderValue
    );
}

#[test]
fn host_rules() {
    assert_eq!(rejected("GET / HTTP/1.1\r\n\r\n"), ErrorKind::MissingHost);
    assert_eq!(
        rejected("GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n"),
        ErrorKind::DuplicateHost
    );
    assert_eq!(
        rejected("GET / HTTP/1.0\r\nHost: a\r\nhost: b\r\n\r\n"),
        ErrorKind::DuplicateHost
    );
}

#[test]
fn framing_rules_prevent_smuggling() {
    let base = "POST / HTTP/1.1\r\nHost: a\r\n";
    let framing =
        |extra: &str| request(&format!("{base}{extra}\r\n")).map(|head| head.framing().unwrap());

    assert_eq!(framing("Content-Length: 10\r\n"), Ok(Framing::Length(10)));
    assert_eq!(framing("Content-Length: 0\r\n"), Ok(Framing::Empty));
    assert_eq!(framing("Content-Length: 7, 7\r\n"), Ok(Framing::Length(7)));
    assert_eq!(
        framing("Content-Length: 7\r\nContent-Length: 7\r\n"),
        Ok(Framing::Length(7))
    );
    assert_eq!(
        framing("Transfer-Encoding: chunked\r\n"),
        Ok(Framing::Chunked)
    );
    assert_eq!(
        framing("Transfer-Encoding: CHUNKED\r\n"),
        Ok(Framing::Chunked)
    );

    let kinds = [
        (
            "Content-Length: 7\r\nContent-Length: 8\r\n",
            ErrorKind::InvalidContentLength,
        ),
        ("Content-Length: 7, 8\r\n", ErrorKind::InvalidContentLength),
        ("Content-Length: +7\r\n", ErrorKind::InvalidContentLength),
        ("Content-Length: -1\r\n", ErrorKind::InvalidContentLength),
        ("Content-Length: 0x10\r\n", ErrorKind::InvalidContentLength),
        ("Content-Length: 1 0\r\n", ErrorKind::InvalidContentLength),
        ("Content-Length: \r\n", ErrorKind::InvalidContentLength),
        (
            "Content-Length: 99999999999999999999\r\n",
            ErrorKind::InvalidContentLength,
        ),
        (
            "Content-Length: 5\r\nTransfer-Encoding: chunked\r\n",
            ErrorKind::ConflictingFraming,
        ),
        (
            "Transfer-Encoding: chunked\r\nContent-Length: 5\r\n",
            ErrorKind::ConflictingFraming,
        ),
        (
            "Transfer-Encoding: gzip\r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
        (
            "Transfer-Encoding: chunked, gzip\r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
        (
            "Transfer-Encoding: chunked, chunked\r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
        (
            "Transfer-Encoding: gzip, chunked\r\n",
            ErrorKind::UnsupportedTransferEncoding,
        ),
        (
            "Transfer-Encoding: xchunked\r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
        (
            "Transfer-Encoding: chunked;q=1\r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
        (
            "Transfer-Encoding: \r\n",
            ErrorKind::InvalidTransferEncoding,
        ),
    ];
    for (extra, kind) in kinds {
        assert_eq!(framing(extra), Err(kind), "{extra:?}");
    }

    assert_eq!(
        rejected("POST / HTTP/1.0\r\nTransfer-Encoding: chunked\r\n\r\n"),
        ErrorKind::InvalidTransferEncoding
    );
}

#[test]
fn limits_are_enforced() {
    let limits = Limits {
        max_head_bytes: 64,
        max_headers: 2,
        max_target_bytes: 10,
    };
    let kind = |raw: &[u8]| parse_request_head(raw, &limits).unwrap_err().kind();

    assert_eq!(
        kind(b"GET /0123456789a HTTP/1.1\r\n\r\n"),
        ErrorKind::TargetTooLong
    );
    assert_eq!(
        kind(b"GET / HTTP/1.1\r\nHost: a\r\nA: 1\r\nB: 2\r\n\r\n"),
        ErrorKind::TooManyHeaders
    );
    assert_eq!(kind(&[b'A'; 64]), ErrorKind::HeadTooLarge);
    assert_eq!(kind(&b"\r\n".repeat(40)), ErrorKind::HeadTooLarge);
    let long = format!("GET / HTTP/1.1\r\nHost: a\r\nX: {}\r\n\r\n", "v".repeat(60));
    assert_eq!(kind(long.as_bytes()), ErrorKind::HeadTooLarge);

    let error = parse_request_head(&[b'A'; 64], &limits).unwrap_err();
    assert_eq!(error.status(), StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
    assert!(error.to_string().starts_with("[Lyxvo.ai]"));
}

#[test]
fn errors_map_to_status_codes() {
    let status = |raw: &str| {
        parse_request_head(raw.as_bytes(), &Limits::default())
            .unwrap_err()
            .status()
    };
    assert_eq!(status("GET / HTTP/1.1\r\n\r\n"), StatusCode::BAD_REQUEST);
    assert_eq!(
        status("GET / HTTP/3.0\r\nHost: a\r\n\r\n"),
        StatusCode::HTTP_VERSION_NOT_SUPPORTED
    );
    assert_eq!(
        status("POST / HTTP/1.1\r\nHost: a\r\nTransfer-Encoding: br, chunked\r\n\r\n"),
        StatusCode::NOT_IMPLEMENTED
    );
}

#[test]
fn request_head_round_trip() {
    let head =
        request("PATCH /items/7?x=1 HTTP/1.1\r\nHost: lyxvo.ai\r\nX-Two: a\r\nX-Two: b\r\n\r\n")
            .unwrap();
    let mut out = Vec::new();
    write_request_head(&head, &mut out);
    assert_eq!(
        out,
        b"PATCH /items/7?x=1 HTTP/1.1\r\nhost: lyxvo.ai\r\nx-two: a\r\nx-two: b\r\n\r\n"
    );
    assert_eq!(request(std::str::from_utf8(&out).unwrap()).unwrap(), head);
}

#[test]
fn response_writing_and_parsing() {
    let mut head = ResponseHead::new(StatusCode::NOT_FOUND);
    head.headers
        .insert(HeaderName::SERVER, HeaderValue::from_static("Lyxvo.ai"));
    head.headers
        .insert(HeaderName::CONTENT_LENGTH, HeaderValue::from(12u64));
    let mut out = Vec::new();
    write_response_head(&head, &mut out);
    assert_eq!(
        out,
        b"HTTP/1.1 404 Not Found\r\nserver: Lyxvo.ai\r\ncontent-length: 12\r\n\r\n"
    );

    let Parsed::Complete { value, consumed } =
        parse_response_head(&out, &Limits::default()).unwrap()
    else {
        panic!("incomplete");
    };
    assert_eq!(consumed, out.len());
    assert_eq!(value.status, StatusCode::NOT_FOUND);
    assert_eq!(value.reason.as_deref(), Some("Not Found"));
    assert_eq!(value.framing(&Method::Get).unwrap(), Framing::Length(12));
    assert_eq!(value.framing(&Method::Head).unwrap(), Framing::Empty);
}

#[test]
fn response_reason_cannot_inject_headers() {
    let mut head = ResponseHead::new(StatusCode::OK);
    head.reason = Some("OK\r\nSet-Cookie: evil=1".to_owned());
    let mut out = Vec::new();
    write_response_head(&head, &mut out);
    assert_eq!(out, b"HTTP/1.1 200 OK\r\n\r\n");
}

#[test]
fn header_values_reject_injection() {
    assert!(HeaderValue::from_str_value("a\r\nb").is_err());
    assert!(HeaderValue::from_str_value("a\nb").is_err());
    assert!(HeaderName::new("bad name").is_err());
    assert!(HeaderName::new("").is_err());
    assert_eq!(
        HeaderName::new("X-Lyxvo-AI").unwrap().as_str(),
        "x-lyxvo-ai"
    );
}

#[test]
fn response_framing_rules() {
    let parse = |raw: &str| match parse_response_head(raw.as_bytes(), &Limits::default()).unwrap() {
        Parsed::Complete { value, .. } => value,
        Parsed::Partial => panic!("partial"),
    };
    let get = Method::Get;
    assert_eq!(
        parse("HTTP/1.1 200 OK\r\n\r\n").framing(&get).unwrap(),
        Framing::CloseDelimited
    );
    assert_eq!(
        parse("HTTP/1.1 204 No Content\r\n\r\n")
            .framing(&get)
            .unwrap(),
        Framing::Empty
    );
    assert_eq!(
        parse("HTTP/1.1 304 Not Modified\r\nContent-Length: 9\r\n\r\n")
            .framing(&get)
            .unwrap(),
        Framing::Empty
    );
    assert_eq!(
        parse("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")
            .framing(&get)
            .unwrap(),
        Framing::Chunked
    );
    assert_eq!(
        parse("HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\n\r\n")
            .framing(&get)
            .unwrap(),
        Framing::CloseDelimited
    );
    assert_eq!(parse("HTTP/1.1 200 \r\n\r\n").reason, None);
    assert_eq!(parse("HTTP/1.1 200\r\n\r\n").status, StatusCode::OK);
    assert_eq!(
        parse("HTTP/1.1 599 Custom Thing\r\n\r\n").reason.as_deref(),
        Some("Custom Thing")
    );

    let kind = |raw: &str| {
        parse_response_head(raw.as_bytes(), &Limits::default())
            .unwrap_err()
            .kind()
    };
    assert_eq!(kind("HTTP/1.1 20 OK\r\n\r\n"), ErrorKind::InvalidStatusCode);
    assert_eq!(
        kind("HTTP/1.1 099 OK\r\n\r\n"),
        ErrorKind::InvalidStatusCode
    );
    assert_eq!(
        kind("HTTP/1.1 2000 OK\r\n\r\n"),
        ErrorKind::InvalidStatusLine
    );
    assert_eq!(kind("HTTP/1.1\r\n\r\n"), ErrorKind::InvalidStatusLine);
}

#[test]
fn http_dates() {
    assert_eq!(http_date(UNIX_EPOCH), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(
        http_date(UNIX_EPOCH + Duration::from_secs(951_782_400)),
        "Tue, 29 Feb 2000 00:00:00 GMT"
    );
    assert_eq!(
        http_date(UNIX_EPOCH + Duration::from_secs(1_798_761_599)),
        "Thu, 31 Dec 2026 23:59:59 GMT"
    );
    assert_eq!(
        http_date(UNIX_EPOCH - Duration::from_secs(10)),
        "Thu, 01 Jan 1970 00:00:00 GMT"
    );
}

#[test]
fn status_codes() {
    assert_eq!(StatusCode::OK.to_string(), "200 OK");
    assert_eq!(StatusCode::new(799).unwrap().to_string(), "799");
    assert!(StatusCode::new(99).is_none());
    assert!(StatusCode::new(1000).is_none());
    assert!(StatusCode::SERVICE_UNAVAILABLE.is_server_error());
    assert!(StatusCode::CONTINUE.is_informational());
}

#[test]
fn methods() {
    assert_eq!(
        Method::from_bytes(b"PURGE").unwrap(),
        Method::Other("PURGE".into())
    );
    assert_eq!(Method::from_bytes(b"get").unwrap().as_str(), "get");
    assert!(Method::Get.is_safe() && !Method::Post.is_safe());
    assert!(Method::Put.is_idempotent() && !Method::Patch.is_idempotent());
}
