// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Date-time values.

use std::fmt;

/// Which of the four TOML date-time forms a value uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatetimeKind {
    /// `1979-05-27T07:32:00Z` or with an offset such as `+07:00`.
    OffsetDateTime,
    /// `1979-05-27T07:32:00`
    LocalDateTime,
    /// `1979-05-27`
    LocalDate,
    /// `07:32:00`
    LocalTime,
}

/// A validated TOML date-time, kept as written (with `T` as the separator).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datetime {
    text: String,
    kind: DatetimeKind,
}

impl Datetime {
    /// The form of this value.
    pub fn kind(&self) -> DatetimeKind {
        self.kind
    }

    /// The value as RFC 3339 / TOML text.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The `(year, month, day)` if the value has a date.
    pub fn date(&self) -> Option<(u16, u8, u8)> {
        if self.kind == DatetimeKind::LocalTime {
            return None;
        }
        let t = &self.text;
        Some((
            t[0..4].parse().ok()?,
            t[5..7].parse().ok()?,
            t[8..10].parse().ok()?,
        ))
    }

    /// The `(hour, minute, second)` if the value has a time.
    pub fn time(&self) -> Option<(u8, u8, u8)> {
        let start = match self.kind {
            DatetimeKind::LocalDate => return None,
            DatetimeKind::LocalTime => 0,
            _ => 11,
        };
        let t = &self.text[start..];
        Some((
            t[0..2].parse().ok()?,
            t[3..5].parse().ok()?,
            t[6..8].parse().ok()?,
        ))
    }

    /// Parses one of the four forms. A space may separate date and time.
    pub fn parse(text: &str) -> Option<Datetime> {
        let b = text.as_bytes();
        let num = |r: std::ops::Range<usize>, max: u32| -> Option<u32> {
            let s = b.get(r)?;
            if !s.iter().all(u8::is_ascii_digit) {
                return None;
            }
            let v = std::str::from_utf8(s).ok()?.parse::<u32>().ok()?;
            (v <= max).then_some(v)
        };
        let time_at = |start: usize| -> Option<usize> {
            num(start..start + 2, 23)?;
            (b.get(start + 2) == Some(&b':')).then_some(())?;
            num(start + 3..start + 5, 59)?;
            (b.get(start + 5) == Some(&b':')).then_some(())?;
            num(start + 6..start + 8, 60)?;
            let mut end = start + 8;
            if b.get(end) == Some(&b'.') {
                let digits = b[end + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_digit())
                    .count();
                if digits == 0 {
                    return None;
                }
                end += 1 + digits;
            }
            Some(end)
        };
        if b.len() >= 8 && b[2] == b':' {
            let end = time_at(0)?;
            return (end == b.len()).then(|| Datetime {
                text: text.to_owned(),
                kind: DatetimeKind::LocalTime,
            });
        }
        let year = num(0..4, 9999)?;
        (b.get(4) == Some(&b'-')).then_some(())?;
        let month = num(5..7, 12)?;
        (b.get(7) == Some(&b'-')).then_some(())?;
        let day = num(8..10, 31)?;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if month == 0 || day == 0 || day > days[month as usize - 1] {
            return None;
        }
        if b.len() == 10 {
            return Some(Datetime {
                text: text.to_owned(),
                kind: DatetimeKind::LocalDate,
            });
        }
        if !matches!(b[10], b'T' | b't' | b' ') {
            return None;
        }
        let end = time_at(11)?;
        let mut normalized = text.to_owned();
        normalized.replace_range(10..11, "T");
        let kind = match &b[end..] {
            [] => DatetimeKind::LocalDateTime,
            [b'Z' | b'z'] => {
                normalized.replace_range(end.., "Z");
                DatetimeKind::OffsetDateTime
            }
            [b'+' | b'-', ..] if b.len() == end + 6 => {
                num(end + 1..end + 3, 23)?;
                (b[end + 3] == b':').then_some(())?;
                num(end + 4..end + 6, 59)?;
                DatetimeKind::OffsetDateTime
            }
            _ => return None,
        };
        Some(Datetime {
            text: normalized,
            kind,
        })
    }
}

impl fmt::Display for Datetime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
