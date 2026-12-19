<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-accept

Content negotiation for [Lyxvo.ai](https://lyxvo.ai), built from scratch on
the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI. Serve each visitor
the format, language and compression they prefer.

```rust
use lyxvo_ai_accept::{encoding, language, media_type};

let page_language = language(Some("id-ID,id;q=0.9,en;q=0.8"), &["en", "id"]);
assert_eq!(page_language, Some("id"));

let format = media_type(Some("application/json"), &["text/html", "application/json"]);
assert_eq!(format, Some("application/json"));

let compression = encoding(Some("gzip, br"), &["gzip"]);
assert_eq!(compression, Some("gzip"));
```

- `Accept` with wildcards, parameters and the most-specific-match rule
- `Accept-Language` with RFC 4647 prefix matching and fallbacks
- `Accept-Encoding` with `identity` and `x-gzip` handling
- Strict q-value parsing; the server's order breaks ties
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
