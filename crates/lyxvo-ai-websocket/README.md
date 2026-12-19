<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-websocket

The WebSocket protocol (RFC 6455) for [Lyxvo.ai](https://lyxvo.ai), built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.
It works on bytes, so it fits any socket or runtime.

```rust
use lyxvo_ai_websocket::{Codec, Handshake, Message, Role};

let headers = [
    ("Upgrade", "websocket"),
    ("Connection", "Upgrade"),
    ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="),
    ("Sec-WebSocket-Version", "13"),
];
let handshake = Handshake::parse("GET", headers).unwrap();
let reply = handshake.response(None); // "HTTP/1.1 101 Switching Protocols..."

let mut codec = Codec::new(Role::Server);
let mut out = Vec::new();
codec.write(&Message::text("welcome to Lyxvo.ai"), &mut out);
```

- Handshake checks, `Sec-WebSocket-Accept`, subprotocol choice and `Origin`
- Fragmented messages, with pings and pongs allowed between fragments
- Masking rules per role, UTF-8 checks, valid close codes
- Frame and message size limits; every error names the close code to send
- Tested with the RFC 6455 examples and random hostile input
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
