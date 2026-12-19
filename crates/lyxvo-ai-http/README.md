<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-http

HTTP/1.1 for [Lyxvo.ai](https://lyxvo.ai), built from scratch on the Rust
standard library by PT LYXVO DIGITAL TEKNOLOGI.

- Incremental parsing of request and response heads, with size limits
- Strict by design: CRLF line endings only, no space before the colon, no
  folded lines, exactly one `Host` in HTTP/1.1
- Unambiguous body framing: `Content-Length` together with
  `Transfer-Encoding`, disagreeing lengths and unknown codings are rejected,
  which closes the door to request smuggling
- Chunked transfer coding: incremental decoder with limits, and encoder
- Writing heads safely: header names and values are validated types, and a
  custom reason phrase can never inject a new line
- `Date` header formatting, status codes, methods, request targets and
  percent-decoding
- Errors carry the status code to answer with (400, 414, 431, 501, 505)
- Fuzz tested with a built-in fuzzer; no `unsafe` code, no third-party crates

```rust
use lyxvo_ai_http::{Framing, Limits, Parsed, parse_request_head};

let raw = b"POST /api HTTP/1.1\r\nHost: lyxvo.ai\r\nContent-Length: 2\r\n\r\nhi";
if let Parsed::Complete { value: head, consumed } =
    parse_request_head(raw, &Limits::default()).unwrap()
{
    assert_eq!(head.framing().unwrap(), Framing::Length(2));
    assert_eq!(&raw[consumed..], b"hi");
}
```

Run a longer fuzz session:

```bash
LYXVO_AI_FUZZ_ITERATIONS=5000000 cargo test -p lyxvo-ai-http --release --test fuzz
```

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
