// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Markdown content collections: blog posts, docs and pages written as
//! `.md` files with TOML front matter.
//!
//! ```text
//! +++
//! title = "Launching Lyxvo.ai"
//! description = "Why we built a framework from scratch."
//! date = 2026-12-19
//! tags = ["news", "rust"]
//! +++
//!
//! # Launching Lyxvo.ai
//! ...
//! ```
//!
//! ```
//! use lyxvo_ai::content::Collection;
//!
//! let posts = Collection::from_sources([
//!     ("launch.md", "+++\ntitle = \"Launching Lyxvo.ai\"\ndate = 2026-12-19\n+++\nHello **world**."),
//!     ("draft.md", "+++\ntitle = \"Soon\"\ndraft = true\n+++\nNot yet."),
//! ])
//! .unwrap();
//!
//! let post = posts.get("launch").unwrap();
//! assert_eq!(post.title, "Launching Lyxvo.ai");
//! assert_eq!(post.html, "<p>Hello <strong>world</strong>.</p>\n");
//! assert_eq!(posts.published().count(), 1);
//! ```

use std::fmt;
use std::path::{Path, PathBuf};

use lyxvo_ai_markdown::{Heading, Markdown};
use lyxvo_ai_toml::{Table, Value};

/// One document of a collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The URL slug: the `slug` field, or the file path without `.md`
    /// (`guides/setup.md` gives `guides/setup`).
    pub slug: String,
    /// The `title` field, or the first heading, or the slug.
    pub title: String,
    /// The `description` field.
    pub description: Option<String>,
    /// The `date` field as `YYYY-MM-DD` (a TOML date or a string).
    pub date: Option<String>,
    /// The `updated` field as `YYYY-MM-DD`.
    pub updated: Option<String>,
    /// The `tags` field.
    pub tags: Vec<String>,
    /// The `draft` field; drafts are left out of [`Collection::published`].
    pub draft: bool,
    /// The rendered HTML.
    pub html: String,
    /// Headings, for a table of contents.
    pub headings: Vec<Heading>,
    /// Words in the text, for reading time.
    pub words: usize,
    /// Every front matter field, for custom ones.
    pub front: Table,
}

impl Entry {
    /// Estimated minutes to read, at 200 words a minute (at least 1).
    pub fn reading_minutes(&self) -> usize {
        self.words.div_ceil(200).max(1)
    }
}

/// Why a collection could not be loaded.
#[derive(Debug)]
pub struct ContentError {
    /// The file at fault.
    pub file: String,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[Lyxvo.ai] content error in {}: {}",
            self.file, self.message
        )
    }
}

impl std::error::Error for ContentError {}

/// A set of documents, sorted newest first (undated ones last, by title).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    entries: Vec<Entry>,
}

fn date_string(value: &Value) -> Option<String> {
    match value {
        Value::Datetime(datetime) => datetime
            .date()
            .map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}")),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn parse_entry(name: &str, text: &str) -> Result<Entry, ContentError> {
    let error = |message: String| ContentError {
        file: name.to_string(),
        message,
    };
    let (front, body) = lyxvo_ai_markdown::front_matter(text);
    let front = match front {
        Some(front) => lyxvo_ai_toml::parse(front).map_err(|e| error(e.to_string()))?,
        None => Table::new(),
    };
    let text_field = |key: &str| -> Result<Option<String>, ContentError> {
        match front.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(other) => Err(error(format!(
                "`{key}` must be a string, not {}",
                other.type_name()
            ))),
        }
    };
    let date_field = |key: &str| -> Result<Option<String>, ContentError> {
        match front.get(key) {
            None => Ok(None),
            Some(value) => date_string(value)
                .map(Some)
                .ok_or_else(|| error(format!("`{key}` must be a date"))),
        }
    };
    let page = Markdown::new().allow_html(true).render(body);
    let stem = name.trim_end_matches(".md").replace('\\', "/");
    let slug = match text_field("slug")? {
        Some(slug) => slug,
        None => stem
            .split('/')
            .map(lyxvo_ai_slug::slugify)
            .collect::<Vec<_>>()
            .join("/"),
    };
    let title = match text_field("title")? {
        Some(title) => title,
        None => page
            .headings
            .first()
            .map_or_else(|| slug.clone(), |h| h.text.clone()),
    };
    let tags = match front.get("tags") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| error("`tags` must hold strings".into()))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(error("`tags` must be an array".into())),
    };
    let draft = match front.get("draft") {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| error("`draft` must be true or false".into()))?,
    };
    Ok(Entry {
        slug,
        title,
        description: text_field("description")?,
        date: date_field("date")?,
        updated: date_field("updated")?,
        tags,
        draft,
        words: body.split_whitespace().count(),
        html: page.html,
        headings: page.headings,
        front,
    })
}

impl Collection {
    /// Builds a collection from `(file name, text)` pairs, for example
    /// files embedded with `include_str!`.
    pub fn from_sources<'a>(
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Collection, ContentError> {
        let mut entries = Vec::new();
        for (name, text) in sources {
            let entry = parse_entry(name, text)?;
            if entries.iter().any(|e: &Entry| e.slug == entry.slug) {
                return Err(ContentError {
                    file: name.to_string(),
                    message: format!("duplicate slug `{}`", entry.slug),
                });
            }
            entries.push(entry);
        }
        entries.sort_by(|a, b| match (&a.date, &b.date) {
            (Some(x), Some(y)) => y.cmp(x).then_with(|| a.title.cmp(&b.title)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.title.cmp(&b.title),
        });
        Ok(Collection { entries })
    }

    /// Loads every `.md` file under `folder`, including subfolders.
    pub fn load(folder: impl AsRef<Path>) -> Result<Collection, ContentError> {
        let folder = folder.as_ref();
        let mut files = Vec::new();
        collect(folder, folder, &mut files)?;
        files.sort();
        let mut sources = Vec::new();
        for (name, path) in &files {
            let text = std::fs::read_to_string(path).map_err(|e| ContentError {
                file: name.clone(),
                message: e.to_string(),
            })?;
            sources.push((name.clone(), text));
        }
        Collection::from_sources(sources.iter().map(|(n, t)| (n.as_str(), t.as_str())))
    }

    /// The entry with this slug, drafts included.
    pub fn get(&self, slug: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.slug == slug)
    }

    /// Published entries (not drafts), newest first.
    pub fn published(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| !e.draft)
    }

    /// Every entry, drafts included.
    pub fn all(&self) -> &[Entry] {
        &self.entries
    }

    /// Published entries with a tag.
    pub fn tagged<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = &'a Entry> + 'a {
        self.published()
            .filter(move |e| e.tags.iter().any(|t| t == tag))
    }

    /// Every tag of published entries, sorted, with its count.
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for tag in self.published().flat_map(|e| &e.tags) {
            match counts.iter_mut().find(|(t, _)| t == tag) {
                Some((_, n)) => *n += 1,
                None => counts.push((tag.clone(), 1)),
            }
        }
        counts.sort();
        counts
    }

    /// Sitemap entries for published entries at `{base}/{slug}`, with
    /// `lastmod` from `updated` or `date`.
    pub fn sitemap_entries(&self, base: &str) -> Vec<lyxvo_ai_sitemap::Entry> {
        let base = base.trim_end_matches('/');
        self.published()
            .map(|e| {
                let entry = lyxvo_ai_sitemap::Entry::new(format!("{base}/{}", e.slug));
                match e.updated.as_ref().or(e.date.as_ref()) {
                    Some(date) if lyxvo_ai_toml::Datetime::parse(date).is_some() => {
                        entry.last_modified(date.clone())
                    }
                    _ => entry,
                }
            })
            .collect()
    }
}

fn collect(
    root: &Path,
    folder: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), ContentError> {
    let error = |e: std::io::Error| ContentError {
        file: folder.display().to_string(),
        message: e.to_string(),
    };
    for item in std::fs::read_dir(folder).map_err(error)? {
        let path = item.map_err(error)?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, out)?;
        } else if name.ends_with(".md") {
            let relative = path.strip_prefix(root).unwrap_or(&path);
            let parts: Vec<&str> = relative.iter().filter_map(|p| p.to_str()).collect();
            out.push((parts.join("/"), path.clone()));
        }
    }
    Ok(())
}
