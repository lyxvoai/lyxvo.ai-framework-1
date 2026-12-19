<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# lyxvo-ai-semver

Semantic Versioning 2.0.0 for [Lyxvo.ai](https://lyxvo.ai), built from
scratch on the Rust standard library by PT LYXVO DIGITAL TEKNOLOGI. Used for
API versions, plugin compatibility and update checks.

```rust
use lyxvo_ai_semver::{Requirement, Version};

let installed = Version::parse("1.4.2").unwrap();
let needed = Requirement::parse("^1.2").unwrap();
assert!(needed.matches(&installed));
```

- Strict parsing by the SemVer 2.0.0 grammar
- Precedence ordering, with build metadata ignored
- Requirements: `^`, `~`, `=`, `>`, `>=`, `<`, `<=`, wildcards and comma lists
- Pre-releases only match when a requirement opts in to that release
- No `unsafe` code, no third-party crates

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
