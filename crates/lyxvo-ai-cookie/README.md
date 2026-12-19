<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-cookie

HTTP cookies for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use std::time::Duration;
use lyxvo_ai_cookie::{get, SameSite, SetCookie, Signer};

assert_eq!(get("theme=dark; lang=id", "lang"), Some("id"));

let cookie = SetCookie::new("theme", "dark")
    .path("/")
    .max_age(Duration::from_secs(3600))
    .same_site(SameSite::Lax)
    .http_only();
assert_eq!(cookie.to_string(), "theme=dark; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax");

let signer = Signer::new(b"a secret key of at least 32 bytes!!");
let signed = signer.sign("user", "42");
assert_eq!(signer.verify("user", &signed), Some("42"));
```

- `Cookie` header parsing
- `Set-Cookie` builder with every modern attribute, including `Partitioned`
- `__Secure-` and `__Host-` prefix checks
- HMAC-SHA256 signed values bound to the cookie name, verified in constant time
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
