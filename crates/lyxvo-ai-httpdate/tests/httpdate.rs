// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai HTTP dates.

use lyxvo_ai_httpdate::{Display, Error, format, parse, parse_retry_after};
use std::time::{Duration, UNIX_EPOCH};

fn at(seconds: u64) -> std::time::SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
fn formats() {
    assert_eq!(format(at(0)), "Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(format(at(951_782_400)), "Tue, 29 Feb 2000 00:00:00 GMT");
    assert_eq!(format(at(1_798_761_599)), "Thu, 31 Dec 2026 23:59:59 GMT");
    assert_eq!(format(at(253_402_300_799)), "Fri, 31 Dec 9999 23:59:59 GMT");
    assert_eq!(
        Display(at(784_111_777)).to_string(),
        "Sun, 06 Nov 1994 08:49:37 GMT"
    );
    assert_eq!(
        format(at(5) + Duration::from_millis(999)),
        "Thu, 01 Jan 1970 00:00:05 GMT"
    );
}

#[test]
fn round_trips() {
    let mut seconds = 0u64;
    while seconds < 253_402_300_799 {
        let time = at(seconds);
        assert_eq!(parse(&format(time)), Ok(time), "{}", format(time));
        seconds += 86_399 * 37 + 12_345;
    }
}

#[test]
fn obsolete_formats() {
    assert_eq!(parse("Sunday, 06-Nov-94 08:49:37 GMT"), Ok(at(784_111_777)));
    assert_eq!(parse("Sun Nov  6 08:49:37 1994"), Ok(at(784_111_777)));
    assert_eq!(parse("Thu Dec 31 23:59:59 2026"), Ok(at(1_798_761_599)));
    assert_eq!(
        parse("Thursday, 31-Dec-26 23:59:59 GMT"),
        Ok(at(1_798_761_599))
    );
}

#[test]
fn rejects() {
    for bad in [
        "",
        "Mon, 06 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 08:49:37 UTC",
        "Sun, 6 Nov 1994 08:49:37 GMT",
        "Sun, 31 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 24:00:00 GMT",
        "Sun, 06 Nov 1994 08:49 GMT",
        "Sun,  06 Nov 1994 08:49:37 GMT",
        "Wed, 31 Dec 1969 23:59:59 GMT",
        "Thu, 29 Feb 2001 00:00:00 GMT",
        "Sunday, 06-Nov-1994 08:49:37 GMT",
        "Sun Nov 6 08:49:37 1994",
        "Sun Nov  6 08:49:37 1994 GMT",
        "1994-11-06T08:49:37Z",
        "Sun, 06 Nov 1994 08:49:37 GMT junk",
    ] {
        assert_eq!(parse(bad), Err(Error), "{bad:?}");
    }
}

#[test]
fn retry_after() {
    let now = at(784_111_700);
    assert_eq!(parse_retry_after("120", now), Ok(Duration::from_secs(120)));
    assert_eq!(
        parse_retry_after("Sun, 06 Nov 1994 08:49:37 GMT", now),
        Ok(Duration::from_secs(77))
    );
    assert_eq!(
        parse_retry_after("Thu, 01 Jan 1970 00:00:00 GMT", now),
        Ok(Duration::ZERO)
    );
    assert!(parse_retry_after("-5", now).is_err());
}
