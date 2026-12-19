// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Single frames (RFC 6455, section 5).

use crate::Error;

/// What a frame carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Opcode {
    /// The next part of a fragmented message.
    Continuation,
    /// UTF-8 text.
    Text,
    /// Binary data.
    Binary,
    /// Closes the connection.
    Close,
    /// Asks the peer for a pong.
    Ping,
    /// Answers a ping.
    Pong,
}

impl Opcode {
    /// The opcode's 4-bit value.
    pub const fn value(self) -> u8 {
        match self {
            Opcode::Continuation => 0x0,
            Opcode::Text => 0x1,
            Opcode::Binary => 0x2,
            Opcode::Close => 0x8,
            Opcode::Ping => 0x9,
            Opcode::Pong => 0xa,
        }
    }

    /// The opcode for a 4-bit value; reserved values give `None`.
    pub const fn from_value(value: u8) -> Option<Opcode> {
        Some(match value {
            0x0 => Opcode::Continuation,
            0x1 => Opcode::Text,
            0x2 => Opcode::Binary,
            0x8 => Opcode::Close,
            0x9 => Opcode::Ping,
            0xa => Opcode::Pong,
            _ => return None,
        })
    }

    /// Whether this is a control opcode (close, ping or pong).
    pub const fn is_control(self) -> bool {
        self.value() & 0x8 != 0
    }
}

/// One frame, with its payload unmasked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    /// Whether this is the last frame of its message.
    pub fin: bool,
    /// What the frame carries.
    pub opcode: Opcode,
    /// The payload.
    pub payload: Vec<u8>,
}

/// XORs `data` with a masking key, starting at key byte `offset % 4`.
pub fn apply_mask(data: &mut [u8], key: [u8; 4], offset: usize) {
    let mut key = key;
    key.rotate_left(offset % 4);
    let word = u32::from_ne_bytes(key);
    let mut chunks = data.chunks_exact_mut(4);
    for chunk in &mut chunks {
        let value = u32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) ^ word;
        chunk.copy_from_slice(&value.to_ne_bytes());
    }
    for (byte, k) in chunks.into_remainder().iter_mut().zip(key) {
        *byte ^= k;
    }
}

impl Frame {
    /// A frame with the given parts.
    pub fn new(fin: bool, opcode: Opcode, payload: impl Into<Vec<u8>>) -> Frame {
        Frame {
            fin,
            opcode,
            payload: payload.into(),
        }
    }

    /// Appends the frame to `out`, masked with `mask` when one is given
    /// (clients must mask, servers must not).
    pub fn encode(&self, mask: Option<[u8; 4]>, out: &mut Vec<u8>) {
        out.push(u8::from(self.fin) << 7 | self.opcode.value());
        let mask_bit = if mask.is_some() { 0x80 } else { 0 };
        let len = self.payload.len();
        if len < 126 {
            out.push(mask_bit | len as u8);
        } else if len <= 0xffff {
            out.push(mask_bit | 126);
            out.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            out.push(mask_bit | 127);
            out.extend_from_slice(&(len as u64).to_be_bytes());
        }
        match mask {
            Some(key) => {
                out.extend_from_slice(&key);
                let start = out.len();
                out.extend_from_slice(&self.payload);
                apply_mask(&mut out[start..], key, 0);
            }
            None => out.extend_from_slice(&self.payload),
        }
    }

    /// Parses one frame from the front of `input`.
    ///
    /// Returns `Ok(None)` when more bytes are needed, or the frame and the
    /// number of bytes it used. `masked` says whether frames must be masked
    /// (true when reading as a server); `max_payload` bounds the payload.
    pub fn decode(
        input: &[u8],
        masked: bool,
        max_payload: usize,
    ) -> Result<Option<(Frame, usize)>, Error> {
        let Some(head) = Self::header(input, masked, max_payload)? else {
            return Ok(None);
        };
        let (fin, opcode, mask, header_len, len) = head;
        if input.len() - header_len < len {
            return Ok(None);
        }
        let mut payload = input[header_len..header_len + len].to_vec();
        if let Some(key) = mask {
            apply_mask(&mut payload, key, 0);
        }
        Ok(Some((
            Frame {
                fin,
                opcode,
                payload,
            },
            header_len + len,
        )))
    }

    #[allow(clippy::type_complexity)]
    fn header(
        input: &[u8],
        masked: bool,
        max_payload: usize,
    ) -> Result<Option<(bool, Opcode, Option<[u8; 4]>, usize, usize)>, Error> {
        if input.len() < 2 {
            return Ok(None);
        }
        let (b0, b1) = (input[0], input[1]);
        if b0 & 0x70 != 0 {
            return Err(Error::Protocol("reserved bits set without an extension"));
        }
        let opcode = Opcode::from_value(b0 & 0x0f).ok_or(Error::Protocol("reserved opcode"))?;
        let fin = b0 & 0x80 != 0;
        let has_mask = b1 & 0x80 != 0;
        if has_mask != masked {
            return Err(Error::Protocol(if masked {
                "client frames must be masked"
            } else {
                "server frames must not be masked"
            }));
        }
        let (len, mut pos) = match b1 & 0x7f {
            126 => {
                let Some(bytes) = input.get(2..4) else {
                    return Ok(None);
                };
                (u64::from(u16::from_be_bytes([bytes[0], bytes[1]])), 4)
            }
            127 => {
                let Some(bytes) = input.get(2..10) else {
                    return Ok(None);
                };
                let len = u64::from_be_bytes(bytes.try_into().expect("eight bytes"));
                if len >> 63 != 0 {
                    return Err(Error::Protocol("payload length has its top bit set"));
                }
                (len, 10)
            }
            short => (u64::from(short), 2),
        };
        if opcode.is_control() {
            if !fin {
                return Err(Error::Protocol("control frames must not be fragmented"));
            }
            if len > 125 {
                return Err(Error::Protocol("control frame payload over 125 bytes"));
            }
        }
        if len > max_payload as u64 {
            return Err(Error::TooBig);
        }
        let mask = if has_mask {
            let Some(key) = input.get(pos..pos + 4) else {
                return Ok(None);
            };
            pos += 4;
            Some([key[0], key[1], key[2], key[3]])
        } else {
            None
        };
        Ok(Some((fin, opcode, mask, pos, len as usize)))
    }
}
