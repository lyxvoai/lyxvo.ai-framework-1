<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-range

HTTP byte range requests for [Lyxvo.ai](https://lyxvo.ai), built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.
Seekable video and audio, resumable downloads.

```rust
use lyxvo_ai_range::{parse, Ranges};

let body = vec![0u8; 10_000];
if let Ranges::Satisfiable(ranges) = parse("bytes=-500", body.len() as u64) {
    let part = &body[ranges[0].to_usize_range()];
    assert_eq!(part.len(), 500);
    assert_eq!(ranges[0].content_range(10_000), "bytes 9500-9999/10000");
}
```

- First-last, open-ended and suffix ranges, as RFC 9110 defines
- Overlapping and adjacent ranges joined; at most 16 ranges per request
- Clear answers: serve 206, answer 416, or ignore the header
- `multipart/byteranges` bodies for multi-range answers
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
