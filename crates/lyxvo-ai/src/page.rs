// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Complete HTML documents with SEO metadata.

use lyxvo_ai_html::{escape_attr, escape_text};
use lyxvo_ai_json::Value;
use lyxvo_ai_server::{Reply, Response};

/// A full HTML page: the `<head>` with everything search engines and
/// social networks read, and the `<body>` you provide.
///
/// Every page is rendered on the server, so view-source shows the whole
/// content and crawlers need no JavaScript.
///
/// ```
/// use lyxvo_ai::Page;
///
/// let html = Page::new("Pricing · Lyxvo.ai")
///     .lang("id")
///     .description("Simple pricing for every team.")
///     .canonical("https://lyxvo.ai/pricing")
///     .image("https://lyxvo.ai/og/pricing.png")
///     .body("<h1>Pricing</h1>")
///     .render();
///
/// assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"id\">"));
/// assert!(html.contains(r#"<link rel="canonical" href="https://lyxvo.ai/pricing">"#));
/// assert!(html.contains(r#"<meta property="og:image" content="https://lyxvo.ai/og/pricing.png">"#));
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    title: String,
    lang: String,
    description: Option<String>,
    canonical: Option<String>,
    image: Option<String>,
    site_name: Option<String>,
    kind: String,
    noindex: bool,
    alternates: Vec<(String, String)>,
    stylesheets: Vec<String>,
    json_ld: Vec<Value>,
    head: String,
    body: String,
}

impl Page {
    /// A page with a title, in English, of type `website`.
    pub fn new(title: impl Into<String>) -> Page {
        Page {
            title: title.into(),
            lang: "en".into(),
            description: None,
            canonical: None,
            image: None,
            site_name: None,
            kind: "website".into(),
            noindex: false,
            alternates: Vec::new(),
            stylesheets: Vec::new(),
            json_ld: Vec::new(),
            head: String::new(),
            body: String::new(),
        }
    }

    /// The page language, such as `id` or `en-US`.
    pub fn lang(mut self, lang: impl Into<String>) -> Page {
        self.lang = lang.into();
        self
    }

    /// The meta description, shown under the title in search results.
    pub fn description(mut self, description: impl Into<String>) -> Page {
        self.description = Some(description.into());
        self
    }

    /// The one absolute URL this content should be indexed under.
    pub fn canonical(mut self, url: impl Into<String>) -> Page {
        self.canonical = Some(url.into());
        self
    }

    /// An absolute image URL for link previews (`og:image`).
    pub fn image(mut self, url: impl Into<String>) -> Page {
        self.image = Some(url.into());
        self
    }

    /// The site name for link previews (`og:site_name`).
    pub fn site_name(mut self, name: impl Into<String>) -> Page {
        self.site_name = Some(name.into());
        self
    }

    /// The Open Graph type, such as `article`. Default: `website`.
    pub fn kind(mut self, kind: impl Into<String>) -> Page {
        self.kind = kind.into();
        self
    }

    /// Asks search engines not to index the page (`noindex, follow`).
    pub fn noindex(mut self) -> Page {
        self.noindex = true;
        self
    }

    /// The same page in another language (`hreflang`), with an absolute URL.
    pub fn alternate(mut self, lang: impl Into<String>, url: impl Into<String>) -> Page {
        self.alternates.push((lang.into(), url.into()));
        self
    }

    /// Links a stylesheet.
    pub fn stylesheet(mut self, href: impl Into<String>) -> Page {
        self.stylesheets.push(href.into());
        self
    }

    /// Adds structured data (`application/ld+json`), such as an `Article`
    /// or `BreadcrumbList` object. It is escaped so it cannot close the
    /// script element.
    pub fn json_ld(mut self, data: Value) -> Page {
        self.json_ld.push(data);
        self
    }

    /// Raw HTML appended to `<head>`. It is not escaped.
    pub fn head(mut self, html: impl AsRef<str>) -> Page {
        self.head.push_str(html.as_ref());
        self
    }

    /// The body HTML. It is not escaped: escape untrusted text with
    /// [`html::escape_text`](crate::html::escape_text).
    pub fn body(mut self, html: impl Into<String>) -> Page {
        self.body = html.into();
        self
    }

    /// The whole document.
    pub fn render(&self) -> String {
        let mut out = String::with_capacity(1024 + self.body.len());
        let meta = |out: &mut String, attr: &str, key: &str, value: &str| {
            out.push_str(&format!(
                "<meta {attr}=\"{key}\" content=\"{}\">\n",
                escape_attr(value)
            ));
        };
        out.push_str(&format!(
            "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n",
            escape_attr(&self.lang)
        ));
        out.push_str("<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        out.push_str(&format!("<title>{}</title>\n", escape_text(&self.title)));
        if let Some(description) = &self.description {
            meta(&mut out, "name", "description", description);
        }
        if self.noindex {
            meta(&mut out, "name", "robots", "noindex, follow");
        }
        if let Some(canonical) = &self.canonical {
            out.push_str(&format!(
                "<link rel=\"canonical\" href=\"{}\">\n",
                escape_attr(canonical)
            ));
        }
        for (lang, url) in &self.alternates {
            out.push_str(&format!(
                "<link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">\n",
                escape_attr(lang),
                escape_attr(url)
            ));
        }
        meta(&mut out, "property", "og:title", &self.title);
        meta(&mut out, "property", "og:type", &self.kind);
        if let Some(description) = &self.description {
            meta(&mut out, "property", "og:description", description);
        }
        if let Some(canonical) = &self.canonical {
            meta(&mut out, "property", "og:url", canonical);
        }
        if let Some(site_name) = &self.site_name {
            meta(&mut out, "property", "og:site_name", site_name);
        }
        if let Some(image) = &self.image {
            meta(&mut out, "property", "og:image", image);
        }
        meta(
            &mut out,
            "name",
            "twitter:card",
            if self.image.is_some() {
                "summary_large_image"
            } else {
                "summary"
            },
        );
        meta(&mut out, "name", "generator", &crate::identity());
        for href in &self.stylesheets {
            out.push_str(&format!(
                "<link rel=\"stylesheet\" href=\"{}\">\n",
                escape_attr(href)
            ));
        }
        for data in &self.json_ld {
            out.push_str("<script type=\"application/ld+json\">");
            out.push_str(&lyxvo_ai_json::to_string_script_safe(data));
            out.push_str("</script>\n");
        }
        out.push_str(&self.head);
        out.push_str("</head>\n<body>\n");
        out.push_str(&self.body);
        out.push_str("\n</body>\n</html>\n");
        out
    }
}

impl Reply for Page {
    fn into_response(self) -> Response {
        Response::html(self.render())
    }
}
