// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! zlib streams (RFC 1950), as used by `Content-Encoding: deflate`.
//!
//! ```
//! use lyxvo_ai_gzip::{zlib, Level};
//!
//! let packed = zlib::compress(b"Lyxvo.ai", Level::DEFAULT);
//! assert_eq!(zlib::decompress(&packed, 64).unwrap(), b"Lyxvo.ai");
//! ```

use crate::bits::BitWriter;
use crate::{Error, Level, adler32, deflate, inflate};

/// Compresses `data` into a zlib stream.
pub fn compress(data: &[u8], level: Level) -> Vec<u8> {
    let flevel: u16 = match level.get() {
        0 | 1 => 0,
        2..=5 => 1,
        6 => 2,
        _ => 3,
    };
    let mut header: u16 = 0x78 << 8 | flevel << 6;
    header += 31 - header % 31;
    let mut writer = BitWriter::new(header.to_be_bytes().to_vec());
    deflate::encode(&mut writer, data, level);
    let mut out = writer.finish();
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// Decompresses a zlib stream of at most `limit` output bytes.
pub fn decompress(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let header = data.get(..2).ok_or(Error::Truncated)?;
    let (cmf, flg) = (header[0], header[1]);
    if cmf & 0x0f != 8 || cmf >> 4 > 7 {
        return Err(Error::Invalid("unknown zlib compression method"));
    }
    if (u16::from(cmf) << 8 | u16::from(flg)) % 31 != 0 {
        return Err(Error::Invalid("zlib header check failed"));
    }
    if flg & 0x20 != 0 {
        return Err(Error::Invalid("preset dictionaries are not supported"));
    }
    let mut out = Vec::new();
    let used = inflate::inflate(&data[2..], &mut out, limit)?;
    let trailer = data.get(2 + used..2 + used + 4).ok_or(Error::Truncated)?;
    if u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]) != adler32(&out) {
        return Err(Error::Checksum);
    }
    if data.len() != 2 + used + 4 {
        return Err(Error::TrailingData);
    }
    Ok(out)
}
