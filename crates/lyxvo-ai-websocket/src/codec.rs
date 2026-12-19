// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Whole messages: fragmentation, control frames and close handling.

use crate::frame::{Frame, Opcode};
use crate::{Error, close_code};

/// Which end of the connection this codec is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Reads masked frames and writes unmasked ones.
    Server,
    /// Reads unmasked frames and writes masked ones.
    Client,
}

/// Size limits for incoming data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Largest payload of a single frame.
    pub max_frame: usize,
    /// Largest message after joining its fragments.
    pub max_message: usize,
}

impl Default for Limits {
    /// 16 MiB per frame and per message.
    fn default() -> Limits {
        Limits {
            max_frame: 16 << 20,
            max_message: 16 << 20,
        }
    }
}

/// The status and reason of a close frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close {
    /// A code from [`close_code`](crate::close_code).
    pub code: u16,
    /// A short human-readable reason.
    pub reason: String,
}

/// A complete message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    /// UTF-8 text.
    Text(String),
    /// Binary data.
    Binary(Vec<u8>),
    /// A ping; answer it with a pong carrying the same bytes.
    Ping(Vec<u8>),
    /// A pong.
    Pong(Vec<u8>),
    /// A close frame, with its status if one was sent.
    Close(Option<Close>),
}

impl Message {
    /// A text message.
    pub fn text(text: impl Into<String>) -> Message {
        Message::Text(text.into())
    }

    /// A binary message.
    pub fn binary(data: impl Into<Vec<u8>>) -> Message {
        Message::Binary(data.into())
    }

    /// A close message with a status code and reason.
    pub fn close(code: u16, reason: impl Into<String>) -> Message {
        Message::Close(Some(Close {
            code,
            reason: reason.into(),
        }))
    }
}

/// Turns bytes into messages and messages into bytes for one connection.
#[derive(Debug)]
pub struct Codec {
    role: Role,
    limits: Limits,
    partial: Option<(Opcode, Vec<u8>)>,
    closed: bool,
}

impl Codec {
    /// A codec with the default [`Limits`].
    pub fn new(role: Role) -> Codec {
        Codec::with_limits(role, Limits::default())
    }

    /// A codec with the given limits.
    pub fn with_limits(role: Role, limits: Limits) -> Codec {
        Codec {
            role,
            limits,
            partial: None,
            closed: false,
        }
    }

    /// Whether a close frame has been read from the peer.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads the next message from the front of `input`, removing the bytes
    /// it used. Returns `Ok(None)` when more bytes are needed.
    ///
    /// Control messages may arrive between the fragments of a data message
    /// and are returned as soon as they are complete. On error, send a close
    /// frame with [`Error::close_code`] and drop the connection.
    pub fn read(&mut self, input: &mut Vec<u8>) -> Result<Option<Message>, Error> {
        let mut used = 0;
        let result = self.read_slice(input, &mut used);
        input.drain(..used);
        result
    }

    fn read_slice(&mut self, input: &[u8], used: &mut usize) -> Result<Option<Message>, Error> {
        loop {
            if self.closed {
                return if input.len() > *used {
                    Err(Error::Protocol("data after a close frame"))
                } else {
                    Ok(None)
                };
            }
            let masked = self.role == Role::Server;
            let max_frame = self.limits.max_frame.min(self.limits.max_message);
            let Some((frame, len)) = Frame::decode(&input[*used..], masked, max_frame)? else {
                return Ok(None);
            };
            *used += len;
            if let Some(message) = self.frame(frame)? {
                return Ok(Some(message));
            }
        }
    }

    fn frame(&mut self, frame: Frame) -> Result<Option<Message>, Error> {
        let Frame {
            fin,
            opcode,
            payload,
        } = frame;
        match opcode {
            Opcode::Ping => return Ok(Some(Message::Ping(payload))),
            Opcode::Pong => return Ok(Some(Message::Pong(payload))),
            Opcode::Close => {
                self.closed = true;
                return close(&payload).map(|c| Some(Message::Close(c)));
            }
            Opcode::Continuation => {
                let Some((_, data)) = self.partial.as_mut() else {
                    return Err(Error::Protocol(
                        "continuation frame with no message to continue",
                    ));
                };
                if data.len() + payload.len() > self.limits.max_message {
                    return Err(Error::TooBig);
                }
                data.extend_from_slice(&payload);
            }
            Opcode::Text | Opcode::Binary => {
                if self.partial.is_some() {
                    return Err(Error::Protocol("new message before the last one finished"));
                }
                self.partial = Some((opcode, payload));
            }
        }
        if !fin {
            return Ok(None);
        }
        let (opcode, data) = self.partial.take().expect("a message is in progress");
        Ok(Some(match opcode {
            Opcode::Text => Message::Text(String::from_utf8(data).map_err(|_| Error::InvalidUtf8)?),
            _ => Message::Binary(data),
        }))
    }

    /// Appends `message` to `out` as a single frame. Clients mask it with a
    /// fresh random key.
    ///
    /// Ping and pong payloads are cut to 125 bytes and close reasons to 123
    /// bytes (on a character boundary), as control frames require.
    pub fn write(&mut self, message: &Message, out: &mut Vec<u8>) {
        let (opcode, payload): (Opcode, &[u8]) = match message {
            Message::Text(text) => (Opcode::Text, text.as_bytes()),
            Message::Binary(data) => (Opcode::Binary, data),
            Message::Ping(data) => (Opcode::Ping, &data[..data.len().min(125)]),
            Message::Pong(data) => (Opcode::Pong, &data[..data.len().min(125)]),
            Message::Close(status) => {
                let mut payload = Vec::new();
                if let Some(Close { code, reason }) = status {
                    payload.extend_from_slice(&code.to_be_bytes());
                    let mut end = reason.len().min(123);
                    while !reason.is_char_boundary(end) {
                        end -= 1;
                    }
                    payload.extend_from_slice(&reason.as_bytes()[..end]);
                }
                self.write_frame(&Frame::new(true, Opcode::Close, payload), out);
                return;
            }
        };
        self.write_frame(&Frame::new(true, opcode, payload), out);
    }

    /// Appends one frame to `out`, masked if this codec is a client.
    pub fn write_frame(&mut self, frame: &Frame, out: &mut Vec<u8>) {
        let mask = match self.role {
            Role::Client => Some(lyxvo_ai_random::array::<4>()),
            Role::Server => None,
        };
        frame.encode(mask, out);
    }
}

fn close(payload: &[u8]) -> Result<Option<Close>, Error> {
    match payload {
        [] => Ok(None),
        [_] => Err(Error::Protocol("close payload of one byte")),
        [hi, lo, reason @ ..] => {
            let code = u16::from_be_bytes([*hi, *lo]);
            if !close_code::is_valid(code) {
                return Err(Error::Protocol("invalid close code"));
            }
            let reason = std::str::from_utf8(reason).map_err(|_| Error::InvalidUtf8)?;
            Ok(Some(Close {
                code,
                reason: reason.to_string(),
            }))
        }
    }
}
