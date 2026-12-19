// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai HTTP dates
//!
//! Formats and parses the dates used by `Date`, `Last-Modified`,
//! `Expires`, `If-Modified-Since` and `Retry-After` (RFC 9110, section
//! 5.6.7), built from scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust
//! standard library.
//!
//! ```
//! use std::time::{Duration, UNIX_EPOCH};
//!
//! let time = UNIX_EPOCH + Duration::from_secs(784_111_777);
//! assert_eq!(lyxvo_ai_httpdate::format(time), "Sun, 06 Nov 1994 08:49:37 GMT");
//!
//! // All three formats a recipient must accept:
//! for text in [
//!     "Sun, 06 Nov 1994 08:49:37 GMT",
//!     "Sunday, 06-Nov-94 08:49:37 GMT",
//!     "Sun Nov  6 08:49:37 1994",
//! ] {
//!     assert_eq!(lyxvo_ai_httpdate::parse(text), Ok(time));
//! }
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const LONG_WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Why a date could not be parsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[Lyxvo.ai] invalid HTTP date")
    }
}

impl std::error::Error for Error {}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let doe = shifted.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Formats `time` as an IMF-fixdate, such as `Sun, 06 Nov 1994 08:49:37 GMT`.
///
/// Fractions of a second are dropped; times before 1970 are clamped to 1970.
pub fn format(time: SystemTime) -> String {
    Display(time).to_string()
}

/// The current time as an IMF-fixdate, for the `Date` header.
pub fn now() -> String {
    format(SystemTime::now())
}

/// Formats a time as an IMF-fixdate without allocating.
#[derive(Clone, Copy, Debug)]
pub struct Display(pub SystemTime);

impl fmt::Display for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.0.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
        let days = seconds.div_euclid(86_400);
        let sod = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        write!(
            f,
            "{}, {day:02} {} {year:04} {:02}:{:02}:{:02} GMT",
            WEEKDAYS[(days + 4).rem_euclid(7) as usize],
            MONTHS[month as usize - 1],
            sod / 3600,
            sod % 3600 / 60,
            sod % 60
        )
    }
}

fn number(text: &str, digits: usize) -> Result<u32, Error> {
    if text.len() != digits || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error);
    }
    text.parse().map_err(|_| Error)
}

fn month(text: &str) -> Result<u32, Error> {
    MONTHS
        .iter()
        .position(|m| *m == text)
        .map(|i| i as u32 + 1)
        .ok_or(Error)
}

fn time_of_day(text: &str) -> Result<(u32, u32, u32), Error> {
    let mut parts = text.split(':');
    let (Some(h), Some(m), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error);
    };
    let (h, m, s) = (number(h, 2)?, number(m, 2)?, number(s, 2)?);
    // Leap seconds (60) are accepted and folded into the next second.
    if h > 23 || m > 59 || s > 60 {
        return Err(Error);
    }
    Ok((h, m, s))
}

fn build(
    year: i64,
    month: u32,
    day: u32,
    (h, m, s): (u32, u32, u32),
    weekday: Option<usize>,
) -> Result<SystemTime, Error> {
    if year < 1970 || day == 0 || day > days_in_month(year, month) {
        return Err(Error);
    }
    let days = days_from_civil(year, month, day);
    if weekday.is_some_and(|w| w != (days + 4).rem_euclid(7) as usize) {
        return Err(Error);
    }
    let seconds = days as u64 * 86_400 + u64::from(h * 3600 + m * 60 + s);
    Ok(UNIX_EPOCH + Duration::from_secs(seconds))
}

/// Parses an HTTP date in any of the three formats of RFC 9110: IMF-fixdate,
/// the obsolete RFC 850 format and C's asctime format.
///
/// The weekday must match the date. Dates before 1970 are rejected. In the
/// RFC 850 format, two-digit years from 70 to 99 mean 19xx, others 20xx.
pub fn parse(text: &str) -> Result<SystemTime, Error> {
    let text = text.trim();
    if let Some((weekday, rest)) = text.split_once(", ") {
        if let Some(index) = WEEKDAYS.iter().position(|w| *w == weekday) {
            // IMF-fixdate: Sun, 06 Nov 1994 08:49:37 GMT
            let parts: Vec<&str> = rest.split(' ').collect();
            let [day, mon, year, time, "GMT"] = parts[..] else {
                return Err(Error);
            };
            return build(
                i64::from(number(year, 4)?),
                month(mon)?,
                number(day, 2)?,
                time_of_day(time)?,
                Some(index),
            );
        }
        if let Some(index) = LONG_WEEKDAYS.iter().position(|w| *w == weekday) {
            // RFC 850: Sunday, 06-Nov-94 08:49:37 GMT
            let parts: Vec<&str> = rest.split(' ').collect();
            let [date, time, "GMT"] = parts[..] else {
                return Err(Error);
            };
            let mut fields = date.split('-');
            let (Some(day), Some(mon), Some(yy), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                return Err(Error);
            };
            let yy = i64::from(number(yy, 2)?);
            let year = if yy >= 70 { 1900 + yy } else { 2000 + yy };
            return build(
                year,
                month(mon)?,
                number(day, 2)?,
                time_of_day(time)?,
                Some(index),
            );
        }
        return Err(Error);
    }
    // asctime: Sun Nov  6 08:49:37 1994
    let weekday = text.get(..4).ok_or(Error)?;
    let index = WEEKDAYS
        .iter()
        .position(|w| format!("{w} ") == weekday)
        .ok_or(Error)?;
    let rest = &text[4..];
    let mon = rest.get(..3).ok_or(Error)?;
    let rest = rest.get(3..).ok_or(Error)?;
    let rest = rest.strip_prefix(' ').ok_or(Error)?;
    let (day, rest) = if let Some(rest) = rest.strip_prefix(' ') {
        (
            number(rest.get(..1).ok_or(Error)?, 1)?,
            rest.get(1..).ok_or(Error)?,
        )
    } else {
        (
            number(rest.get(..2).ok_or(Error)?, 2)?,
            rest.get(2..).ok_or(Error)?,
        )
    };
    let parts: Vec<&str> = rest.split(' ').collect();
    let ["", time, year] = parts[..] else {
        return Err(Error);
    };
    build(
        i64::from(number(year, 4)?),
        month(mon)?,
        day,
        time_of_day(time)?,
        Some(index),
    )
}

/// Parses a `Retry-After` value: a delay in seconds or an HTTP date.
/// Returns the time to wait, measured from `now`.
pub fn parse_retry_after(text: &str, now: SystemTime) -> Result<Duration, Error> {
    let text = text.trim();
    if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse().map(Duration::from_secs).map_err(|_| Error);
    }
    Ok(parse(text)?.duration_since(now).unwrap_or(Duration::ZERO))
}
