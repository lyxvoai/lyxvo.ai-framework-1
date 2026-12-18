// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Canonical Huffman codes: decoding tables and length-limited code building.

use crate::Error;
use crate::bits::BitReader;

const FAST_BITS: u32 = 10;

/// A canonical Huffman decoder with a lookup table for short codes.
pub(crate) struct Decoder {
    /// Entry: symbol << 4 | length, or 0 when the code is longer than FAST_BITS.
    fast: Vec<u16>,
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Decoder {
    /// Builds a decoder from code lengths (0 = unused).
    pub fn new(lengths: &[u8]) -> Result<Decoder, Error> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            counts[usize::from(len)] += 1;
        }
        counts[0] = 0;
        let mut left: i32 = 1;
        for &count in &counts[1..] {
            left = (left << 1) - i32::from(count);
            if left < 0 {
                return Err(Error::Invalid("over-subscribed Huffman code"));
            }
        }
        // Incomplete codes are accepted (the fixed distance code is one);
        // a bit pattern with no symbol fails when it is read.
        let _ = left;
        let used: u16 = counts.iter().sum();
        let mut offsets = [0u16; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len];
        }
        let mut symbols = vec![0u16; usize::from(used)];
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                symbols[usize::from(offsets[usize::from(len)])] = symbol as u16;
                offsets[usize::from(len)] += 1;
            }
        }
        // Fill the fast table with canonical codes, bit-reversed for LSB-first reading.
        let mut fast = vec![0u16; 1 << FAST_BITS];
        let mut code = 0u32;
        let mut index = 0usize;
        for len in 1..=FAST_BITS {
            for _ in 0..counts[len as usize] {
                let reversed = reverse(code, len);
                let entry = symbols[index] << 4 | len as u16;
                let mut slot = reversed as usize;
                while slot < fast.len() {
                    fast[slot] = entry;
                    slot += 1 << len;
                }
                code += 1;
                index += 1;
            }
            code <<= 1;
        }
        Ok(Decoder {
            fast,
            counts,
            symbols,
        })
    }

    pub fn decode(&self, reader: &mut BitReader<'_>) -> Result<u16, Error> {
        if let Ok(peek) = reader.peek(FAST_BITS) {
            let entry = self.fast[peek as usize];
            if entry != 0 {
                reader.consume(u32::from(entry & 0xf));
                return Ok(entry >> 4);
            }
        }
        // Slow path, one bit at a time.
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= reader.bit()? as i32;
            let count = i32::from(self.counts[len]);
            if code - first < count {
                return Ok(self.symbols[(index + code - first) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(Error::Invalid("unknown Huffman code"))
    }
}

pub(crate) fn reverse(code: u32, len: u32) -> u32 {
    code.reverse_bits() >> (32 - len)
}

/// Canonical codes (bit-reversed, ready to write) from code lengths.
pub(crate) fn codes(lengths: &[u8]) -> Vec<u32> {
    let mut counts = [0u32; 16];
    for &len in lengths {
        counts[usize::from(len)] += 1;
    }
    counts[0] = 0;
    let mut next = [0u32; 16];
    let mut code = 0;
    for len in 1..16 {
        code = (code + counts[len - 1]) << 1;
        next[len] = code;
    }
    lengths
        .iter()
        .map(|&len| {
            if len == 0 {
                0
            } else {
                let c = next[usize::from(len)];
                next[usize::from(len)] += 1;
                reverse(c, u32::from(len))
            }
        })
        .collect()
}

/// Code lengths of at most `limit` bits for the given frequencies.
///
/// Builds a Huffman tree, then rebalances over-long codes the way the
/// classic deflate encoder does, and assigns the longest codes to the least
/// frequent symbols. At least two symbols always receive a code, so every
/// code is complete.
pub(crate) fn lengths(freqs: &[u32], limit: u8) -> Vec<u8> {
    let mut freqs = freqs.to_vec();
    let mut used: Vec<usize> = (0..freqs.len()).filter(|&i| freqs[i] > 0).collect();
    while used.len() < 2 {
        let pick = (0..freqs.len()).find(|i| !used.contains(i)).unwrap_or(0);
        freqs[pick] = 1;
        used.push(pick);
        used.sort_unstable();
    }
    // Huffman tree via repeated merging of the two lightest nodes.
    let mut nodes: Vec<(u64, usize, usize)> = used
        .iter()
        .map(|&s| (u64::from(freqs[s]), usize::MAX, s))
        .collect();
    let leaves = nodes.len();
    let mut heap: std::collections::BinaryHeap<std::cmp::Reverse<(u64, usize)>> = (0..leaves)
        .map(|i| std::cmp::Reverse((nodes[i].0, i)))
        .collect();
    let mut parent = vec![usize::MAX; leaves * 2];
    while heap.len() > 1 {
        let std::cmp::Reverse((wa, a)) = heap.pop().expect("heap has two nodes");
        let std::cmp::Reverse((wb, b)) = heap.pop().expect("heap has two nodes");
        let id = nodes.len();
        nodes.push((wa + wb, a, b));
        parent[a] = id;
        parent[b] = id;
        heap.push(std::cmp::Reverse((wa + wb, id)));
    }
    let mut depth = vec![0u32; nodes.len()];
    for id in (0..nodes.len().saturating_sub(1)).rev() {
        depth[id] = depth[parent[id]] + 1;
    }
    // Count codes per length, folding over-long codes into the limit.
    let limit = usize::from(limit);
    let mut count = vec![0u32; limit + 1];
    let mut overflow = 0i64;
    for &d in &depth[..leaves] {
        let d = d as usize;
        if d > limit {
            overflow += 1;
            count[limit] += 1;
        } else {
            count[d] += 1;
        }
    }
    while overflow > 0 {
        let mut bits = limit - 1;
        while count[bits] == 0 {
            bits -= 1;
        }
        count[bits] -= 1;
        count[bits + 1] += 2;
        count[limit] -= 1;
        overflow -= 2;
    }
    // Longest codes go to the least frequent symbols.
    let mut order: Vec<usize> = used.clone();
    order.sort_by_key(|&s| (freqs[s], std::cmp::Reverse(s)));
    let mut out = vec![0u8; freqs.len()];
    let mut it = order.into_iter();
    for len in (1..=limit).rev() {
        for _ in 0..count[len] {
            if let Some(symbol) = it.next() {
                out[symbol] = len as u8;
            }
        }
    }
    out
}
