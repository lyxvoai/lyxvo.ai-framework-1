// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Reading the `Cookie` request header.

/// Iterator over `(name, value)` pairs of a `Cookie` header, returned by [`parse`].
#[derive(Clone, Debug)]
pub struct Cookies<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Cookies<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        while !self.rest.is_empty() {
            let (pair, rest) = self.rest.split_once(';').unwrap_or((self.rest, ""));
            self.rest = rest;
            let Some((name, value)) = pair.split_once('=') else {
                continue;
            };
            let name = name.trim_matches([' ', '\t']);
            if name.is_empty() {
                continue;
            }
            let value = value.trim_matches([' ', '\t']);
            let value = value
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(value);
            return Some((name, value));
        }
        None
    }
}

/// Parses a `Cookie` request header into `(name, value)` pairs, in order.
///
/// Surrounding whitespace and double quotes around a value are removed.
/// Pairs without `=` or with an empty name are skipped. Values are not
/// decoded.
pub fn parse(header: &str) -> Cookies<'_> {
    Cookies { rest: header }
}

/// Returns the value of the first cookie called `name`.
pub fn get<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    parse(header).find(|(n, _)| *n == name).map(|(_, v)| v)
}
