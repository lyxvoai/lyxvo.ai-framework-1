<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-crc32

CRC-32 (IEEE) and CRC-32C (Castagnoli) checksums for
[Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust standard library
by PT LYXVO DIGITAL TEKNOLOGI.

```rust
assert_eq!(lyxvo_ai_crc32::crc32(b"123456789"), 0xcbf4_3926);
assert_eq!(lyxvo_ai_crc32::crc32c(b"123456789"), 0xe306_9283);

let mut crc = lyxvo_ai_crc32::Crc32::new();
crc.update(b"12345");
crc.update(b"6789");
assert_eq!(crc.finish(), 0xcbf4_3926);
```

- Compile-time tables, eight bytes per step
- Streaming, resumable, usable as `std::io::Write`
- Tested with the standard check values and the RFC 3720 vectors
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
