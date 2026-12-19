<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-random

Random numbers for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
// OS randomness: session ids, CSRF tokens, keys
let session_id = lyxvo_ai_random::token(32);
let key: [u8; 32] = lyxvo_ai_random::array();

// Seedable generator: simulations, sampling, tests (not for secrets)
let mut rng = lyxvo_ai_random::Rng::seed_from_u64(2026);
let dice = rng.below(6) + 1;
```

- OS source (`/dev/urandom` on Unix) with an OS-seeded fallback elsewhere
- Unbiased bounded numbers and alphanumeric tokens
- xoshiro256** generator with shuffle, choose and floats, stable across platforms
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
