<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-sha1

SHA-1 (FIPS 180-4) for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the
Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
let digest = lyxvo_ai_sha1::digest(b"Lyxvo.ai");
assert_eq!(digest.len(), 20);
```

SHA-1 is no longer collision resistant. It is provided for protocols that
require it, such as the WebSocket handshake (RFC 6455). For security, use
`lyxvo-ai-sha256`.

- Streaming hasher, usable as `std::io::Write`
- Tested with the FIPS vectors and the RFC 6455 handshake example
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
