<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-sha256

SHA-256 (FIPS 180-4) for [Lyxvo.ai](https://lyxvo.ai), built from scratch on
the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_sha256::{Sha256, digest};

let hash: [u8; 32] = digest(b"Lyxvo.ai");

let mut hasher = Sha256::new();
hasher.update(b"Lyxvo");
hasher.update(b".ai");
assert_eq!(hasher.finalize(), hash);
```

- One-shot `digest` and streaming `Sha256`
- Verified with the NIST test vectors, including one million `a` bytes
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
