<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-base64

Strict base64 for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
assert_eq!(lyxvo_ai_base64::encode(b"Lyxvo.ai"), "THl4dm8uYWk=");
assert_eq!(lyxvo_ai_base64::decode_url("-_8").unwrap(), [0xfb, 0xff]);
```

- `encode` / `decode`: standard alphabet with `=` padding
- `encode_url` / `decode_url`: URL-safe alphabet without padding, for cookies
  and tokens
- Strict decoding: one valid encoding per value, so encoded values can be
  compared and signed safely
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
