// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Bit-level reading and writing, least significant bit first.

use crate::Error;

pub(crate) struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    count: u32,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        BitReader {
            data,
            pos: 0,
            buf: 0,
            count: 0,
        }
    }

    fn refill(&mut self) {
        while self.count <= 56 {
            match self.data.get(self.pos) {
                Some(&byte) => {
                    self.buf |= u64::from(byte) << self.count;
                    self.pos += 1;
                    self.count += 8;
                }
                None => break,
            }
        }
    }

    pub fn bits(&mut self, n: u32) -> Result<u32, Error> {
        if n == 0 {
            return Ok(0);
        }
        if self.count < n {
            self.refill();
            if self.count < n {
                return Err(Error::Truncated);
            }
        }
        let value = (self.buf & ((1u64 << n) - 1)) as u32;
        self.buf >>= n;
        self.count -= n;
        Ok(value)
    }

    /// Returns the next `n` bits without consuming them; fails if fewer remain.
    pub fn peek(&mut self, n: u32) -> Result<u32, Error> {
        if self.count < n {
            self.refill();
            if self.count < n {
                return Err(Error::Truncated);
            }
        }
        Ok((self.buf & ((1u64 << n) - 1)) as u32)
    }

    pub fn consume(&mut self, n: u32) {
        self.buf >>= n;
        self.count -= n;
    }

    pub fn bit(&mut self) -> Result<u32, Error> {
        self.bits(1)
    }

    /// Drops bits up to the next byte boundary.
    pub fn align(&mut self) {
        let drop = self.count % 8;
        self.buf >>= drop;
        self.count -= drop;
    }

    /// Reads whole bytes after [`BitReader::align`].
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], Error> {
        // Return buffered whole bytes to the slice first.
        let buffered = (self.count / 8) as usize;
        self.pos -= buffered;
        self.buf = 0;
        self.count = 0;
        let out = self
            .data
            .get(self.pos..self.pos + n)
            .ok_or(Error::Truncated)?;
        self.pos += n;
        Ok(out)
    }

    /// The byte offset just after the last bit consumed (after aligning).
    pub fn byte_position(&self) -> usize {
        self.pos - (self.count / 8) as usize
    }
}

pub(crate) struct BitWriter {
    pub out: Vec<u8>,
    buf: u64,
    count: u32,
}

impl BitWriter {
    pub fn new(out: Vec<u8>) -> Self {
        BitWriter {
            out,
            buf: 0,
            count: 0,
        }
    }

    pub fn bits(&mut self, value: u32, n: u32) {
        debug_assert!(n <= 32);
        self.buf |= u64::from(value) << self.count;
        self.count += n;
        while self.count >= 8 {
            self.out.push(self.buf as u8);
            self.buf >>= 8;
            self.count -= 8;
        }
    }

    pub fn align(&mut self) {
        if self.count > 0 {
            self.out.push(self.buf as u8);
            self.buf = 0;
            self.count = 0;
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.align();
        self.out
    }
}
