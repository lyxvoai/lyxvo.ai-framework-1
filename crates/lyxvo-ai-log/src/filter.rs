// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Level filters per target.

use std::fmt;

use crate::Level;

/// Which records to write: a default level and per-target overrides.
///
/// A rule for `shop` also covers `shop::db` (targets are split on `::`), and
/// the longest matching rule wins. `off` disables a target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter {
    default: Option<Level>,
    rules: Vec<(String, Option<Level>)>,
}

/// A filter string could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterError(pub String);

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Lyxvo.ai] invalid log filter part {:?}", self.0)
    }
}

impl std::error::Error for FilterError {}

fn parse_level(text: &str) -> Result<Option<Level>, ()> {
    if text.trim().eq_ignore_ascii_case("off") {
        Ok(None)
    } else {
        text.parse().map(Some).map_err(|_| ())
    }
}

impl Filter {
    /// Writes records at `level` and above for every target.
    pub fn new(level: Level) -> Filter {
        Filter {
            default: Some(level),
            rules: Vec::new(),
        }
    }

    /// Writes nothing unless a rule enables a target.
    pub fn off() -> Filter {
        Filter {
            default: None,
            rules: Vec::new(),
        }
    }

    /// Adds a rule for `target` and the targets below it; `None` turns them off.
    pub fn rule(mut self, target: impl Into<String>, level: Option<Level>) -> Filter {
        let target = target.into();
        self.rules.retain(|(t, _)| *t != target);
        self.rules.push((target, level));
        self
    }

    /// Parses `level`, `target=level` and comma-separated lists of both,
    /// such as `warn,shop=debug,shop::db=off`.
    pub fn parse(text: &str) -> Result<Filter, FilterError> {
        let mut filter = Filter::new(Level::Info);
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let error = || FilterError(part.to_owned());
            match part.split_once('=') {
                Some((target, level)) => {
                    let target = target.trim();
                    if target.is_empty() {
                        return Err(error());
                    }
                    filter = filter.rule(target, parse_level(level).map_err(|()| error())?);
                }
                None => filter.default = parse_level(part).map_err(|()| error())?,
            }
        }
        Ok(filter)
    }

    fn covers(rule: &str, target: &str) -> bool {
        target == rule
            || target
                .strip_prefix(rule)
                .is_some_and(|rest| rest.starts_with("::"))
    }

    /// The level in effect for `target`, or `None` when it is off.
    pub fn level_for(&self, target: &str) -> Option<Level> {
        self.rules
            .iter()
            .filter(|(rule, _)| Filter::covers(rule, target))
            .max_by_key(|(rule, _)| rule.len())
            .map_or(self.default, |(_, level)| *level)
    }

    /// Returns `true` if a record at `level` for `target` passes.
    pub fn allows(&self, level: Level, target: &str) -> bool {
        self.level_for(target).is_some_and(|max| level <= max)
    }

    /// The most detailed level any target can reach.
    pub fn max_level(&self) -> Option<Level> {
        self.rules
            .iter()
            .map(|(_, l)| *l)
            .chain([self.default])
            .flatten()
            .max()
    }
}
