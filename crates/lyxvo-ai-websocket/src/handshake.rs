// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The opening handshake (RFC 6455, section 4).

use std::fmt;

/// The fixed GUID appended to the client key.
pub const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// The `Sec-WebSocket-Accept` value for a `Sec-WebSocket-Key`.
pub fn accept_key(key: &str) -> String {
    let digest = lyxvo_ai_sha1::Sha1::new()
        .chain(key.trim())
        .chain(GUID)
        .finalize();
    lyxvo_ai_base64::encode(digest)
}

/// Why an upgrade request is not a valid WebSocket handshake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeError {
    /// The method is not `GET`.
    Method,
    /// `Upgrade: websocket` is missing.
    Upgrade,
    /// `Connection` does not list `Upgrade`.
    Connection,
    /// `Sec-WebSocket-Version` is not 13; answer 426 with
    /// `Sec-WebSocket-Version: 13`.
    Version,
    /// `Sec-WebSocket-Key` is missing or not 16 bytes in base64.
    Key,
}

impl fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self {
            HandshakeError::Method => "the method must be GET",
            HandshakeError::Upgrade => "missing Upgrade: websocket",
            HandshakeError::Connection => "Connection must include Upgrade",
            HandshakeError::Version => "Sec-WebSocket-Version must be 13",
            HandshakeError::Key => "invalid Sec-WebSocket-Key",
        };
        write!(f, "[Lyxvo.ai] WebSocket handshake rejected: {what}")
    }
}

impl std::error::Error for HandshakeError {}

/// A checked client upgrade request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handshake {
    key: String,
    protocols: Vec<String>,
    origin: Option<String>,
}

fn has_token(value: &str, token: &str) -> bool {
    value
        .split(',')
        .any(|part| part.trim().eq_ignore_ascii_case(token))
}

impl Handshake {
    /// Checks a request's method and headers. Header names are matched
    /// without regard to case; repeated headers are all read.
    pub fn parse<'a, I>(method: &str, headers: I) -> Result<Handshake, HandshakeError>
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        if method != "GET" {
            return Err(HandshakeError::Method);
        }
        let (mut upgrade, mut connection, mut version) = (false, false, false);
        let mut key = None;
        let mut protocols = Vec::new();
        let mut origin = None;
        for (name, value) in headers {
            if name.eq_ignore_ascii_case("upgrade") {
                upgrade |= has_token(value, "websocket");
            } else if name.eq_ignore_ascii_case("connection") {
                connection |= has_token(value, "upgrade");
            } else if name.eq_ignore_ascii_case("sec-websocket-version") {
                version = value.trim() == "13";
            } else if name.eq_ignore_ascii_case("sec-websocket-key") {
                if key.is_some() {
                    return Err(HandshakeError::Key);
                }
                key = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("sec-websocket-protocol") {
                protocols.extend(
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .map(String::from),
                );
            } else if name.eq_ignore_ascii_case("origin") {
                origin = Some(value.trim().to_string());
            }
        }
        if !upgrade {
            return Err(HandshakeError::Upgrade);
        }
        if !connection {
            return Err(HandshakeError::Connection);
        }
        if !version {
            return Err(HandshakeError::Version);
        }
        let key = key.ok_or(HandshakeError::Key)?;
        match lyxvo_ai_base64::decode(&key) {
            Ok(bytes) if bytes.len() == 16 => {}
            _ => return Err(HandshakeError::Key),
        }
        Ok(Handshake {
            key,
            protocols,
            origin,
        })
    }

    /// The client's `Sec-WebSocket-Key`.
    pub fn key(&self) -> &str {
        &self.key
    }

    /// The `Sec-WebSocket-Accept` value to answer with.
    pub fn accept(&self) -> String {
        accept_key(&self.key)
    }

    /// Subprotocols the client offered, in its order of preference.
    pub fn protocols(&self) -> &[String] {
        &self.protocols
    }

    /// The first offered subprotocol that `supported` contains.
    pub fn choose_protocol<'s>(&self, supported: &[&'s str]) -> Option<&'s str> {
        self.protocols
            .iter()
            .find_map(|offered| supported.iter().copied().find(|s| s == offered))
    }

    /// The `Origin` header, which a server should check against the sites
    /// allowed to connect.
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// Headers for the `101 Switching Protocols` response.
    pub fn response_headers(&self, protocol: Option<&str>) -> Vec<(&'static str, String)> {
        let mut headers = vec![
            ("Upgrade", "websocket".to_string()),
            ("Connection", "Upgrade".to_string()),
            ("Sec-WebSocket-Accept", self.accept()),
        ];
        if let Some(protocol) = protocol {
            headers.push(("Sec-WebSocket-Protocol", protocol.to_string()));
        }
        headers
    }

    /// The whole `101 Switching Protocols` response as HTTP/1.1 bytes.
    pub fn response(&self, protocol: Option<&str>) -> String {
        let mut out = String::from("HTTP/1.1 101 Switching Protocols\r\n");
        for (name, value) in self.response_headers(protocol) {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(&value);
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
        out
    }
}
