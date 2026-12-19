<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-hmac

HMAC-SHA256 for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_hmac::{sign, verify};

let key = b"a long random secret key";
let tag = sign(key, b"user=42");
assert!(verify(key, b"user=42", &tag));
```

- One-shot `sign` / `verify` and streaming `HmacSha256`
- Constant-time verification, so tags cannot be guessed from timing
- Verified with the RFC 4231 test vectors
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
