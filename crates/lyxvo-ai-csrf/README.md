<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-csrf

Cross-site request forgery protection for [Lyxvo.ai](https://lyxvo.ai),
built from scratch on the Rust standard library by PT LYXVO DIGITAL
TEKNOLOGI.

```rust
use lyxvo_ai_csrf::{origin_allowed, Csrf, Request};

let csrf = Csrf::new(b"a secret key of at least 32 bytes!!");
let token = csrf.token("session-42"); // put it in a hidden form field
assert!(csrf.verify("session-42", &token).is_ok());

let request = Request { method: "POST", sec_fetch_site: Some("cross-site"), ..Request::default() };
assert!(!origin_allowed(&request, &["https://lyxvo.ai"]));
```

- Origin layer: `Sec-Fetch-Site`, then `Origin`, then `Referer`
- Token layer: HMAC-SHA256 tokens bound to the session, with expiry
- A fresh random token on every page; constant-time checks
- Keys are never printed in debug output
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
