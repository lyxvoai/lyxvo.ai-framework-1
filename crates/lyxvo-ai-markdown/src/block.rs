// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Block structure.

use crate::html::{HtmlEnd, html_block_start};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Debug)]
pub(crate) enum Block {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(String),
    Code {
        lang: Option<String>,
        text: String,
    },
    Quote(Vec<Block>),
    List {
        start: Option<u64>,
        tight: bool,
        items: Vec<Item>,
    },
    Rule,
    Table {
        aligns: Vec<Align>,
        header: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Html(String),
}

#[derive(Debug)]
pub(crate) struct Item {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

/// Expands tabs in leading whitespace to 4-column stops.
fn expand(line: &str) -> String {
    if !line.starts_with([' ', '\t']) || !line.contains('\t') {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut col = 0;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        match c {
            ' ' => {
                out.push(' ');
                col += 1;
            }
            '\t' => {
                let n = 4 - col % 4;
                out.extend(std::iter::repeat_n(' ', n));
                col += n;
            }
            _ => break,
        }
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn fence(line: &str) -> Option<(char, usize, String)> {
    if indent(line) > 3 {
        return None;
    }
    let trimmed = line.trim_start();
    let c = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = trimmed.chars().take_while(|x| *x == c).count();
    if len < 3 {
        return None;
    }
    let info = trimmed[len..].trim();
    if c == '`' && info.contains('`') {
        return None;
    }
    Some((c, len, info.to_owned()))
}

fn atx_heading(line: &str) -> Option<(u8, String)> {
    if indent(line) > 3 {
        return None;
    }
    let trimmed = line.trim_start();
    let level = trimmed.chars().take_while(|c| *c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut text = rest.trim();
    let without_hashes = text.trim_end_matches('#');
    if without_hashes.is_empty() || without_hashes.ends_with([' ', '\t']) {
        text = without_hashes.trim_end();
    }
    Some((level as u8, text.to_owned()))
}

fn thematic_break(line: &str) -> bool {
    if indent(line) > 3 {
        return false;
    }
    let chars: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    chars.len() >= 3 && matches!(chars[0], '-' | '*' | '_') && chars.iter().all(|c| *c == chars[0])
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Marker {
    ordered: Option<u64>,
    delim: char,
    content: usize,
    empty: bool,
}

fn list_marker(line: &str) -> Option<Marker> {
    let lead = indent(line);
    if lead > 3 {
        return None;
    }
    let rest = &line[lead..];
    let (ordered, delim, width) = match rest.chars().next()? {
        c @ ('-' | '*' | '+') => (None, c, 1),
        _ => {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            if digits == 0 || digits > 9 {
                return None;
            }
            let delim = rest[digits..]
                .chars()
                .next()
                .filter(|c| *c == '.' || *c == ')')?;
            (Some(rest[..digits].parse().ok()?), delim, digits + 1)
        }
    };
    let after = &rest[width..];
    if !after.is_empty() && !after.starts_with(' ') {
        return None;
    }
    let spaces = indent(after);
    let empty = after.trim().is_empty();
    let content = lead + width + if empty || spaces > 4 { 1 } else { spaces };
    Some(Marker {
        ordered,
        delim,
        content,
        empty,
    })
}

fn table_aligns(line: &str) -> Option<Vec<Align>> {
    let cells = split_row(line);
    if cells.is_empty() || !line.contains('-') {
        return None;
    }
    cells
        .iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            let dashes = cell.trim_matches(':');
            if dashes.is_empty() || !dashes.chars().all(|c| c == '-') {
                return None;
            }
            Some(match (left, right) {
                (true, true) => Align::Center,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                _ => Align::None,
            })
        })
        .collect()
}

pub(crate) fn split_row(line: &str) -> Vec<String> {
    let mut trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix('|') {
        trimmed = rest;
    }
    if trimmed.ends_with('|') && !trimmed.ends_with("\\|") {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell).trim().to_owned()),
            c => cell.push(c),
        }
    }
    cells.push(cell.trim().to_owned());
    cells
}

/// How deeply block quotes and lists may nest.
const MAX_NESTING: usize = 64;

pub(crate) type Refs = std::collections::HashMap<String, (String, Option<String>)>;

pub(crate) struct Parser {
    pub allow_html: bool,
    pub refs: std::cell::RefCell<Refs>,
}

fn skip_line_space(s: &str, mut i: usize, newlines: usize) -> (usize, usize) {
    let b = s.as_bytes();
    let mut seen = 0;
    while let Some(&c) = b.get(i) {
        match c {
            b' ' | b'\t' => i += 1,
            b'\n' if seen < newlines => {
                seen += 1;
                i += 1;
            }
            _ => break,
        }
    }
    (i, seen)
}

fn at_line_end(s: &str, i: usize) -> Option<usize> {
    let (j, _) = skip_line_space(s, i, 0);
    match s.as_bytes().get(j) {
        None => Some(j),
        Some(b'\n') => Some(j + 1),
        _ => None,
    }
}

/// Parses a link reference definition (`[label]: /url "title"`) at the start of `text`.
fn definition(text: &str) -> Option<(String, String, Option<String>, usize)> {
    if !text.starts_with('[') {
        return None;
    }
    let close = crate::inline::closing_bracket(text, 1000)?;
    let label = &text[1..close];
    if label.contains('[')
        || label.trim().is_empty()
        || label.len() > 999
        || text.as_bytes().get(close + 1) != Some(&b':')
    {
        return None;
    }
    let (start, _) = skip_line_space(text, close + 2, 1);
    let rest = &text[start..];
    let (dest, dest_len) = if let Some(inner) = rest.strip_prefix('<') {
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
        (&inner[..end], end + 2)
    } else {
        let mut depth = 0i32;
        let mut end = rest.len();
        for (idx, c) in rest.char_indices() {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return None,
                ')' => depth -= 1,
                c if c.is_ascii_whitespace() || c.is_control() => {
                    end = idx;
                    break;
                }
                _ => {}
            }
        }
        if end == 0 || depth != 0 {
            return None;
        }
        (&rest[..end], end)
    };
    let after_dest = start + dest_len;
    let finish = |title: Option<String>, consumed: usize| {
        let dest = crate::html::normalize_url(&crate::html::unescape(dest));
        Some((crate::inline::normalize_label(label), dest, title, consumed))
    };
    let (title_start, _) = skip_line_space(text, after_dest, 1);
    if title_start > after_dest {
        if let Some(open) = text[title_start..]
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '('))
        {
            let close_char = if open == '(' { ')' } else { open };
            let body = &text[title_start + 1..];
            let mut end = None;
            let mut chars = body.char_indices();
            while let Some((idx, c)) = chars.next() {
                if c == '\\' {
                    chars.next();
                } else if c == close_char {
                    end = Some(idx);
                    break;
                } else if open == '(' && c == '(' {
                    break;
                }
            }
            if let Some(end) = end {
                let title = &body[..end];
                let parts: Vec<&str> = title.split('\n').collect();
                let blank_line = parts.len() > 2
                    && parts[1..parts.len() - 1]
                        .iter()
                        .any(|l| l.trim().is_empty());
                if !blank_line {
                    if let Some(consumed) = at_line_end(text, title_start + 1 + end + 1) {
                        return finish(Some(crate::html::unescape(title)), consumed);
                    }
                }
            }
        }
    }
    let consumed = at_line_end(text, after_dest)?;
    finish(None, consumed)
}

impl Parser {
    /// Does `line` start a block that interrupts a paragraph?
    fn interrupts(&self, line: &str) -> bool {
        atx_heading(line).is_some()
            || fence(line).is_some()
            || thematic_break(line)
            || line.trim_start().starts_with('>') && indent(line) <= 3
            || list_marker(line).is_some_and(|m| !m.empty && m.ordered.is_none_or(|n| n == 1))
            || (self.allow_html && html_block_start(line).is_some_and(|(_, interrupts)| interrupts))
    }

    pub fn parse(&self, text: &str) -> Vec<Block> {
        // Definitions may come after their uses, so they are collected first.
        let lines: Vec<String> = text.lines().map(expand).collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        self.blocks(&refs, 0).0
    }

    /// Parses blocks; the flag says whether a blank line separates two of them.
    fn blocks(&self, lines: &[&str], depth: usize) -> (Vec<Block>, bool) {
        // Containers nested deeper than this are read as plain paragraphs,
        // so hostile input cannot exhaust the stack.
        let containers = depth < MAX_NESTING;
        let mut blocks = Vec::new();
        let mut i = 0;
        let mut saw_blank = false;
        let mut loose = false;
        while i < lines.len() {
            let line = lines[i];
            if is_blank(line) {
                saw_blank = !blocks.is_empty();
                i += 1;
                continue;
            }
            if saw_blank {
                loose = true;
                saw_blank = false;
            }
            if let Some((c, len, info)) = fence(line) {
                let fence_indent = indent(line);
                let mut text = String::new();
                i += 1;
                while i < lines.len() {
                    if let Some((c2, len2, info2)) = fence(lines[i]) {
                        if c2 == c && len2 >= len && info2.is_empty() {
                            i += 1;
                            break;
                        }
                    }
                    let l = lines[i];
                    let strip = indent(l).min(fence_indent);
                    text.push_str(&l[strip..]);
                    text.push('\n');
                    i += 1;
                }
                let lang = info.split_whitespace().next().map(crate::html::unescape);
                blocks.push(Block::Code { lang, text });
                continue;
            }
            if indent(line) >= 4 {
                let mut text_lines = Vec::new();
                while i < lines.len() && (indent(lines[i]) >= 4 || is_blank(lines[i])) {
                    text_lines.push(lines[i].get(4..).unwrap_or(""));
                    i += 1;
                }
                while text_lines.last().is_some_and(|l| is_blank(l)) {
                    text_lines.pop();
                }
                let mut text = text_lines.join("\n");
                text.push('\n');
                blocks.push(Block::Code { lang: None, text });
                continue;
            }
            if let Some((level, text)) = atx_heading(line) {
                blocks.push(Block::Heading { level, text });
                i += 1;
                continue;
            }
            if thematic_break(line) {
                blocks.push(Block::Rule);
                i += 1;
                continue;
            }
            if containers && indent(line) <= 3 && line.trim_start().starts_with('>') {
                let mut inner = Vec::new();
                let mut lazy_ok = false;
                while i < lines.len() {
                    let l = lines[i];
                    let t = l.trim_start();
                    if indent(l) <= 3 && t.starts_with('>') {
                        let content = t[1..].strip_prefix(' ').unwrap_or(&t[1..]);
                        lazy_ok =
                            !is_blank(content) && fence(content).is_none() && indent(content) < 4;
                        inner.push(content);
                    } else if lazy_ok && !is_blank(l) && !self.interrupts(l) {
                        inner.push(l);
                    } else {
                        break;
                    }
                    i += 1;
                }
                blocks.push(Block::Quote(self.blocks(&inner, depth + 1).0));
                continue;
            }
            if let Some(marker) = list_marker(line).filter(|_| containers) {
                let (block, next, ended_blank) = self.list(lines, i, marker, depth);
                blocks.push(block);
                i = next;
                saw_blank = ended_blank;
                continue;
            }
            if let Some((end, _)) = html_block_start(line).filter(|_| self.allow_html) {
                let mut html = String::new();
                while i < lines.len() {
                    let l = lines[i];
                    if end == HtmlEnd::Blank && is_blank(l) {
                        break;
                    }
                    html.push_str(l);
                    html.push('\n');
                    i += 1;
                    if let HtmlEnd::Contains(close) = end {
                        if l.to_ascii_lowercase().contains(close) {
                            break;
                        }
                    }
                }
                blocks.push(Block::Html(html));
                continue;
            }
            if line.contains('|') {
                if let Some(aligns) = lines.get(i + 1).and_then(|l| table_aligns(l)) {
                    let header = split_row(line);
                    if header.len() == aligns.len() {
                        i += 2;
                        let mut rows = Vec::new();
                        while i < lines.len() && !is_blank(lines[i]) && !self.interrupts(lines[i]) {
                            let mut row = split_row(lines[i]);
                            row.resize(header.len(), String::new());
                            rows.push(row);
                            i += 1;
                        }
                        blocks.push(Block::Table {
                            aligns,
                            header,
                            rows,
                        });
                        continue;
                    }
                }
            }
            // Paragraph, possibly turned into a heading by an underline.
            let mut text_lines: Vec<&str> = vec![line.trim_start()];
            i += 1;
            let mut setext = None;
            while i < lines.len() {
                let l = lines[i];
                if is_blank(l) {
                    break;
                }
                let t = l.trim();
                if indent(l) <= 3
                    && !t.is_empty()
                    && (t.chars().all(|c| c == '=') || t.chars().all(|c| c == '-'))
                {
                    setext = Some(if t.starts_with('=') { 1 } else { 2 });
                    i += 1;
                    break;
                }
                if self.interrupts(l) {
                    break;
                }
                text_lines.push(l.trim_start());
                i += 1;
            }
            let joined = text_lines.join("\n");
            let mut rest = joined.as_str();
            while let Some((label, dest, title, consumed)) = definition(rest) {
                self.refs.borrow_mut().entry(label).or_insert((dest, title));
                rest = &rest[consumed..];
            }
            let text = rest.trim_end().to_owned();
            if text.is_empty() {
                continue;
            }
            blocks.push(match setext {
                Some(level) => Block::Heading { level, text },
                None => Block::Paragraph(text),
            });
        }
        (blocks, loose)
    }

    fn list(
        &self,
        lines: &[&str],
        mut i: usize,
        first: Marker,
        depth: usize,
    ) -> (Block, usize, bool) {
        let mut items = Vec::new();
        let mut tight = true;
        let mut marker = first;
        loop {
            let mut item_lines: Vec<String> = Vec::new();
            let first_line = lines[i];
            item_lines.push(first_line.get(marker.content..).unwrap_or("").to_owned());
            i += 1;
            let mut last_blank = marker.empty;
            while i < lines.len() {
                let l = lines[i];
                if is_blank(l) {
                    if marker.empty && item_lines.len() == 1 {
                        break;
                    }
                    item_lines.push(String::new());
                    last_blank = true;
                } else if indent(l) >= marker.content {
                    item_lines.push(l[marker.content..].to_owned());
                    last_blank = false;
                } else if !last_blank && !self.interrupts(l) && list_marker(l).is_none() {
                    // Lazy paragraph continuation; the indent keeps it from
                    // starting a block inside the item.
                    item_lines.push(format!("    {}", l.trim_start()));
                } else {
                    break;
                }
                i += 1;
            }
            let mut trailing_blank = false;
            while item_lines.last().is_some_and(|l| l.trim().is_empty()) && item_lines.len() > 1 {
                item_lines.pop();
                trailing_blank = true;
            }
            // Task list item.
            let mut task = None;
            if let Some(first) = item_lines.first_mut() {
                for (prefix, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
                    if let Some(rest) = first.strip_prefix(prefix) {
                        task = Some(done);
                        *first = rest.to_owned();
                        break;
                    }
                }
            }
            let refs: Vec<&str> = item_lines.iter().map(String::as_str).collect();
            let (blocks, item_loose) = self.blocks(&refs, depth + 1);
            if item_loose {
                tight = false;
            }
            items.push(Item { task, blocks });
            let mut j = i;
            while j < lines.len() && is_blank(lines[j]) {
                j += 1;
                trailing_blank = true;
            }
            let next = lines.get(j).and_then(|l| list_marker(l));
            match next {
                Some(m)
                    if m.delim == marker.delim
                        && m.ordered.is_some() == marker.ordered.is_some()
                        && !thematic_break(lines[j]) =>
                {
                    if trailing_blank {
                        tight = false;
                    }
                    marker = m;
                    i = j;
                }
                _ => {
                    let start = first.ordered;
                    return (
                        Block::List {
                            start,
                            tight,
                            items,
                        },
                        i,
                        trailing_blank,
                    );
                }
            }
        }
    }
}
