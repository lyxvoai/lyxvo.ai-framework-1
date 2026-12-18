// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! gzip files and `Content-Encoding: gzip` bodies (RFC 1952).
//!
//! ```
//! use lyxvo_ai_gzip::{gzip, Level};
//!
//! let body = gzip::compress(b"{\"site\":\"Lyxvo.ai\"}", Level::DEFAULT);
//! assert_eq!(&body[..2], &[0x1f, 0x8b]);
//! assert_eq!(gzip::decompress(&body, 4096).unwrap(), b"{\"site\":\"Lyxvo.ai\"}");
//! ```

use crate::bits::BitWriter;
use crate::{Error, Level, deflate, inflate};
use lyxvo_ai_crc32::crc32;

const FHCRC: u8 = 1 << 1;
const FEXTRA: u8 = 1 << 2;
const FNAME: u8 = 1 << 3;
const FCOMMENT: u8 = 1 << 4;

/// Compresses `data` into a single gzip member.
///
/// The header carries no file name and a zero modification time, so the
/// same input always gives the same bytes, which keeps `ETag`s stable.
pub fn compress(data: &[u8], level: Level) -> Vec<u8> {
    let xfl = match level.get() {
        9 => 2,
        1 => 4,
        _ => 0,
    };
    let mut out = Vec::with_capacity(data.len() / 2 + 32);
    out.extend_from_slice(&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, xfl, 255]);
    let mut writer = BitWriter::new(out);
    deflate::encode(&mut writer, data, level);
    let mut out = writer.finish();
    out.extend_from_slice(&crc32(data).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

/// Decompresses gzip data of at most `limit` output bytes.
///
/// Several members one after another are joined, as RFC 1952 allows.
pub fn decompress(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut rest = data;
    loop {
        let used = member(rest, &mut out, limit)?;
        rest = &rest[used..];
        if rest.is_empty() {
            return Ok(out);
        }
        if rest.len() < 2 || rest[..2] != [0x1f, 0x8b] {
            return Err(Error::TrailingData);
        }
    }
}

fn member(data: &[u8], out: &mut Vec<u8>, limit: usize) -> Result<usize, Error> {
    let header = data.get(..10).ok_or(Error::Truncated)?;
    if header[..2] != [0x1f, 0x8b] {
        return Err(Error::Invalid("not gzip data"));
    }
    if header[2] != 8 {
        return Err(Error::Invalid("unknown gzip compression method"));
    }
    let flags = header[3];
    if flags & 0xe0 != 0 {
        return Err(Error::Invalid("reserved gzip flags set"));
    }
    let mut pos = 10;
    if flags & FEXTRA != 0 {
        let len = data.get(pos..pos + 2).ok_or(Error::Truncated)?;
        pos += 2 + usize::from(u16::from_le_bytes([len[0], len[1]]));
    }
    for flag in [FNAME, FCOMMENT] {
        if flags & flag != 0 {
            let end = data
                .get(pos..)
                .ok_or(Error::Truncated)?
                .iter()
                .position(|&b| b == 0)
                .ok_or(Error::Truncated)?;
            pos += end + 1;
        }
    }
    if flags & FHCRC != 0 {
        let stored = data.get(pos..pos + 2).ok_or(Error::Truncated)?;
        if u16::from_le_bytes([stored[0], stored[1]]) != crc32(&data[..pos]) as u16 {
            return Err(Error::Checksum);
        }
        pos += 2;
    }
    let body = data.get(pos..).ok_or(Error::Truncated)?;
    let start = out.len();
    let remaining = limit.saturating_sub(start);
    let used = inflate::inflate(body, out, remaining)?;
    pos += used;
    let trailer = data.get(pos..pos + 8).ok_or(Error::Truncated)?;
    let crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let size = u32::from_le_bytes([trailer[4], trailer[5], trailer[6], trailer[7]]);
    let produced = &out[start..];
    if crc != crc32(produced) || size != produced.len() as u32 {
        return Err(Error::Checksum);
    }
    Ok(pos + 8)
}
