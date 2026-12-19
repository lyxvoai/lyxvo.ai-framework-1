<!--
  Lyxvo.ai: Rust fullstack framework
  Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
  https://lyxvo.ai
  SPDX-License-Identifier: MIT OR Apache-2.0
-->

# Lyxvo.ai

**A Rust fullstack web framework, built from scratch by PT LYXVO DIGITAL TEKNOLOGI.**

Lyxvo.ai covers the whole stack in one technology: its own async runtime,
HTTP server, router, reactive views, server-side rendering, static site
generation and interactive browser parts compiled to WebAssembly.

- **From scratch.** Built on the Rust standard library only. No third-party crates.
- **HTML first.** Every page is rendered on the server or at build time, so
  view-source shows the full content and search engines read it without JavaScript.
- **Zero JavaScript by default.** Only the interactive parts of a page (sparks)
  load code, and only when they are needed.
- **SEO built in.** Typed meta tags and JSON-LD, sitemap, robots.txt, feeds and
  SEO checks at build time.

> Status: `lyxvo-ai` 0.2.0 is usable for server-rendered sites and JSON APIs.
> Templates, reactive views and the CLI are still in development.

## Quickstart

```toml
[dependencies]
lyxvo-ai = "0.2"
```

```rust
use lyxvo_ai::prelude::*;
use lyxvo_ai::robots::RobotsTxt;

fn main() -> std::io::Result<()> {
    App::new()
        .around(middleware::security_headers())
        .around(middleware::compress())
        .around(middleware::conditional())
        .get("/", |_req: Request| async {
            Page::new("Lyxvo.ai")
                .description("Pages rendered on the server.")
                .canonical("https://example.com/")
                .body("<h1>Hello from Lyxvo.ai</h1>")
        })
        .get("/api/health", |_req: Request| async {
            Json(json::Map::new().with("ok", true))
        })
        .get("/assets/@@path", Files::new("public"))
        .get("/robots.txt", seo::robots(RobotsTxt::allow_all("https://example.com/sitemap.xml")))
        .listen("127.0.0.1:8080")
}
```

What 0.2.0 gives you:

- **Pages** with title, description, canonical, hreflang, Open Graph and JSON-LD.
- **Static files** with ETags, Last-Modified, byte ranges, 304 answers, path
  traversal protection and immutable caching for fingerprinted names.
- **Middleware:** gzip compression, conditional requests, security headers,
  CORS, rate limiting and request logs.
- **Content collections** from markdown files with TOML front matter, tags,
  drafts, headings and sitemap entries.
- **JSON** replies and request parsing with clear 400 and 415 answers.
- Every building block below, re-exported as a module (`lyxvo_ai::jwt`,
  `lyxvo_ai::csrf`, `lyxvo_ai::websocket`, ...).

A full example site with a blog lives in `crates/lyxvo-ai/examples/site.rs`:

```bash
cargo run -p lyxvo-ai --example site
```

## Crates

| Crate | Purpose | Status |
|---|---|---|
| `lyxvo-ai` | Main crate: app, middleware, pages, files, content, SEO | 0.2.0 usable |
| `lyxvo-ai-runtime` | Async executor, blocking pool, timers | in progress |
| `lyxvo-ai-http` | HTTP/1.1 parsing, framing, chunked bodies | in progress |
| `lyxvo-ai-server` | Router, middleware, state, HTTP server | in progress |
| `lyxvo-ai-json` | JSON parsing, building and serialization | in progress |
| `lyxvo-ai-macros` | `lyxvo_ai!` templates and attributes | planned |
| `lyxvo-ai-reactive` | `Pulse<T>`, `Echo<T>`, `on_change` | planned |
| `lyxvo-ai-dom` | Browser bindings for WebAssembly | planned |
| `lyxvo-ai-cli` | `lyxvo-ai new / dev / build / nginx` | planned |

## Building blocks

Small standalone crates, each usable on its own and published on crates.io.

| Crate | Purpose |
|---|---|
| `lyxvo-ai-hex` | Hexadecimal encoding and decoding |
| `lyxvo-ai-base64` | Base64, standard and URL-safe, strict decoding |
| `lyxvo-ai-sha256` | SHA-256 hashing |
| `lyxvo-ai-hmac` | HMAC-SHA256 with constant-time verification |
| `lyxvo-ai-mime` | Media types from file extensions, `Content-Type` parsing |
| `lyxvo-ai-html` | HTML escaping for text and attributes |
| `lyxvo-ai-percent` | Percent-encoding with URL standard byte sets |
| `lyxvo-ai-form` | Form data and query strings (`x-www-form-urlencoded`) |
| `lyxvo-ai-cookie` | Cookie parsing, `Set-Cookie` building, signed values |
| `lyxvo-ai-random` | OS randomness, tokens, seedable generator |
| `lyxvo-ai-uuid` | UUID v4 and time-ordered v7 |
| `lyxvo-ai-log` | Structured logging, text and JSON lines |
| `lyxvo-ai-slug` | SEO-friendly URL slugs from titles |
| `lyxvo-ai-crc32` | CRC-32 and CRC-32C checksums |
| `lyxvo-ai-sha1` | SHA-1 for protocols that require it |
| `lyxvo-ai-sitemap` | XML sitemaps and sitemap indexes |
| `lyxvo-ai-toml` | TOML 1.0 parser for configuration |
| `lyxvo-ai-markdown` | Markdown to HTML, safe by default |
| `lyxvo-ai-gzip` | Deflate, zlib and gzip with decompression limits |
| `lyxvo-ai-websocket` | WebSocket handshake, frames and messages |
| `lyxvo-ai-cors` | CORS policies and preflight answers |
| `lyxvo-ai-httpdate` | HTTP date formatting and parsing |
| `lyxvo-ai-etag` | ETags and conditional requests |
| `lyxvo-ai-cache-control` | Cache-Control building and parsing |
| `lyxvo-ai-range` | Range requests and 206 Partial Content |
| `lyxvo-ai-accept` | Content, language and encoding negotiation |
| `lyxvo-ai-robots` | robots.txt building and RFC 9309 matching |
| `lyxvo-ai-semver` | Semantic versions and requirements |
| `lyxvo-ai-multipart` | multipart/form-data uploads |
| `lyxvo-ai-csrf` | CSRF tokens and origin checks |
| `lyxvo-ai-jwt` | JSON Web Tokens with strict validation |
| `lyxvo-ai-rate-limit` | Keyed rate limiting with RateLimit headers |

## Roadmap

1. **Backend foundation:** runtime, HTTP, server and router, JSON.
2. **Server rendering:** `lyxvo_ai!` templates, file-based routes, layouts.
3. **Frontend:** reactive state, WebAssembly sparks, hydration, `#[lyxvo_ai::bridge]`.
4. **Content sites:** markdown collections, static build, dev server with reload.
5. **Performance:** native I/O reactors (epoll, kqueue, IOCP), HTTP/2.

## Deployment

Lyxvo.ai serves plain HTTP. Put it behind Nginx or another reverse proxy that
handles HTTPS. `lyxvo-ai nginx` will generate a ready configuration.

## Development

```bash
cargo test --workspace
```

```bash
scripts/check.sh
```

`scripts/check.sh` enforces the project rules: the Lyxvo.ai header in every
source file, `lyxvo-ai` crate naming, and no third-party crates.

## Bahasa Indonesia

Lyxvo.ai adalah framework web fullstack Rust yang dibangun dari nol oleh
PT LYXVO DIGITAL TEKNOLOGI, hanya dengan standard library Rust. Halaman
di-render di server sehingga isinya lengkap saat view-source dan ramah SEO,
tanpa JavaScript kecuali bagian yang interaktif.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT License](LICENSE-MIT), at your option.

---

© 2026 PT LYXVO DIGITAL TEKNOLOGI · [Lyxvo.ai](https://lyxvo.ai) · [siappergi.com](https://siappergi.com/)
