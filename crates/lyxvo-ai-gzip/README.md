<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-gzip

Deflate, zlib and gzip compression for [Lyxvo.ai](https://lyxvo.ai), built
from scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_gzip::{gzip, Level};

let page = "<p>Lyxvo.ai</p>".repeat(100);
let body = gzip::compress(page.as_bytes(), Level::DEFAULT);

// Every decompression has an output limit.
let back = gzip::decompress(&body, 1 << 20).unwrap();
assert_eq!(back, page.as_bytes());
```

- Levels 0 to 9: LZ77 with hash chains and lazy matching
- Each block picks the smallest of stored, fixed or dynamic Huffman coding
- Deterministic output (no time or file name in the header), so `ETag`s stay stable
- Reads multi-member gzip files and all optional header fields
- Output limits stop decompression bombs; damaged input returns an error, never a panic
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
