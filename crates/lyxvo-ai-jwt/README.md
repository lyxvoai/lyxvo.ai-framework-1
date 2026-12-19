<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-jwt

JSON Web Tokens signed with HMAC-SHA256 for [Lyxvo.ai](https://lyxvo.ai)
APIs, built from scratch on the Rust standard library by PT LYXVO DIGITAL
TEKNOLOGI.

```rust
use lyxvo_ai_jwt::Jwt;
use std::time::Duration;

let jwt = Jwt::new(b"a secret key of at least 32 bytes!!")
    .issuer("https://lyxvo.ai")
    .audience("api");
let token = jwt.issue("user-42", Duration::from_secs(900));
let claims = jwt.verify(&token).unwrap();
```

- Algorithm pinned to `HS256`: `none`, other algorithms and `crit` are refused
- `exp` required; `nbf`, `iss` and `aud` checked, with clock leeway
- `issue` sets `sub`, `iat`, `exp` and a random `jti`
- Size and nesting limits on untrusted tokens; keys hidden from debug output
- Tested with the RFC 7515 example
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
