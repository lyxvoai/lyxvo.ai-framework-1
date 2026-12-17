// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Text and JSON line output.

use std::fmt::{Display, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Level;

/// The output format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// `time LEVEL target: message key=value`, readable in a terminal.
    Text,
    /// One JSON object per line, for log collectors.
    Json,
}

/// Formats a time as RFC 3339 in UTC with milliseconds, such as
/// `2026-12-17T16:30:00.123Z`.
pub fn rfc3339(time: SystemTime) -> String {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (proleptic Gregorian).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        since.subsec_millis()
    )
}

fn text_value(out: &mut String, value: &str) {
    let plain = !value.is_empty()
        && value
            .chars()
            .all(|c| !c.is_whitespace() && !c.is_control() && c != '"' && c != '=');
    if plain {
        out.push_str(value);
    } else {
        lyxvo_ai_json::write_string(out, value);
    }
}

pub(crate) fn render(
    format: Format,
    time: SystemTime,
    level: Level,
    target: &str,
    message: &dyn Display,
    fields: &[(&str, &dyn Display)],
) -> String {
    let mut out = String::with_capacity(128);
    let message = message.to_string();
    match format {
        Format::Text => {
            let _ = write!(out, "{} {} {target}: ", rfc3339(time), level.label());
            for c in message.chars() {
                match c {
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c if c.is_control() && c != '\t' => {
                        let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
                    }
                    c => out.push(c),
                }
            }
            for (key, value) in fields {
                out.push(' ');
                out.push_str(key);
                out.push('=');
                text_value(&mut out, &value.to_string());
            }
        }
        Format::Json => {
            out.push_str("{\"time\":\"");
            out.push_str(&rfc3339(time));
            out.push_str("\",\"level\":\"");
            out.push_str(level.as_str());
            out.push_str("\",\"target\":");
            lyxvo_ai_json::write_string(&mut out, target);
            out.push_str(",\"message\":");
            lyxvo_ai_json::write_string(&mut out, &message);
            for (key, value) in fields {
                out.push(',');
                lyxvo_ai_json::write_string(&mut out, key);
                out.push(':');
                lyxvo_ai_json::write_string(&mut out, &value.to_string());
            }
            out.push('}');
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn rfc3339_dates() {
        let at = |s: u64, ms: u64| UNIX_EPOCH + Duration::from_millis(s * 1000 + ms);
        assert_eq!(rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        assert_eq!(rfc3339(at(784_111_777, 5)), "1994-11-06T08:49:37.005Z");
        assert_eq!(rfc3339(at(951_782_400, 0)), "2000-02-29T00:00:00.000Z");
        assert_eq!(rfc3339(at(1_798_761_599, 999)), "2026-12-31T23:59:59.999Z");
        assert_eq!(rfc3339(at(4_107_542_400, 0)), "2100-03-01T00:00:00.000Z");
    }

    #[test]
    fn text_and_json_lines() {
        let time = UNIX_EPOCH;
        let text = render(
            Format::Text,
            time,
            Level::Warn,
            "shop",
            &"low stock\nnow",
            &[("sku", &"A-1"), ("note", &"two words"), ("count", &3)],
        );
        assert_eq!(
            text,
            "1970-01-01T00:00:00.000Z WARN  shop: low stock\\nnow sku=A-1 note=\"two words\" count=3\n"
        );
        let json = render(
            Format::Json,
            time,
            Level::Error,
            "shop",
            &"say \"hi\"",
            &[("n", &1)],
        );
        assert_eq!(
            json,
            "{\"time\":\"1970-01-01T00:00:00.000Z\",\"level\":\"error\",\"target\":\"shop\",\"message\":\"say \\\"hi\\\"\",\"n\":\"1\"}\n"
        );
        assert!(lyxvo_ai_json::parse(json.trim_end()).is_ok());
    }
}
