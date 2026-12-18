// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Raw deflate streams (RFC 1951), with no header or checksum.
//!
//! ```
//! use lyxvo_ai_gzip::{deflate, Level};
//!
//! let packed = deflate::compress(b"Lyxvo.ai Lyxvo.ai Lyxvo.ai", Level::BEST);
//! assert_eq!(deflate::decompress(&packed, 1024).unwrap(), b"Lyxvo.ai Lyxvo.ai Lyxvo.ai");
//! ```

use crate::bits::BitWriter;
use crate::huffman;
use crate::inflate::{self, CLEN_ORDER, DIST_BASE, DIST_EXTRA, LENGTH_BASE, LENGTH_EXTRA};
use crate::{Error, Level};

const WINDOW: usize = 1 << 15;
const HASH_BITS: u32 = 15;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const BLOCK_TOKENS: usize = 1 << 14;
const MAX_STORED: usize = 65535;

/// Compresses `data` into a raw deflate stream.
pub fn compress(data: &[u8], level: Level) -> Vec<u8> {
    let mut writer = BitWriter::new(Vec::with_capacity(data.len() / 2 + 64));
    encode(&mut writer, data, level);
    writer.finish()
}

/// Decompresses a raw deflate stream of at most `limit` output bytes.
///
/// Bytes after the end of the stream are an error.
pub fn decompress(data: &[u8], limit: usize) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let used = inflate::inflate(data, &mut out, limit)?;
    if used != data.len() {
        return Err(Error::TrailingData);
    }
    Ok(out)
}

/// One LZ77 step: a literal (`len == 0`, `dist` holds the byte) or a match.
#[derive(Clone, Copy)]
struct Token {
    len: u16,
    dist: u16,
}

struct Settings {
    chain: usize,
    nice: usize,
    lazy: bool,
}

fn settings(level: Level) -> Settings {
    let (chain, nice, lazy) = match level.get() {
        1 => (4, 8, false),
        2 => (8, 16, false),
        3 => (32, 32, false),
        4 => (16, 16, true),
        5 => (32, 32, true),
        6 => (128, 128, true),
        7 => (256, 128, true),
        8 => (1024, 258, true),
        _ => (4096, 258, true),
    };
    Settings { chain, nice, lazy }
}

pub(crate) fn encode(writer: &mut BitWriter, data: &[u8], level: Level) {
    if level.get() == 0 {
        stored(writer, data, true);
        return;
    }
    let settings = settings(level);
    let mut finder = Finder::new();
    let mut tokens: Vec<Token> = Vec::with_capacity(BLOCK_TOKENS + 2);
    let mut block_start = 0;
    let mut pos = 0;
    // A match found one byte back, waiting to see if the next byte does better.
    let mut pending: Option<(usize, usize)> = None;
    while pos < data.len() {
        finder.insert(data, pos);
        let found = finder.longest(data, pos, &settings);
        match pending.take() {
            Some((plen, pdist)) if found.0 <= plen => {
                tokens.push(Token {
                    len: plen as u16,
                    dist: pdist as u16,
                });
                // The previous position is already inserted; insert the rest of the match.
                for p in pos + 1..pos - 1 + plen {
                    finder.insert(data, p);
                }
                pos = pos - 1 + plen;
            }
            Some(_) => {
                tokens.push(Token {
                    len: 0,
                    dist: u16::from(data[pos - 1]),
                });
                pending = Some(found);
                pos += 1;
            }
            None if found.0 >= MIN_MATCH => {
                if settings.lazy && found.0 < settings.nice {
                    pending = Some(found);
                    pos += 1;
                } else {
                    tokens.push(Token {
                        len: found.0 as u16,
                        dist: found.1 as u16,
                    });
                    for p in pos + 1..pos + found.0 {
                        finder.insert(data, p);
                    }
                    pos += found.0;
                }
            }
            None => {
                tokens.push(Token {
                    len: 0,
                    dist: u16::from(data[pos]),
                });
                pos += 1;
            }
        }
        if tokens.len() >= BLOCK_TOKENS && pending.is_none() {
            block(writer, &tokens, &data[block_start..pos], false);
            tokens.clear();
            block_start = pos;
        }
    }
    if let Some((len, dist)) = pending {
        // Only reachable when the match ends exactly at the end of the input.
        tokens.push(Token {
            len: len as u16,
            dist: dist as u16,
        });
        pos = pos - 1 + len;
    }
    debug_assert_eq!(pos, data.len());
    block(writer, &tokens, &data[block_start..], true);
}

struct Finder {
    head: Vec<u32>,
    prev: Vec<u32>,
}

impl Finder {
    fn new() -> Finder {
        Finder {
            head: vec![0; 1 << HASH_BITS],
            prev: vec![0; WINDOW],
        }
    }

    fn hash(data: &[u8], pos: usize) -> usize {
        let value =
            u32::from(data[pos]) << 16 | u32::from(data[pos + 1]) << 8 | u32::from(data[pos + 2]);
        (value.wrapping_mul(0x9E37_79B1) >> (32 - HASH_BITS)) as usize
    }

    fn insert(&mut self, data: &[u8], pos: usize) {
        if pos + MIN_MATCH > data.len() {
            return;
        }
        let h = Self::hash(data, pos);
        // Positions are stored plus one so that zero means "none".
        self.prev[pos % WINDOW] = self.head[h];
        self.head[h] = pos as u32 + 1;
    }

    /// The longest earlier match for `pos` as (length, distance); length 0 if none.
    fn longest(&self, data: &[u8], pos: usize, settings: &Settings) -> (usize, usize) {
        if pos + MIN_MATCH > data.len() {
            return (0, 0);
        }
        let max = (data.len() - pos).min(MAX_MATCH);
        let mut best = (0, 0);
        let mut candidate = self.prev[pos % WINDOW] as usize;
        let mut chain = settings.chain;
        while candidate > 0 && chain > 0 {
            let at = candidate - 1;
            if at >= pos || pos - at > WINDOW - 1 {
                break;
            }
            if data[at + best.0.min(max - 1)] == data[pos + best.0.min(max - 1)] {
                let len = data[at..at + max]
                    .iter()
                    .zip(&data[pos..pos + max])
                    .take_while(|(a, b)| a == b)
                    .count();
                if len > best.0 {
                    best = (len, pos - at);
                    if len >= settings.nice || len == max {
                        break;
                    }
                }
            }
            let next = self.prev[at % WINDOW] as usize;
            if next >= candidate {
                break;
            }
            candidate = next;
            chain -= 1;
        }
        if best.0 < MIN_MATCH { (0, 0) } else { best }
    }
}

fn length_symbol(len: usize) -> usize {
    LENGTH_BASE.partition_point(|&base| usize::from(base) <= len) - 1
}

fn dist_symbol(dist: usize) -> usize {
    DIST_BASE.partition_point(|&base| usize::from(base) <= dist) - 1
}

fn stored(writer: &mut BitWriter, data: &[u8], last: bool) {
    let mut chunks = data.chunks(MAX_STORED).peekable();
    if chunks.peek().is_none() {
        writer.bits(u32::from(last), 3);
        writer.align();
        writer.bits(0xffff_0000, 32);
        return;
    }
    while let Some(chunk) = chunks.next() {
        let final_chunk = last && chunks.peek().is_none();
        writer.bits(u32::from(final_chunk), 3);
        writer.align();
        let len = chunk.len() as u32;
        writer.bits(len | (!len & 0xffff) << 16, 32);
        writer.out.extend_from_slice(chunk);
    }
}

/// Run-length coded code lengths: (symbol, extra bits value).
fn rle(lengths: &[u8]) -> Vec<(u8, u8)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lengths.len() {
        let value = lengths[i];
        let run = lengths[i..].iter().take_while(|&&l| l == value).count();
        if value == 0 && run >= 3 {
            let take = run.min(138);
            if take >= 11 {
                out.push((18, (take - 11) as u8));
            } else {
                out.push((17, (take - 3) as u8));
            }
            i += take;
        } else if value != 0 && run >= 4 {
            out.push((value, 0));
            let take = (run - 1).min(6);
            out.push((16, (take - 3) as u8));
            i += 1 + take;
        } else {
            out.push((value, 0));
            i += 1;
        }
    }
    out
}

fn extra_bits(symbol: u8) -> u32 {
    match symbol {
        16 => 2,
        17 => 3,
        18 => 7,
        _ => 0,
    }
}

fn block(writer: &mut BitWriter, tokens: &[Token], raw: &[u8], last: bool) {
    let mut lit_freq = [0u32; 286];
    let mut dist_freq = [0u32; 30];
    let mut extra = 0u64;
    for token in tokens {
        if token.len == 0 {
            lit_freq[usize::from(token.dist)] += 1;
        } else {
            let ls = length_symbol(usize::from(token.len));
            let ds = dist_symbol(usize::from(token.dist));
            lit_freq[257 + ls] += 1;
            dist_freq[ds] += 1;
            extra += u64::from(LENGTH_EXTRA[ls]) + u64::from(DIST_EXTRA[ds]);
        }
    }
    lit_freq[256] = 1;

    let cost = |lit: &[u8], dist: &[u8]| -> u64 {
        let a: u64 = lit_freq
            .iter()
            .zip(lit)
            .map(|(&f, &l)| u64::from(f) * u64::from(l))
            .sum();
        let b: u64 = dist_freq
            .iter()
            .zip(dist)
            .map(|(&f, &l)| u64::from(f) * u64::from(l))
            .sum();
        a + b + extra
    };

    // Dynamic tree.
    let lit_len = huffman::lengths(&lit_freq, 15);
    let dist_len = huffman::lengths(&dist_freq, 15);
    let hlit = (257..=286)
        .rev()
        .find(|&n| lit_len[n - 1] != 0)
        .unwrap_or(257)
        .max(257);
    let hdist = (1..=30).rev().find(|&n| dist_len[n - 1] != 0).unwrap_or(1);
    let mut all = lit_len[..hlit].to_vec();
    all.extend_from_slice(&dist_len[..hdist]);
    let runs = rle(&all);
    let mut clen_freq = [0u32; 19];
    for &(symbol, _) in &runs {
        clen_freq[usize::from(symbol)] += 1;
    }
    let clen_len = huffman::lengths(&clen_freq, 7);
    let hclen = (4..=19)
        .rev()
        .find(|&n| clen_len[CLEN_ORDER[n - 1]] != 0)
        .unwrap_or(4);
    let header: u64 = 14
        + 3 * hclen as u64
        + runs
            .iter()
            .map(|&(s, _)| u64::from(clen_len[usize::from(s)]) + u64::from(extra_bits(s)))
            .sum::<u64>();
    let dynamic_cost = 3 + header + cost(&lit_len, &dist_len);

    let (fixed_lit, fixed_dist) = inflate::fixed_lengths();
    let fixed_cost = 3 + cost(&fixed_lit, &fixed_dist);
    let stored_cost = (raw.len() as u64 + 5 * raw.len().div_ceil(MAX_STORED).max(1) as u64) * 8 + 7;

    if stored_cost <= fixed_cost.min(dynamic_cost) {
        stored(writer, raw, last);
    } else if fixed_cost <= dynamic_cost {
        writer.bits(u32::from(last) | 1 << 1, 3);
        symbols(writer, tokens, &fixed_lit, &fixed_dist);
    } else {
        writer.bits(u32::from(last) | 2 << 1, 3);
        writer.bits((hlit - 257) as u32, 5);
        writer.bits((hdist - 1) as u32, 5);
        writer.bits((hclen - 4) as u32, 4);
        for &index in &CLEN_ORDER[..hclen] {
            writer.bits(u32::from(clen_len[index]), 3);
        }
        let clen_codes = huffman::codes(&clen_len);
        for &(symbol, value) in &runs {
            let s = usize::from(symbol);
            writer.bits(clen_codes[s], u32::from(clen_len[s]));
            writer.bits(u32::from(value), extra_bits(symbol));
        }
        symbols(writer, tokens, &lit_len, &dist_len);
    }
}

fn symbols(writer: &mut BitWriter, tokens: &[Token], lit_len: &[u8], dist_len: &[u8]) {
    let lit_codes = huffman::codes(lit_len);
    let dist_codes = huffman::codes(dist_len);
    for token in tokens {
        if token.len == 0 {
            let s = usize::from(token.dist);
            writer.bits(lit_codes[s], u32::from(lit_len[s]));
        } else {
            let len = usize::from(token.len);
            let dist = usize::from(token.dist);
            let ls = length_symbol(len);
            writer.bits(lit_codes[257 + ls], u32::from(lit_len[257 + ls]));
            writer.bits(
                (len - usize::from(LENGTH_BASE[ls])) as u32,
                u32::from(LENGTH_EXTRA[ls]),
            );
            let ds = dist_symbol(dist);
            writer.bits(dist_codes[ds], u32::from(dist_len[ds]));
            writer.bits(
                (dist - usize::from(DIST_BASE[ds])) as u32,
                u32::from(DIST_EXTRA[ds]),
            );
        }
    }
    writer.bits(lit_codes[256], u32::from(lit_len[256]));
}
