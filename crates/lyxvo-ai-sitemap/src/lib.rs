// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai sitemap
//!
//! XML sitemaps (sitemaps.org protocol 0.9) for Lyxvo.ai sites, built from
//! scratch by PT LYXVO DIGITAL TEKNOLOGI on the Rust standard library.
//!
//! ```
//! use lyxvo_ai_sitemap::{ChangeFreq, Entry, Sitemap};
//!
//! let mut sitemap = Sitemap::new();
//! sitemap.add(Entry::new("https://lyxvo.ai/").priority(1.0).change_freq(ChangeFreq::Daily));
//! sitemap.add(
//!     Entry::new("https://lyxvo.ai/docs")
//!         .last_modified("2026-12-17")
//!         .alternate("id", "https://lyxvo.ai/id/docs"),
//! );
//! let xml = sitemap.render();
//! assert!(xml.contains("<loc>https://lyxvo.ai/docs</loc>"));
//! assert!(xml.contains(r#"hreflang="id""#));
//! ```
//!
//! Large sites can split entries into files of at most 50,000 URLs with
//! [`Sitemap::render_pages`] and list them in a [`SitemapIndex`].
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::fmt::Write;

use lyxvo_ai_html::escape_attr as escape;

/// The most URLs one sitemap file may hold.
pub const MAX_URLS: usize = 50_000;

/// How often a page is likely to change (a hint for crawlers).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeFreq {
    /// Changes on every visit.
    Always,
    /// Hourly.
    Hourly,
    /// Daily.
    Daily,
    /// Weekly.
    Weekly,
    /// Monthly.
    Monthly,
    /// Yearly.
    Yearly,
    /// Archived; never changes.
    Never,
}

impl ChangeFreq {
    /// The protocol value.
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeFreq::Always => "always",
            ChangeFreq::Hourly => "hourly",
            ChangeFreq::Daily => "daily",
            ChangeFreq::Weekly => "weekly",
            ChangeFreq::Monthly => "monthly",
            ChangeFreq::Yearly => "yearly",
            ChangeFreq::Never => "never",
        }
    }
}

/// One page in a sitemap.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    location: String,
    last_modified: Option<String>,
    change_freq: Option<ChangeFreq>,
    priority: Option<f32>,
    alternates: Vec<(String, String)>,
}

fn check_url(url: &str) {
    assert!(
        url.starts_with("https://") || url.starts_with("http://"),
        "[Lyxvo.ai] sitemap URLs must be absolute http(s) URLs: {url:?}"
    );
}

fn is_w3c_date(text: &str) -> bool {
    let b = text.as_bytes();
    let digits =
        |r: std::ops::Range<usize>| b.get(r).is_some_and(|s| s.iter().all(u8::is_ascii_digit));
    let date = b.len() >= 10
        && digits(0..4)
        && b[4] == b'-'
        && digits(5..7)
        && b[7] == b'-'
        && digits(8..10);
    date && (b.len() == 10 || (b[10] == b'T' && text.is_ascii() && !text.contains(['<', '&', '"'])))
}

impl Entry {
    /// A page at an absolute `http` or `https` URL.
    ///
    /// # Panics
    ///
    /// Panics if `location` is not absolute.
    pub fn new(location: impl Into<String>) -> Entry {
        let location = location.into();
        check_url(&location);
        Entry {
            location,
            last_modified: None,
            change_freq: None,
            priority: None,
            alternates: Vec::new(),
        }
    }

    /// Sets the last modification date in W3C format, such as `2026-12-17`
    /// or `2026-12-17T16:30:00+07:00`.
    ///
    /// # Panics
    ///
    /// Panics if the text does not start with a `YYYY-MM-DD` date.
    pub fn last_modified(mut self, date: impl Into<String>) -> Entry {
        let date = date.into();
        assert!(
            is_w3c_date(&date),
            "[Lyxvo.ai] sitemap dates use W3C format: {date:?}"
        );
        self.last_modified = Some(date);
        self
    }

    /// Sets the change frequency hint.
    pub fn change_freq(mut self, freq: ChangeFreq) -> Entry {
        self.change_freq = Some(freq);
        self
    }

    /// Sets the priority relative to other pages of the site, clamped to `0.0..=1.0`.
    pub fn priority(mut self, priority: f32) -> Entry {
        self.priority = Some(if priority.is_nan() {
            0.5
        } else {
            priority.clamp(0.0, 1.0)
        });
        self
    }

    /// Adds a translated version of the page (`hreflang` such as `id`, `en-US`
    /// or `x-default`).
    ///
    /// # Panics
    ///
    /// Panics if `url` is not absolute.
    pub fn alternate(mut self, hreflang: impl Into<String>, url: impl Into<String>) -> Entry {
        let url = url.into();
        check_url(&url);
        self.alternates.push((hreflang.into(), url));
        self
    }

    /// The page URL.
    pub fn location(&self) -> &str {
        &self.location
    }

    fn write(&self, out: &mut String) {
        out.push_str("  <url>\n    <loc>");
        out.push_str(&escape(&self.location));
        out.push_str("</loc>\n");
        if let Some(date) = &self.last_modified {
            let _ = writeln!(out, "    <lastmod>{}</lastmod>", escape(date));
        }
        if let Some(freq) = self.change_freq {
            let _ = writeln!(out, "    <changefreq>{}</changefreq>", freq.as_str());
        }
        if let Some(priority) = self.priority {
            let _ = writeln!(out, "    <priority>{priority:.1}</priority>");
        }
        for (lang, url) in &self.alternates {
            let _ = writeln!(
                out,
                "    <xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\"/>",
                escape(lang),
                escape(url)
            );
        }
        out.push_str("  </url>\n");
    }
}

/// A list of pages, rendered as one or more sitemap files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sitemap {
    entries: Vec<Entry>,
}

impl Sitemap {
    /// An empty sitemap.
    pub fn new() -> Sitemap {
        Sitemap::default()
    }

    /// Adds a page.
    pub fn add(&mut self, entry: Entry) -> &mut Sitemap {
        self.entries.push(entry);
        self
    }

    /// The number of pages.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if there are no pages.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn render_slice(entries: &[Entry]) -> String {
        let mut out = String::with_capacity(128 + entries.len() * 96);
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        out.push_str("<!-- Generated by Lyxvo.ai -->\n");
        out.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"");
        if entries.iter().any(|e| !e.alternates.is_empty()) {
            out.push_str(" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\"");
        }
        out.push_str(">\n");
        for entry in entries {
            entry.write(&mut out);
        }
        out.push_str("</urlset>\n");
        out
    }

    /// Renders every page into one file.
    ///
    /// # Panics
    ///
    /// Panics if there are more than [`MAX_URLS`] pages; use
    /// [`Sitemap::render_pages`] for large sites.
    pub fn render(&self) -> String {
        assert!(
            self.entries.len() <= MAX_URLS,
            "[Lyxvo.ai] a sitemap holds at most {MAX_URLS} URLs; use render_pages"
        );
        Sitemap::render_slice(&self.entries)
    }

    /// Renders the pages into files of at most `per_file` URLs (capped at
    /// [`MAX_URLS`]). An empty sitemap gives one empty file.
    pub fn render_pages(&self, per_file: usize) -> Vec<String> {
        let per_file = per_file.clamp(1, MAX_URLS);
        if self.entries.is_empty() {
            return vec![Sitemap::render_slice(&[])];
        }
        self.entries
            .chunks(per_file)
            .map(Sitemap::render_slice)
            .collect()
    }
}

/// A sitemap index listing several sitemap files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SitemapIndex {
    sitemaps: Vec<(String, Option<String>)>,
}

impl SitemapIndex {
    /// An empty index.
    pub fn new() -> SitemapIndex {
        SitemapIndex::default()
    }

    /// Adds a sitemap file by absolute URL, with an optional W3C last-modified date.
    ///
    /// # Panics
    ///
    /// Panics if the URL is not absolute or the date is not in W3C format.
    pub fn add(
        &mut self,
        location: impl Into<String>,
        last_modified: Option<&str>,
    ) -> &mut SitemapIndex {
        let location = location.into();
        check_url(&location);
        if let Some(date) = last_modified {
            assert!(
                is_w3c_date(date),
                "[Lyxvo.ai] sitemap dates use W3C format: {date:?}"
            );
        }
        self.sitemaps
            .push((location, last_modified.map(str::to_owned)));
        self
    }

    /// Renders the index file.
    pub fn render(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Generated by Lyxvo.ai -->\n",
        );
        out.push_str("<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for (location, date) in &self.sitemaps {
            let _ = writeln!(out, "  <sitemap>\n    <loc>{}</loc>", escape(location));
            if let Some(date) = date {
                let _ = writeln!(out, "    <lastmod>{}</lastmod>", escape(date));
            }
            out.push_str("  </sitemap>\n");
        }
        out.push_str("</sitemapindex>\n");
        out
    }
}
