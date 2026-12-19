<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-form

`application/x-www-form-urlencoded` parsing and serialization for
[Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust standard library
by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_form::{get, get_all, parse, Serializer};

let query = "q=lyxvo.ai+docs&tag=rust&tag=web";
assert_eq!(get(query, "q").unwrap(), "lyxvo.ai docs");
assert_eq!(get_all(query, "tag"), ["rust", "web"]);

let body = Serializer::new().append("site", "https://lyxvo.ai").finish();
assert_eq!(body, "site=https%3A%2F%2Flyxvo.ai");
```

- Works for HTML form posts and URL query strings
- Borrowed output where nothing needs decoding
- Lenient decoding as in the URL standard (`+` is a space, invalid UTF-8 becomes U+FFFD)
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
