// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Inline content: emphasis, code, links, images and breaks.

use crate::html::{entity, normalize_url, raw_tag_len, unescape};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Inline {
    Text(String),
    Code(String),
    Html(String),
    Emph(Vec<Inline>),
    Strong(Vec<Inline>),
    Strike(Vec<Inline>),
    Link {
        dest: String,
        title: Option<String>,
        children: Vec<Inline>,
    },
    Image {
        dest: String,
        title: Option<String>,
        alt: Vec<Inline>,
    },
    SoftBreak,
    HardBreak,
}

#[derive(Debug)]
enum Node {
    Inline(Inline),
    Delim {
        ch: char,
        original: usize,
        remaining: usize,
        open: bool,
        close: bool,
    },
}

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace() && !c.is_control())
}

pub(crate) struct InlineParser {
    pub allow_html: bool,
    pub refs: std::collections::HashMap<String, (String, Option<String>)>,
}

/// Normalizes a link label for matching: case-folded, whitespace collapsed.
pub(crate) fn normalize_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace('ß', "ss")
}

impl InlineParser {
    pub fn parse(&self, text: &str) -> Vec<Inline> {
        self.parse_with(text, true, 0)
    }

    fn parse_with(&self, text: &str, links: bool, depth: usize) -> Vec<Inline> {
        // Link text nested deeper than this is read as plain text.
        let links = links && depth < 16;
        let images = depth < 16;
        let mut nodes: Vec<Node> = Vec::new();
        let mut buf = String::new();
        let flush = |buf: &mut String, nodes: &mut Vec<Node>| {
            if !buf.is_empty() {
                nodes.push(Node::Inline(Inline::Text(std::mem::take(buf))));
            }
        };
        let brackets = bracket_map(text);
        let mut pos = 0;
        while pos < text.len() {
            let rest = &text[pos..];
            let c = rest.chars().next().unwrap_or('\0');
            match c {
                '\\' => {
                    let next = rest[1..].chars().next();
                    match next {
                        Some(n) if n.is_ascii_punctuation() => {
                            buf.push(n);
                            pos += 2;
                        }
                        Some('\n') => {
                            flush(&mut buf, &mut nodes);
                            nodes.push(Node::Inline(Inline::HardBreak));
                            pos += 2;
                            pos += text[pos..].len() - text[pos..].trim_start_matches(' ').len();
                        }
                        _ => {
                            buf.push('\\');
                            pos += 1;
                        }
                    }
                }
                '`' => {
                    let run = rest.chars().take_while(|x| *x == '`').count();
                    match find_code_end(&rest[run..], run) {
                        Some((content_len, total)) => {
                            flush(&mut buf, &mut nodes);
                            let raw = rest[run..run + content_len].replace('\n', " ");
                            let code = if raw.len() >= 2
                                && raw.starts_with(' ')
                                && raw.ends_with(' ')
                                && !raw.trim().is_empty()
                            {
                                raw[1..raw.len() - 1].to_owned()
                            } else {
                                raw
                            };
                            nodes.push(Node::Inline(Inline::Code(code)));
                            pos += run + total;
                        }
                        None => {
                            buf.push_str(&rest[..run]);
                            pos += run;
                        }
                    }
                }
                '<' => {
                    if let Some((inline, len)) = self.angle(rest) {
                        flush(&mut buf, &mut nodes);
                        nodes.push(Node::Inline(inline));
                        pos += len;
                    } else {
                        buf.push('<');
                        pos += 1;
                    }
                }
                '!' if images && rest.starts_with("![") => {
                    let close = brackets
                        .get(&(pos + 1))
                        .copied()
                        .unwrap_or_else(|| closing_bracket(&rest[1..], usize::MAX));
                    if let Some((label, dest, title, len)) =
                        close.and_then(|close| self.link_or_ref(&rest[1..], close))
                    {
                        flush(&mut buf, &mut nodes);
                        let alt = self.parse_with(label, true, depth + 1);
                        nodes.push(Node::Inline(Inline::Image { dest, title, alt }));
                        pos += 1 + len;
                    } else {
                        buf.push('!');
                        pos += 1;
                    }
                }
                '[' if links => {
                    let close = brackets
                        .get(&pos)
                        .copied()
                        .unwrap_or_else(|| closing_bracket(rest, usize::MAX));
                    let link = close
                        .and_then(|close| self.link_or_ref(rest, close))
                        .and_then(|(label, dest, title, len)| {
                            let children = self.parse_with(label, true, depth + 1);
                            (!contains_link(&children)).then_some((
                                Inline::Link {
                                    dest,
                                    title,
                                    children,
                                },
                                len,
                            ))
                        });
                    if let Some((link, len)) = link {
                        flush(&mut buf, &mut nodes);
                        nodes.push(Node::Inline(link));
                        pos += len;
                    } else {
                        buf.push('[');
                        pos += 1;
                    }
                }
                '*' | '_' | '~' => {
                    let run = rest.chars().take_while(|x| *x == c).count();
                    let before = text[..pos].chars().next_back();
                    let after = rest[run..].chars().next();
                    let prev_ws = before.is_none_or(char::is_whitespace);
                    let next_ws = after.is_none_or(char::is_whitespace);
                    let prev_p = before.is_some_and(is_punct);
                    let next_p = after.is_some_and(is_punct);
                    let left = !next_ws && (!next_p || prev_ws || prev_p);
                    let right = !prev_ws && (!prev_p || next_ws || next_p);
                    let (open, close) = match c {
                        '_' => (left && (!right || prev_p), right && (!left || next_p)),
                        '~' if run > 2 => (false, false),
                        _ => (left, right),
                    };
                    flush(&mut buf, &mut nodes);
                    nodes.push(Node::Delim {
                        ch: c,
                        original: run,
                        remaining: run,
                        open,
                        close,
                    });
                    pos += run;
                }
                '&' => match entity(rest) {
                    Some((decoded, len)) => {
                        buf.push_str(&decoded);
                        pos += len;
                    }
                    None => {
                        buf.push('&');
                        pos += 1;
                    }
                },
                '\n' => {
                    let trailing = buf.len() - buf.trim_end_matches(' ').len();
                    buf.truncate(buf.len() - trailing);
                    flush(&mut buf, &mut nodes);
                    nodes.push(Node::Inline(if trailing >= 2 {
                        Inline::HardBreak
                    } else {
                        Inline::SoftBreak
                    }));
                    pos += 1;
                    pos += text[pos..].len() - text[pos..].trim_start_matches(' ').len();
                }
                c => {
                    buf.push(c);
                    pos += c.len_utf8();
                }
            }
        }
        flush(&mut buf, &mut nodes);
        merge_text(process_emphasis(nodes))
    }

    fn angle(&self, rest: &str) -> Option<(Inline, usize)> {
        if let Some((len, email)) = autolink(rest) {
            let inner = &rest[1..len - 1];
            let dest = if email {
                format!("mailto:{}", normalize_url(inner))
            } else {
                normalize_url(inner)
            };
            let children = vec![Inline::Text(inner.to_owned())];
            return Some((
                Inline::Link {
                    dest,
                    title: None,
                    children,
                },
                len,
            ));
        }
        if self.allow_html {
            let len = raw_tag_len(rest)?;
            return Some((Inline::Html(rest[..len].to_owned()), len));
        }
        None
    }
}

impl InlineParser {
    /// An inline link, or a full, collapsed or shortcut reference link.
    fn link_or_ref<'t>(
        &self,
        text: &'t str,
        close: usize,
    ) -> Option<(&'t str, String, Option<String>, usize)> {
        if let Some(found) = link_parts(text, close) {
            return Some(found);
        }
        if self.refs.is_empty() {
            return None;
        }
        let label = &text[1..close];
        let after = &text[close + 1..];
        let (key, len) = if after.starts_with("[]") {
            (label, close + 3)
        } else if after.starts_with('[') {
            let end = closing_bracket(after, 1000)?;
            let inner = &after[1..end];
            if inner.contains('[') {
                return None;
            }
            (inner, close + 1 + end + 1)
        } else {
            (label, close + 1)
        };
        if key.len() > 999 || key.trim().is_empty() {
            return None;
        }
        let (dest, title) = self.refs.get(&normalize_label(key))?;
        Some((label, dest.clone(), title.clone(), len))
    }
}

fn contains_link(items: &[Inline]) -> bool {
    items.iter().any(|item| match item {
        Inline::Link { .. } => true,
        Inline::Emph(c) | Inline::Strong(c) | Inline::Strike(c) => contains_link(c),
        _ => false,
    })
}

fn autolink_len(rest: &str) -> Option<usize> {
    autolink(rest).map(|(len, _)| len)
}

/// Length of a URI or email autolink (`<https://lyxvo.ai>`) at the start of
/// `rest`, and whether it is an email address.
fn autolink(rest: &str) -> Option<(usize, bool)> {
    let end = rest.find('>')?;
    let inner = &rest[1..end];
    if inner.is_empty()
        || inner.contains(|c: char| c == '<' || c.is_ascii_whitespace() || c.is_control())
    {
        return None;
    }
    if let Some(colon) = inner.find(':') {
        let scheme = &inner[..colon];
        if (2..=32).contains(&scheme.len())
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        {
            return Some((end + 1, false));
        }
    }
    let (local, domain) = inner.split_once('@')?;
    let ok_local = !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c));
    let ok_domain = domain.split('.').all(|p| {
        !p.is_empty()
            && p.len() <= 63
            && !p.starts_with('-')
            && !p.ends_with('-')
            && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    });
    (ok_local && ok_domain).then_some((end + 1, true))
}

/// Finds a closing backtick run of exactly `run` characters; returns the
/// content length and the total length after the opening run.
fn find_code_end(text: &str, run: usize) -> Option<(usize, usize)> {
    let mut pos = 0;
    while pos < text.len() {
        let rest = &text[pos..];
        let next = rest.find('`')?;
        let start = pos + next;
        let len = text[start..].chars().take_while(|c| *c == '`').count();
        if len == run {
            return Some((start, start + len));
        }
        pos = start + len;
    }
    None
}

/// The longest link title accepted, in bytes; keeps scanning bounded.
const MAX_TITLE: usize = 8192;

/// Index of the `]` matching the `[` at the start of `text`, looking at
/// most `limit` bytes ahead.
pub(crate) fn closing_bracket(text: &str, limit: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0;
    let mut i = 0;
    loop {
        if i > limit {
            return None;
        }
        match bytes.get(i)? {
            b'\\' => i += 1,
            b'`' => {
                let run = text[i..].chars().take_while(|c| *c == '`').count();
                if let Some((_, total)) = find_code_end(&text[i + run..], run) {
                    i += run + total - 1;
                } else {
                    i += run - 1;
                }
            }
            b'<' => {
                if let Some(len) = autolink_len(&text[i..]).or_else(|| raw_tag_len(&text[i..])) {
                    i += len - 1;
                }
            }
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// Pairs every `[` with its matching `]` in one pass, with the same skipping
/// rules as [`closing_bracket`], so link parsing stays linear.
fn bracket_map(text: &str) -> std::collections::HashMap<usize, Option<usize>> {
    let bytes = text.as_bytes();
    let mut map = std::collections::HashMap::new();
    let mut stack = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'`' => {
                let run = text[i..].chars().take_while(|c| *c == '`').count();
                if let Some((_, total)) = find_code_end(&text[i + run..], run) {
                    i += run + total - 1;
                } else {
                    i += run - 1;
                }
            }
            b'<' => {
                if let Some(len) = autolink_len(&text[i..]).or_else(|| raw_tag_len(&text[i..])) {
                    i += len - 1;
                }
            }
            b'[' => stack.push(i),
            b']' => {
                if let Some(open) = stack.pop() {
                    map.insert(open, Some(i - open));
                }
            }
            _ => {}
        }
        i += 1;
    }
    for open in stack {
        map.insert(open, None);
    }
    map
}

/// Parses `[label](dest "title")` at the start of `text`, whose `]` is at `close`.
fn link_parts(text: &str, close: usize) -> Option<(&str, String, Option<String>, usize)> {
    let label = &text[1..close];
    let rest = text.get(close + 1..)?;
    let rest = rest.strip_prefix('(')?;
    let mut p = rest.len()
        - rest
            .trim_start_matches(|c: char| c.is_ascii_whitespace())
            .len();
    let after = &rest[p..];
    let (dest, used) = if let Some(inner) = after.strip_prefix('<') {
        let mut end = None;
        let mut chars = inner.char_indices();
        while let Some((idx, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '>' => {
                    end = Some(idx);
                    break;
                }
                '<' | '\n' => return None,
                _ => {}
            }
        }
        let end = end?;
        (unescape(&inner[..end]), end + 2)
    } else {
        let mut balance = 0i32;
        let mut end = after.len();
        let mut chars = after.char_indices().peekable();
        while let Some((idx, c)) = chars.next() {
            match c {
                '\\' => {
                    chars.next();
                }
                '(' => {
                    balance += 1;
                    if balance > 32 {
                        return None;
                    }
                }
                ')' if balance == 0 => {
                    end = idx;
                    break;
                }
                ')' => balance -= 1,
                c if c.is_ascii_whitespace() || c.is_control() => {
                    end = idx;
                    break;
                }
                _ => {}
            }
        }
        (unescape(&after[..end]), end)
    };
    p += used;
    let after = &rest[p..];
    let ws = after.len()
        - after
            .trim_start_matches(|c: char| c.is_ascii_whitespace())
            .len();
    let mut title = None;
    let after_ws = &after[ws..];
    if ws > 0 || after_ws.starts_with(['"', '\'', '(']) {
        if let Some(open) = after_ws
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '('))
        {
            if ws == 0 {
                return None;
            }
            let close_char = if open == '(' { ')' } else { open };
            let body = &after_ws[1..];
            let mut end = None;
            let mut chars = body.char_indices();
            while let Some((idx, c)) = chars.next() {
                if idx > MAX_TITLE {
                    return None;
                }
                if c == '\\' {
                    chars.next();
                } else if c == close_char {
                    end = Some(idx);
                    break;
                }
            }
            let end = end?;
            title = Some(unescape(&body[..end]));
            p += ws + 1 + end + 1;
        } else {
            p += ws;
        }
    }
    let after = &rest[p..];
    let ws = after.len()
        - after
            .trim_start_matches(|c: char| c.is_ascii_whitespace())
            .len();
    if !after[ws..].starts_with(')') {
        return None;
    }
    let total = close + 1 + 1 + p + ws + 1;
    Some((label, normalize_url(&dest), title, total))
}

/// Matches emphasis delimiters (CommonMark "process emphasis") and returns
/// the resulting inlines. Nodes live in an arena linked as a list, so every
/// match costs time proportional to what it wraps, not to the paragraph.
fn process_emphasis(nodes: Vec<Node>) -> Vec<Inline> {
    const NONE: usize = usize::MAX;
    let count = nodes.len();
    let mut arena: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    let mut order: Vec<usize> = (0..count).collect();
    let mut next: Vec<usize> = (1..=count)
        .map(|n| if n == count { NONE } else { n })
        .collect();
    let mut prev: Vec<usize> = (0..count)
        .map(|n| if n == 0 { NONE } else { n - 1 })
        .collect();
    let mut head = if count == 0 { NONE } else { 0 };
    let mut nest: Vec<usize> = vec![0; count];
    // Lowest position worth searching for an opener, per (character, closer
    // can open, closer length mod 3). This keeps unmatched runs linear.
    let mut bottom = [0usize; 18];
    let key = |ch: char, opens: bool, original: usize| {
        let c = match ch {
            '*' => 0,
            '_' => 1,
            _ => 2,
        };
        c * 6 + usize::from(opens) * 3 + original % 3
    };
    let delim = |arena: &Vec<Option<Node>>, i: usize| match arena[i] {
        Some(Node::Delim {
            ch,
            original,
            remaining,
            open,
            close,
        }) => Some((ch, original, remaining, open, close)),
        _ => None,
    };
    let mut cur = head;
    while cur != NONE {
        let Some((ch, close_orig, close_rem, closer_opens, can_close)) = delim(&arena, cur) else {
            cur = next[cur];
            continue;
        };
        if !can_close || close_rem == 0 {
            cur = next[cur];
            continue;
        }
        let k = key(ch, closer_opens, close_orig);
        let mut found = None;
        let mut j = prev[cur];
        while j != NONE && order[j] >= bottom[k] {
            if let Some((oc, original, remaining, true, opener_closes)) = delim(&arena, j) {
                let ok = oc == ch
                    && remaining > 0
                    && !(ch == '~' && remaining != close_rem)
                    && !((opener_closes || closer_opens)
                        && (original + close_orig) % 3 == 0
                        && !(original % 3 == 0 && close_orig % 3 == 0));
                if ok {
                    found = Some((j, remaining));
                    break;
                }
            }
            j = prev[j];
        }
        let Some((opener, open_rem)) = found else {
            bottom[k] = order[cur];
            cur = next[cur];
            continue;
        };
        for b in &mut bottom {
            *b = (*b).min(order[opener]);
        }
        let used = if ch == '~' {
            open_rem
        } else if open_rem >= 2 && close_rem >= 2 {
            2
        } else {
            1
        };
        let mut inner_nest = 0;
        let mut c = next[opener];
        while c != cur {
            inner_nest = inner_nest.max(nest[c]);
            c = next[c];
        }
        if inner_nest >= 32 {
            // Emphasis nested this deeply stays as plain text.
            bottom[k] = order[cur];
            cur = next[cur];
            continue;
        }
        // Collect and unlink everything between opener and closer.
        let mut children = Vec::new();
        let mut c = next[opener];
        while c != cur {
            if let Some(node) = arena[c].take() {
                children.push(into_inline(node));
            }
            c = next[c];
        }
        let children = merge_text(children);
        let wrapped = match (ch, used) {
            ('~', _) => Inline::Strike(children),
            (_, 2) => Inline::Strong(children),
            _ => Inline::Emph(children),
        };
        let id = arena.len();
        arena.push(Some(Node::Inline(wrapped)));
        order.push(order[opener]);
        nest.push(inner_nest + 1);
        next.push(cur);
        prev.push(opener);
        next[opener] = id;
        prev[cur] = id;
        for end in [opener, cur] {
            if let Some(Node::Delim { remaining, .. }) = &mut arena[end] {
                *remaining -= used;
            }
        }
        let unlink = |i: usize, next: &mut Vec<usize>, prev: &mut Vec<usize>, head: &mut usize| {
            let (p, n) = (prev[i], next[i]);
            if p == NONE {
                *head = n;
            } else {
                next[p] = n;
            }
            if n != NONE {
                prev[n] = p;
            }
        };
        if matches!(arena[opener], Some(Node::Delim { remaining: 0, .. })) {
            arena[opener] = None;
            unlink(opener, &mut next, &mut prev, &mut head);
        }
        if matches!(arena[cur], Some(Node::Delim { remaining: 0, .. })) {
            arena[cur] = None;
            let after = next[cur];
            unlink(cur, &mut next, &mut prev, &mut head);
            cur = after;
        }
    }
    let mut out = Vec::new();
    let mut c = head;
    while c != NONE {
        if let Some(node) = arena[c].take() {
            out.push(into_inline(node));
        }
        c = next[c];
    }
    out
}

fn into_inline(node: Node) -> Inline {
    match node {
        Node::Inline(inline) => inline,
        Node::Delim { ch, remaining, .. } => {
            Inline::Text(std::iter::repeat_n(ch, remaining).collect())
        }
    }
}

fn merge_text(items: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(items.len());
    for item in items {
        match (out.last_mut(), item) {
            (Some(Inline::Text(prev)), Inline::Text(next)) => prev.push_str(&next),
            (_, Inline::Text(t)) if t.is_empty() => {}
            (_, item) => out.push(item),
        }
    }
    out
}

/// The text content of inlines, for `alt` attributes and heading anchors.
pub(crate) fn plain_text(items: &[Inline], out: &mut String) {
    for item in items {
        match item {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Html(_) => {}
            Inline::Emph(c) | Inline::Strong(c) | Inline::Strike(c) => plain_text(c, out),
            Inline::Link { children, .. } => plain_text(children, out),
            Inline::Image { alt, .. } => plain_text(alt, out),
            Inline::SoftBreak | Inline::HardBreak => out.push(' '),
        }
    }
}
