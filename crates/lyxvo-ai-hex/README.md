<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-hex

Strict hexadecimal encoding and decoding for [Lyxvo.ai](https://lyxvo.ai),
built from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
assert_eq!(lyxvo_ai_hex::encode(b"Lyxvo.ai"), "4c7978766f2e6169");
assert_eq!(lyxvo_ai_hex::decode("4C7978766F2E6169").unwrap(), b"Lyxvo.ai");
let hash: [u8; 2] = lyxvo_ai_hex::decode_array("beef").unwrap();
```

- Lowercase and uppercase encoding
- Decoding into a `Vec`, a slice or a fixed-size array
- Errors report the position of the first invalid character
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
