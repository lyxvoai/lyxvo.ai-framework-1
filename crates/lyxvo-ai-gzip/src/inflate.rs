// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Deflate decoding (RFC 1951) with an output limit.

use crate::Error;
use crate::bits::BitReader;
use crate::huffman::Decoder;

pub(crate) const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
pub(crate) const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
pub(crate) const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
pub(crate) const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// The order code-length code lengths are stored in.
pub(crate) const CLEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

pub(crate) fn fixed_lengths() -> ([u8; 288], [u8; 30]) {
    let mut lit = [0u8; 288];
    lit[..144].fill(8);
    lit[144..256].fill(9);
    lit[256..280].fill(7);
    lit[280..].fill(8);
    (lit, [5u8; 30])
}

/// Decodes a raw deflate stream from `data`, appending to `out`.
///
/// Returns the number of input bytes consumed. Fails with
/// [`Error::TooLarge`] as soon as `out` would grow past `limit` bytes.
pub(crate) fn inflate(data: &[u8], out: &mut Vec<u8>, limit: usize) -> Result<usize, Error> {
    let start = out.len();
    let mut reader = BitReader::new(data);
    loop {
        let last = reader.bit()? == 1;
        match reader.bits(2)? {
            0 => {
                reader.align();
                let header = reader.bytes(4)?;
                let len = u16::from_le_bytes([header[0], header[1]]);
                let nlen = u16::from_le_bytes([header[2], header[3]]);
                if len != !nlen {
                    return Err(Error::Invalid("stored block length check failed"));
                }
                let bytes = reader.bytes(usize::from(len))?;
                if out.len() - start + bytes.len() > limit {
                    return Err(Error::TooLarge);
                }
                out.extend_from_slice(bytes);
            }
            1 => {
                let (lit, dist) = fixed_lengths();
                let lit = Decoder::new(&lit)?;
                let dist = Decoder::new(&dist)?;
                codes(&mut reader, &lit, &dist, out, start, limit)?;
            }
            2 => {
                let (lit, dist) = dynamic(&mut reader)?;
                codes(&mut reader, &lit, &dist, out, start, limit)?;
            }
            _ => return Err(Error::Invalid("reserved block type")),
        }
        if last {
            reader.align();
            return Ok(reader.byte_position());
        }
    }
}

fn dynamic(reader: &mut BitReader<'_>) -> Result<(Decoder, Decoder), Error> {
    let nlen = reader.bits(5)? as usize + 257;
    let ndist = reader.bits(5)? as usize + 1;
    let ncode = reader.bits(4)? as usize + 4;
    if nlen > 286 || ndist > 30 {
        return Err(Error::Invalid("too many length or distance codes"));
    }
    let mut clens = [0u8; 19];
    for &index in &CLEN_ORDER[..ncode] {
        clens[index] = reader.bits(3)? as u8;
    }
    let clen = Decoder::new(&clens)?;
    let mut lengths = [0u8; 316];
    let mut index = 0;
    while index < nlen + ndist {
        let symbol = clen.decode(reader)?;
        if symbol < 16 {
            lengths[index] = symbol as u8;
            index += 1;
            continue;
        }
        let (value, repeat) = match symbol {
            16 => {
                if index == 0 {
                    return Err(Error::Invalid("repeat with no previous length"));
                }
                (lengths[index - 1], 3 + reader.bits(2)? as usize)
            }
            17 => (0, 3 + reader.bits(3)? as usize),
            _ => (0, 11 + reader.bits(7)? as usize),
        };
        if index + repeat > nlen + ndist {
            return Err(Error::Invalid("code lengths overflow"));
        }
        lengths[index..index + repeat].fill(value);
        index += repeat;
    }
    if lengths[256] == 0 {
        return Err(Error::Invalid("missing end-of-block code"));
    }
    let lit = Decoder::new(&lengths[..nlen])?;
    let dist = Decoder::new(&lengths[nlen..nlen + ndist])?;
    Ok((lit, dist))
}

fn codes(
    reader: &mut BitReader<'_>,
    lit: &Decoder,
    dist: &Decoder,
    out: &mut Vec<u8>,
    start: usize,
    limit: usize,
) -> Result<(), Error> {
    loop {
        let symbol = lit.decode(reader)?;
        if symbol < 256 {
            if out.len() - start >= limit {
                return Err(Error::TooLarge);
            }
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            return Ok(());
        }
        let symbol = usize::from(symbol - 257);
        if symbol >= 29 {
            return Err(Error::Invalid("invalid length symbol"));
        }
        let len = usize::from(LENGTH_BASE[symbol])
            + reader.bits(u32::from(LENGTH_EXTRA[symbol]))? as usize;
        let symbol = usize::from(dist.decode(reader)?);
        if symbol >= 30 {
            return Err(Error::Invalid("invalid distance symbol"));
        }
        let distance =
            usize::from(DIST_BASE[symbol]) + reader.bits(u32::from(DIST_EXTRA[symbol]))? as usize;
        if distance > out.len() - start {
            return Err(Error::Invalid("distance too far back"));
        }
        if out.len() - start + len > limit {
            return Err(Error::TooLarge);
        }
        let from = out.len() - distance;
        if distance >= len {
            out.extend_from_within(from..from + len);
        } else {
            for i in 0..len {
                let byte = out[from + i];
                out.push(byte);
            }
        }
    }
}
