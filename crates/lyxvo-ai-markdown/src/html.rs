// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Recognizing raw HTML tags, entities and link URLs.

fn tag_name_len(s: &str) -> usize {
    let b = s.as_bytes();
    if !b.first().is_some_and(u8::is_ascii_alphabetic) {
        return 0;
    }
    b.iter()
        .take_while(|c| c.is_ascii_alphanumeric() || **c == b'-')
        .count()
}

fn skip_ws(s: &str, i: usize) -> usize {
    i + s[i..]
        .bytes()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
        .count()
}

/// Length of an open tag, closing tag, comment, processing instruction,
/// declaration or CDATA section at the start of `s`.
pub(crate) fn raw_tag_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() != Some(&b'<') {
        return None;
    }
    if let Some(rest) = s.strip_prefix("<!--") {
        if rest.starts_with('>') || rest.starts_with("->") {
            return Some(4 + if rest.starts_with('>') { 1 } else { 2 });
        }
        return rest.find("-->").map(|e| 4 + e + 3);
    }
    if let Some(rest) = s.strip_prefix("<?") {
        return rest.find("?>").map(|e| 2 + e + 2);
    }
    if let Some(rest) = s.strip_prefix("<![CDATA[") {
        return rest.find("]]>").map(|e| 9 + e + 3);
    }
    if s.starts_with("<!") && b.get(2).is_some_and(u8::is_ascii_alphabetic) {
        return s.find('>').map(|e| e + 1);
    }
    if let Some(rest) = s.strip_prefix("</") {
        let n = tag_name_len(rest);
        if n == 0 {
            return None;
        }
        let i = skip_ws(s, 2 + n);
        return (b.get(i) == Some(&b'>')).then_some(i + 1);
    }
    let n = tag_name_len(&s[1..]);
    if n == 0 {
        return None;
    }
    let mut i = 1 + n;
    loop {
        let j = skip_ws(s, i);
        match b.get(j) {
            Some(b'>') => return Some(j + 1),
            Some(b'/') if b.get(j + 1) == Some(&b'>') => return Some(j + 2),
            _ => {}
        }
        if j == i {
            return None; // attributes need whitespace before them
        }
        let name = s[j..]
            .bytes()
            .enumerate()
            .take_while(|&(k, c)| {
                if k == 0 {
                    c.is_ascii_alphabetic() || c == b'_' || c == b':'
                } else {
                    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'-')
                }
            })
            .count();
        if name == 0 {
            return None;
        }
        i = j + name;
        let k = skip_ws(s, i);
        if b.get(k) == Some(&b'=') {
            let v = skip_ws(s, k + 1);
            match b.get(v) {
                Some(q @ (b'"' | b'\'')) => {
                    let end = s[v + 1..].find(char::from(*q))?;
                    i = v + 1 + end + 1;
                }
                Some(_) => {
                    let len = s[v..]
                        .bytes()
                        .take_while(|c| {
                            !matches!(
                                c,
                                b' ' | b'\t'
                                    | b'\n'
                                    | b'\r'
                                    | b'"'
                                    | b'\''
                                    | b'='
                                    | b'<'
                                    | b'>'
                                    | b'`'
                            )
                        })
                        .count();
                    if len == 0 {
                        return None;
                    }
                    i = v + len;
                }
                None => return None,
            }
        }
    }
}

const BLOCK_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// How an HTML block ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HtmlEnd {
    Contains(&'static str),
    Blank,
}

/// Recognizes the start of an HTML block. The boolean says whether it may
/// interrupt a paragraph.
pub(crate) fn html_block_start(line: &str) -> Option<(HtmlEnd, bool)> {
    let lead = line.len() - line.trim_start_matches(' ').len();
    if lead > 3 {
        return None;
    }
    let t = &line[lead..];
    let lower = t.to_ascii_lowercase();
    for (open, close) in [
        ("<pre", "</pre>"),
        ("<script", "</script>"),
        ("<style", "</style>"),
        ("<textarea", "</textarea>"),
    ] {
        if let Some(rest) = lower.strip_prefix(open) {
            if rest.is_empty() || rest.starts_with([' ', '\t', '>']) {
                return Some((HtmlEnd::Contains(close), true));
            }
        }
    }
    if t.starts_with("<!--") {
        return Some((HtmlEnd::Contains("-->"), true));
    }
    if t.starts_with("<?") {
        return Some((HtmlEnd::Contains("?>"), true));
    }
    if t.starts_with("<![CDATA[") {
        return Some((HtmlEnd::Contains("]]>"), true));
    }
    if t.starts_with("<!") && t.as_bytes().get(2).is_some_and(u8::is_ascii_alphabetic) {
        return Some((HtmlEnd::Contains(">"), true));
    }
    let after = lower
        .strip_prefix("</")
        .or_else(|| lower.strip_prefix('<'))?;
    let n = tag_name_len(after);
    if n > 0 && BLOCK_TAGS.contains(&&after[..n]) {
        let rest = &after[n..];
        if rest.is_empty() || rest.starts_with([' ', '\t', '>']) || rest.starts_with("/>") {
            return Some((HtmlEnd::Blank, true));
        }
    }
    let len = raw_tag_len(t)?;
    let is_open_or_close = t
        .as_bytes()
        .get(1)
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'/');
    (is_open_or_close && t[len..].trim().is_empty() && !t[..len].contains('\n'))
        .then_some((HtmlEnd::Blank, false))
}

/// Decodes one character reference at the start of `s` (`&amp;`, `&#35;`).
pub(crate) fn entity(s: &str) -> Option<(String, usize)> {
    let end = s.bytes().take(34).position(|b| b == b';')?;
    let body = &s[1..end];
    let valid = match body.strip_prefix('#') {
        Some(num) => {
            !num.is_empty()
                && num
                    .trim_start_matches(['x', 'X'])
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit())
        }
        None => !body.is_empty() && body.bytes().all(|b| b.is_ascii_alphanumeric()),
    };
    if !valid {
        return None;
    }
    let slice = &s[..=end];
    let decoded = lyxvo_ai_html::unescape(slice);
    (decoded != slice).then(|| (decoded.into_owned(), end + 1))
}

/// Decodes backslash escapes and character references.
pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap_or('\0');
        if c == '\\' && rest[1..].starts_with(|n: char| n.is_ascii_punctuation()) {
            out.push_str(&rest[1..2]);
            i += 2;
        } else if c == '&' {
            match entity(rest) {
                Some((decoded, len)) => {
                    out.push_str(&decoded);
                    i += len;
                }
                None => {
                    out.push('&');
                    i += 1;
                }
            }
        } else {
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// Percent-encodes characters that are not allowed in a URL, keeping
/// existing `%XX` escapes.
pub(crate) fn normalize_url(url: &str) -> String {
    const KEEP: &str = ";/?:@&=+$,-_.!~*'()#";
    let bytes = url.as_bytes();
    let mut out = String::with_capacity(url.len());
    for (i, &b) in bytes.iter().enumerate() {
        let valid_escape = b == b'%'
            && bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit);
        if b.is_ascii_alphanumeric() || KEEP.as_bytes().contains(&b) || valid_escape {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
