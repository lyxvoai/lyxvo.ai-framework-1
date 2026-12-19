<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-mime

Media types for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_mime::{MediaType, from_path, is_compressible};

assert_eq!(from_path("app.js"), "text/javascript; charset=utf-8");
assert!(is_compressible("application/json"));

let media = MediaType::parse("multipart/form-data; boundary=x").unwrap();
assert_eq!(media.param("boundary"), Some("x"));
```

- `Content-Type` for about 100 file extensions, with `charset=utf-8` on text
- `Content-Type` parsing with quoted parameters
- `is_compressible` to decide whether to compress a response
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
