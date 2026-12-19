<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-percent

Percent-encoding and decoding for [Lyxvo.ai](https://lyxvo.ai), built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_percent::{decode_utf8, encode, ByteSet, COMPONENT, CONTROLS, PATH};

assert_eq!(encode("Lyxvo.ai docs/v1?", COMPONENT), "Lyxvo.ai%20docs%2Fv1%3F");
assert_eq!(encode("/blog/hello world", PATH), "/blog/hello%20world");
assert_eq!(decode_utf8("caf%C3%A9").unwrap(), "café");

const MY_SET: ByteSet = CONTROLS.add(b' ').add(b'#');
assert_eq!(encode("a b#c", MY_SET), "a%20b%23c");
```

- Byte sets from the URL standard (fragment, query, path, userinfo, component)
  and RFC 3986 (unreserved), plus your own `const` sets
- Borrowed output when nothing changes
- Lenient decoding that keeps malformed sequences, with strict and lossy UTF-8
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
