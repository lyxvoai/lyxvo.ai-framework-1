// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai WebSocket
//!
//! The WebSocket protocol (RFC 6455) for Lyxvo.ai, built from scratch by
//! PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library. It works on
//! bytes, not sockets: feed it what the connection reads and send what it
//! writes, from any I/O model.
//!
//! ```
//! use lyxvo_ai_websocket::{Codec, Handshake, Message, Role};
//!
//! // 1. Check the upgrade request and answer with 101 Switching Protocols.
//! let request = [
//!     ("Host", "lyxvo.ai"),
//!     ("Upgrade", "websocket"),
//!     ("Connection", "Upgrade"),
//!     ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
//!     ("Sec-WebSocket-Version", "13"),
//! ];
//! let handshake = Handshake::parse("GET", request).unwrap();
//! assert_eq!(handshake.accept(), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
//!
//! // 2. Exchange messages.
//! let mut server = Codec::new(Role::Server);
//! let mut client = Codec::new(Role::Client);
//! let mut wire = Vec::new();
//! client.write(&Message::text("hello Lyxvo.ai"), &mut wire);
//!
//! let mut input = wire;
//! assert_eq!(server.read(&mut input).unwrap(), Some(Message::text("hello Lyxvo.ai")));
//! assert!(input.is_empty());
//! ```
//!
//! Size limits, masking rules, UTF-8 checks and close codes follow the
//! RFC; a broken peer gets an [`Error`] that names the close code to send.
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

mod codec;
mod error;
mod frame;
mod handshake;

pub use codec::{Close, Codec, Limits, Message, Role};
pub use error::Error;
pub use frame::{Frame, Opcode, apply_mask};
pub use handshake::{GUID, Handshake, HandshakeError, accept_key};

/// Standard close codes (RFC 6455, section 7.4.1).
pub mod close_code {
    /// The purpose of the connection is fulfilled.
    pub const NORMAL: u16 = 1000;
    /// The endpoint is going away, such as a server shutting down.
    pub const GOING_AWAY: u16 = 1001;
    /// The peer broke the protocol.
    pub const PROTOCOL_ERROR: u16 = 1002;
    /// A data type the endpoint does not accept.
    pub const UNSUPPORTED: u16 = 1003;
    /// Never sent: no status code was present.
    pub const NO_STATUS: u16 = 1005;
    /// Never sent: the connection closed without a close frame.
    pub const ABNORMAL: u16 = 1006;
    /// Data inconsistent with its type, such as text that is not UTF-8.
    pub const INVALID_DATA: u16 = 1007;
    /// A message that violates the endpoint's policy.
    pub const POLICY: u16 = 1008;
    /// A message too big to process.
    pub const TOO_BIG: u16 = 1009;
    /// The client expected an extension the server did not agree to.
    pub const EXTENSION: u16 = 1010;
    /// The server hit an unexpected condition.
    pub const INTERNAL: u16 = 1011;

    /// Whether `code` may appear in a close frame on the wire.
    pub const fn is_valid(code: u16) -> bool {
        matches!(code, 1000..=1003 | 1007..=1014 | 3000..=4999)
    }
}
