<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-slug

Readable, SEO-friendly URL slugs for [Lyxvo.ai](https://lyxvo.ai), built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI.

```rust
use lyxvo_ai_slug::{slugify, slugify_max, Slugs};

assert_eq!(slugify("Crème Brûlée: Résumé"), "creme-brulee-resume");
assert_eq!(slugify_max("one two three", 9), "one-two");

let mut anchors = Slugs::new();
assert_eq!(anchors.unique("Intro"), "intro");
assert_eq!(anchors.unique("Intro"), "intro-2");
```

- Folds Latin letters with diacritics to ASCII (`ß` → `ss`, `æ` → `ae`)
- Length limits that cut at word boundaries
- Unique slugs for heading anchors and collections
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
