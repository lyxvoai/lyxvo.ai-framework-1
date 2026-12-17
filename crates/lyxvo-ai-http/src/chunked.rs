// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The chunked transfer coding.

use crate::error::{Error, ErrorKind};

/// Longest chunk extension accepted per chunk, in bytes.
const MAX_EXTENSION_BYTES: usize = 1024;
/// Largest trailer section accepted, in bytes.
const MAX_TRAILER_BYTES: usize = 8 * 1024;
/// A chunk size has at most 16 hex digits (64 bits).
const MAX_SIZE_DIGITS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Reading hex digits of the chunk size.
    Size { size: u64, digits: usize },
    /// Spaces or tabs after the size.
    SizeSpace { size: u64 },
    /// Inside a chunk extension, which is ignored.
    Extension { size: u64, length: usize },
    /// Expecting the LF that ends the size line.
    SizeLf { size: u64 },
    /// Reading chunk data.
    Data { remaining: u64 },
    /// Expecting the CR after chunk data.
    DataCr,
    /// Expecting the LF after chunk data.
    DataLf,
    /// At the start of a trailer line, or the final blank line.
    TrailerStart,
    /// Inside a trailer line, which is ignored.
    TrailerLine,
    /// Expecting the LF that ends a trailer line.
    TrailerLf,
    /// Expecting the LF of the final blank line.
    EndLf,
    /// The body is complete.
    Done,
}

/// Decodes a chunked body incrementally.
///
/// Feed it bytes as they arrive; it appends the decoded data to an
/// output buffer and stops at the end of the body, so bytes of a
/// following pipelined request are left untouched. Chunk extensions and
/// trailers are validated and ignored.
///
/// ```
/// use lyxvo_ai_http::ChunkedDecoder;
///
/// let mut decoder = ChunkedDecoder::new();
/// let mut body = Vec::new();
/// let used = decoder.decode(b"5\r\nhello\r\n0\r\n\r\nGET", &mut body).unwrap();
/// assert_eq!(body, b"hello");
/// assert!(decoder.is_done());
/// assert_eq!(used, 15);
/// ```
#[derive(Debug, Clone)]
pub struct ChunkedDecoder {
    state: State,
    total: u64,
    limit: Option<u64>,
    trailer_bytes: usize,
}

impl Default for ChunkedDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkedDecoder {
    /// A decoder with no body size limit.
    pub fn new() -> Self {
        ChunkedDecoder {
            state: State::Size { size: 0, digits: 0 },
            total: 0,
            limit: None,
            trailer_bytes: 0,
        }
    }

    /// A decoder that fails with [`ErrorKind::BodyTooLarge`] once the
    /// decoded body would exceed `limit` bytes.
    pub fn with_limit(limit: u64) -> Self {
        ChunkedDecoder {
            limit: Some(limit),
            ..Self::new()
        }
    }

    /// Returns `true` once the whole body, trailers included, was read.
    pub fn is_done(&self) -> bool {
        self.state == State::Done
    }

    /// Decoded bytes so far.
    pub fn decoded_len(&self) -> u64 {
        self.total
    }

    /// Decodes as much of `input` as possible, appending data to `out`.
    /// Returns how many input bytes were used. Stops at the end of the
    /// body; the rest of `input` belongs to whatever follows.
    pub fn decode(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<usize, Error> {
        let invalid = || Error::new(ErrorKind::InvalidChunk);
        let mut index = 0;
        while index < input.len() {
            let byte = input[index];
            self.state = match self.state {
                State::Size { size, digits } => match byte {
                    b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => {
                        if digits == MAX_SIZE_DIGITS {
                            return Err(invalid());
                        }
                        let value = u64::from(match byte {
                            b'0'..=b'9' => byte - b'0',
                            b'a'..=b'f' => byte - b'a' + 10,
                            _ => byte - b'A' + 10,
                        });
                        State::Size {
                            size: (size << 4) | value,
                            digits: digits + 1,
                        }
                    }
                    _ if digits == 0 => return Err(invalid()),
                    b' ' | b'\t' => State::SizeSpace { size },
                    b';' => State::Extension { size, length: 0 },
                    b'\r' => State::SizeLf { size },
                    _ => return Err(invalid()),
                },
                State::SizeSpace { size } => match byte {
                    b' ' | b'\t' => State::SizeSpace { size },
                    b';' => State::Extension { size, length: 0 },
                    b'\r' => State::SizeLf { size },
                    _ => return Err(invalid()),
                },
                State::Extension { size, length } => match byte {
                    b'\r' => State::SizeLf { size },
                    b'\t' | 0x20..=0x7e | 0x80..=0xff => {
                        if length == MAX_EXTENSION_BYTES {
                            return Err(invalid());
                        }
                        State::Extension {
                            size,
                            length: length + 1,
                        }
                    }
                    _ => return Err(invalid()),
                },
                State::SizeLf { size } => match byte {
                    b'\n' if size == 0 => State::TrailerStart,
                    b'\n' => {
                        let total = self.total.checked_add(size).ok_or_else(invalid)?;
                        if self.limit.is_some_and(|limit| total > limit) {
                            return Err(Error::new(ErrorKind::BodyTooLarge));
                        }
                        State::Data { remaining: size }
                    }
                    _ => return Err(invalid()),
                },
                State::Data { remaining } => {
                    let available = (input.len() - index) as u64;
                    let take = remaining.min(available) as usize;
                    out.extend_from_slice(&input[index..index + take]);
                    self.total += take as u64;
                    index += take;
                    let remaining = remaining - take as u64;
                    self.state = if remaining == 0 {
                        State::DataCr
                    } else {
                        State::Data { remaining }
                    };
                    continue;
                }
                State::DataCr => match byte {
                    b'\r' => State::DataLf,
                    _ => return Err(invalid()),
                },
                State::DataLf => match byte {
                    b'\n' => State::Size { size: 0, digits: 0 },
                    _ => return Err(invalid()),
                },
                State::TrailerStart => match byte {
                    b'\r' => State::EndLf,
                    b'\n' => return Err(invalid()),
                    _ => {
                        self.count_trailer()?;
                        State::TrailerLine
                    }
                },
                State::TrailerLine => match byte {
                    b'\r' => State::TrailerLf,
                    b'\n' | 0x00..=0x08 | 0x0a..=0x1f | 0x7f => return Err(invalid()),
                    _ => {
                        self.count_trailer()?;
                        State::TrailerLine
                    }
                },
                State::TrailerLf => match byte {
                    b'\n' => State::TrailerStart,
                    _ => return Err(invalid()),
                },
                State::EndLf => match byte {
                    b'\n' => {
                        index += 1;
                        self.state = State::Done;
                        return Ok(index);
                    }
                    _ => return Err(invalid()),
                },
                State::Done => return Ok(index),
            };
            index += 1;
        }
        Ok(index)
    }

    fn count_trailer(&mut self) -> Result<(), Error> {
        self.trailer_bytes += 1;
        if self.trailer_bytes > MAX_TRAILER_BYTES {
            return Err(Error::new(ErrorKind::InvalidChunk));
        }
        Ok(())
    }
}

/// Appends `data` as one chunk. Empty data writes nothing, because an
/// empty chunk would end the body; use [`encode_last_chunk`] for that.
pub fn encode_chunk(data: &[u8], out: &mut Vec<u8>) {
    if data.is_empty() {
        return;
    }
    out.extend_from_slice(format!("{:x}\r\n", data.len()).as_bytes());
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
}

/// Appends the last chunk, which ends a chunked body.
pub fn encode_last_chunk(out: &mut Vec<u8>) {
    out.extend_from_slice(b"0\r\n\r\n");
}
