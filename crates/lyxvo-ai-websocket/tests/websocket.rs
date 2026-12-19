// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai WebSocket.

use lyxvo_ai_websocket::{
    Close, Codec, Error, Frame, Handshake, HandshakeError, Limits, Message, Opcode, Role,
    accept_key, close_code,
};

const HELLO: &[u8] = b"Hello";

fn request(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut headers = vec![
        ("Host", "lyxvo.ai"),
        ("upgrade", "WebSocket"),
        ("Connection", "keep-alive, Upgrade"),
        ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
        ("Sec-WebSocket-Version", "13"),
    ];
    headers.extend_from_slice(extra);
    headers
}

#[test]
fn handshake() {
    assert_eq!(
        accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
    let hs = Handshake::parse(
        "GET",
        request(&[
            ("Sec-WebSocket-Protocol", "chat, superchat"),
            ("Origin", "https://lyxvo.ai"),
        ]),
    )
    .unwrap();
    assert_eq!(hs.protocols(), ["chat", "superchat"]);
    assert_eq!(hs.choose_protocol(&["superchat", "chat"]), Some("chat"));
    assert_eq!(hs.choose_protocol(&["mqtt"]), None);
    assert_eq!(hs.origin(), Some("https://lyxvo.ai"));
    assert_eq!(
        hs.response(Some("chat")),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\nSec-WebSocket-Protocol: chat\r\n\r\n"
    );
}

#[test]
fn handshake_rejections() {
    let without = |name: &str| {
        request(&[])
            .into_iter()
            .filter(|(n, _)| *n != name)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        Handshake::parse("POST", request(&[])),
        Err(HandshakeError::Method)
    );
    assert_eq!(
        Handshake::parse("GET", without("upgrade")),
        Err(HandshakeError::Upgrade)
    );
    assert_eq!(
        Handshake::parse("GET", without("Connection")),
        Err(HandshakeError::Connection)
    );
    assert_eq!(
        Handshake::parse("GET", without("Sec-WebSocket-Version")),
        Err(HandshakeError::Version)
    );
    assert_eq!(
        Handshake::parse("GET", without("Sec-WebSocket-Key")),
        Err(HandshakeError::Key)
    );
    let mut short = without("Sec-WebSocket-Key");
    short.push(("Sec-WebSocket-Key", "c2hvcnQ="));
    assert_eq!(Handshake::parse("GET", short), Err(HandshakeError::Key));
    let mut old = without("Sec-WebSocket-Version");
    old.push(("Sec-WebSocket-Version", "8"));
    assert_eq!(Handshake::parse("GET", old), Err(HandshakeError::Version));
}

#[test]
fn rfc_examples() {
    // RFC 6455, section 5.7.
    let mut client = Codec::new(Role::Client);
    let mut input = vec![0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f];
    assert_eq!(
        client.read(&mut input).unwrap(),
        Some(Message::text("Hello"))
    );

    let mut server = Codec::new(Role::Server);
    let mut input = vec![
        0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58,
    ];
    assert_eq!(
        server.read(&mut input).unwrap(),
        Some(Message::text("Hello"))
    );

    let mut input = vec![0x01, 0x03, 0x48, 0x65, 0x6c];
    assert_eq!(client.read(&mut input).unwrap(), None);
    input.extend_from_slice(&[0x80, 0x02, 0x6c, 0x6f]);
    assert_eq!(
        client.read(&mut input).unwrap(),
        Some(Message::text("Hello"))
    );

    let mut input = vec![
        0x8a, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58,
    ];
    assert_eq!(
        server.read(&mut input).unwrap(),
        Some(Message::Pong(HELLO.to_vec()))
    );

    let mut out = Vec::new();
    Frame::new(true, Opcode::Ping, HELLO).encode(None, &mut out);
    assert_eq!(out, [0x89, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f]);
    out.clear();
    Frame::new(true, Opcode::Text, HELLO).encode(Some([0x37, 0xfa, 0x21, 0x3d]), &mut out);
    assert_eq!(
        out,
        [
            0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58
        ]
    );
    out.clear();
    Frame::new(true, Opcode::Binary, vec![0; 256]).encode(None, &mut out);
    assert_eq!(out[..4], [0x82, 0x7e, 0x01, 0x00]);
    out.clear();
    Frame::new(true, Opcode::Binary, vec![0; 65536]).encode(None, &mut out);
    assert_eq!(out[..10], [0x82, 0x7f, 0, 0, 0, 0, 0, 1, 0, 0]);
}

#[test]
fn round_trips_byte_by_byte() {
    let messages = [
        Message::text("Lyxvo.ai ✓"),
        Message::binary(vec![7; 70_000]),
        Message::Ping(b"tick".to_vec()),
        Message::text(""),
        Message::close(close_code::GOING_AWAY, "restarting"),
    ];
    let mut client = Codec::new(Role::Client);
    let mut wire = Vec::new();
    for message in &messages {
        client.write(message, &mut wire);
    }
    let mut server = Codec::new(Role::Server);
    let mut input = Vec::new();
    let mut got = Vec::new();
    for byte in wire {
        input.push(byte);
        while let Some(message) = server.read(&mut input).unwrap() {
            got.push(message);
        }
    }
    assert_eq!(got, messages);
    assert!(server.is_closed());
}

#[test]
fn control_between_fragments() {
    let mut wire = Vec::new();
    Frame::new(false, Opcode::Binary, &b"Lyxvo"[..]).encode(None, &mut wire);
    Frame::new(true, Opcode::Ping, &b"?"[..]).encode(None, &mut wire);
    Frame::new(false, Opcode::Continuation, &b".a"[..]).encode(None, &mut wire);
    Frame::new(true, Opcode::Continuation, &b"i"[..]).encode(None, &mut wire);
    let mut client = Codec::new(Role::Client);
    assert_eq!(
        client.read(&mut wire).unwrap(),
        Some(Message::Ping(b"?".to_vec()))
    );
    assert_eq!(
        client.read(&mut wire).unwrap(),
        Some(Message::binary(&b"Lyxvo.ai"[..]))
    );
    assert!(wire.is_empty());
}

fn error_for(frames: &[Frame], role: Role, limits: Limits) -> Error {
    let mut wire = Vec::new();
    let mask = (role == Role::Server).then_some([1, 2, 3, 4]);
    for frame in frames {
        frame.encode(mask, &mut wire);
    }
    let mut codec = Codec::with_limits(role, limits);
    loop {
        match codec.read(&mut wire) {
            Err(error) => return error,
            Ok(None) => panic!("no error"),
            Ok(Some(_)) => {}
        }
    }
}

#[test]
fn protocol_errors() {
    let limits = Limits::default();
    let f = Frame::new;
    let protocol = |frames: &[Frame]| error_for(frames, Role::Client, limits).close_code();
    assert_eq!(
        protocol(&[f(true, Opcode::Continuation, vec![1])]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[
            f(false, Opcode::Text, vec![]),
            f(true, Opcode::Text, vec![])
        ]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[f(false, Opcode::Ping, vec![])]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[f(true, Opcode::Ping, vec![0; 126])]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[f(true, Opcode::Close, vec![3])]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[f(true, Opcode::Close, 1005u16.to_be_bytes().to_vec())]),
        close_code::PROTOCOL_ERROR
    );
    assert_eq!(
        protocol(&[f(true, Opcode::Text, vec![0xc3, 0x28])]),
        close_code::INVALID_DATA
    );
    assert_eq!(
        protocol(&[f(true, Opcode::Close, vec![0x03, 0xe8, 0xff])]),
        close_code::INVALID_DATA
    );
    assert_eq!(
        protocol(&[
            f(true, Opcode::Close, vec![]),
            f(true, Opcode::Text, vec![])
        ]),
        close_code::PROTOCOL_ERROR
    );
    let small = Limits {
        max_frame: 10,
        max_message: 15,
    };
    assert_eq!(
        error_for(&[f(true, Opcode::Binary, vec![0; 11])], Role::Client, small),
        Error::TooBig
    );
    assert_eq!(
        error_for(
            &[
                f(false, Opcode::Binary, vec![0; 8]),
                f(true, Opcode::Continuation, vec![0; 8])
            ],
            Role::Client,
            small
        ),
        Error::TooBig
    );
    // Masking rules and reserved bits.
    let mut codec = Codec::new(Role::Server);
    assert!(codec.read(&mut vec![0x81, 0x00]).is_err());
    let mut codec = Codec::new(Role::Client);
    assert!(codec.read(&mut vec![0x81, 0x80, 0, 0, 0, 0]).is_err());
    assert!(codec.read(&mut vec![0xc1, 0x00]).is_err());
    assert!(codec.read(&mut vec![0x83, 0x00]).is_err());
    assert!(
        codec
            .read(&mut vec![0x82, 0x7f, 0x80, 0, 0, 0, 0, 0, 0, 0])
            .is_err()
    );
}

#[test]
fn close_frames() {
    let mut server = Codec::new(Role::Server);
    let mut out = Vec::new();
    server.write(
        &Message::close(close_code::NORMAL, "é".repeat(100)),
        &mut out,
    );
    assert_eq!(out[1], 2 + 122);
    let mut client = Codec::new(Role::Client);
    let Some(Message::Close(Some(Close { code, reason }))) = client.read(&mut out).unwrap() else {
        panic!("expected a close")
    };
    assert_eq!(code, 1000);
    assert_eq!(reason.chars().count(), 61);
    let mut out = Vec::new();
    server.write(&Message::Close(None), &mut out);
    assert_eq!(out, [0x88, 0x00]);
    assert!(
        close_code::is_valid(4000) && !close_code::is_valid(1006) && !close_code::is_valid(2999)
    );
}

#[test]
fn hostile_bytes_never_panic() {
    let mut state: u64 = 2026;
    for _ in 0..20_000 {
        let mut bytes = Vec::new();
        for _ in 0..(state % 40) {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            bytes.push(state as u8);
        }
        for role in [Role::Server, Role::Client] {
            let mut codec = Codec::with_limits(
                role,
                Limits {
                    max_frame: 1 << 16,
                    max_message: 1 << 16,
                },
            );
            let mut input = bytes.clone();
            while let Ok(Some(_)) = codec.read(&mut input) {}
        }
        state = state.wrapping_add(1);
    }
}
