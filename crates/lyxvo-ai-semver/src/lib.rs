// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! # Lyxvo.ai semver
//!
//! Semantic Versioning 2.0.0 for Lyxvo.ai, built from scratch by PT LYXVO
//! DIGITAL TEKNOLOGI on the Rust standard library: strict version parsing,
//! precedence ordering and version requirements.
//!
//! ```
//! use lyxvo_ai_semver::{Requirement, Version};
//!
//! let version = Version::parse("1.4.2-beta.1+build.7").unwrap();
//! assert!(version < Version::parse("1.4.2").unwrap());
//!
//! let req = Requirement::parse(">=1.2, <2").unwrap();
//! assert!(req.matches(&Version::parse("1.9.0").unwrap()));
//! assert!(!req.matches(&Version::parse("2.0.0").unwrap()));
//! ```
//!
//! See <https://lyxvo.ai>.

#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::fmt;

/// Why a version or requirement could not be parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(&'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[Lyxvo.ai] invalid version: {}", self.0)
    }
}

impl std::error::Error for Error {}

/// One dot-separated pre-release identifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Identifier {
    /// A numeric identifier, compared as a number.
    Numeric(u64),
    /// An alphanumeric identifier, compared in ASCII order.
    Alphanumeric(String),
}

impl Ord for Identifier {
    fn cmp(&self, other: &Identifier) -> Ordering {
        match (self, other) {
            (Identifier::Numeric(a), Identifier::Numeric(b)) => a.cmp(b),
            (Identifier::Numeric(_), Identifier::Alphanumeric(_)) => Ordering::Less,
            (Identifier::Alphanumeric(_), Identifier::Numeric(_)) => Ordering::Greater,
            (Identifier::Alphanumeric(a), Identifier::Alphanumeric(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for Identifier {
    fn partial_cmp(&self, other: &Identifier) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Identifier::Numeric(n) => write!(f, "{n}"),
            Identifier::Alphanumeric(s) => f.write_str(s),
        }
    }
}

/// A semantic version such as `1.4.2-beta.1+build.7`.
///
/// Equality and ordering follow SemVer precedence, so build metadata is
/// ignored: `1.0.0+a == 1.0.0+b`.
#[derive(Clone, Debug)]
pub struct Version {
    /// Incompatible API changes.
    pub major: u64,
    /// Backward compatible features.
    pub minor: u64,
    /// Backward compatible fixes.
    pub patch: u64,
    /// Pre-release identifiers; empty for a release.
    pub pre: Vec<Identifier>,
    /// Build metadata identifiers.
    pub build: Vec<String>,
}

fn number(text: &str, what: &'static str) -> Result<u64, Error> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error(what));
    }
    if text.len() > 1 && text.starts_with('0') {
        return Err(Error("leading zero"));
    }
    text.parse().map_err(|_| Error("number too large"))
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

impl Version {
    /// A release version.
    pub const fn new(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
            pre: Vec::new(),
            build: Vec::new(),
        }
    }

    /// Parses a version strictly by the SemVer 2.0.0 grammar (no `v`
    /// prefix, no missing parts, no leading zeros).
    pub fn parse(text: &str) -> Result<Version, Error> {
        let (rest, build) = match text.split_once('+') {
            Some((rest, build)) => (rest, Some(build)),
            None => (text, None),
        };
        let (core, pre) = match rest.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (rest, None),
        };
        let mut parts = core.split('.');
        let (Some(major), Some(minor), Some(patch), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(Error("expected major.minor.patch"));
        };
        let mut version = Version::new(
            number(major, "major")?,
            number(minor, "minor")?,
            number(patch, "patch")?,
        );
        if let Some(pre) = pre {
            for ident in pre.split('.') {
                if ident.is_empty() || !ident.bytes().all(is_ident_char) {
                    return Err(Error("pre-release identifier"));
                }
                version
                    .pre
                    .push(if ident.bytes().all(|b| b.is_ascii_digit()) {
                        Identifier::Numeric(number(ident, "pre-release identifier")?)
                    } else {
                        Identifier::Alphanumeric(ident.to_string())
                    });
            }
        }
        if let Some(build) = build {
            for ident in build.split('.') {
                if ident.is_empty() || !ident.bytes().all(is_ident_char) {
                    return Err(Error("build identifier"));
                }
                version.build.push(ident.to_string());
            }
        }
        Ok(version)
    }

    /// Whether this is a pre-release.
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    /// The next major version, `2.0.0` for `1.4.2`.
    pub fn bump_major(&self) -> Version {
        Version::new(self.major + 1, 0, 0)
    }

    /// The next minor version, `1.5.0` for `1.4.2`.
    pub fn bump_minor(&self) -> Version {
        Version::new(self.major, self.minor + 1, 0)
    }

    /// The next patch version, `1.4.3` for `1.4.2`, or the release itself
    /// for a pre-release (`1.4.2-rc.1` gives `1.4.2`).
    pub fn bump_patch(&self) -> Version {
        if self.is_prerelease() {
            Version::new(self.major, self.minor, self.patch)
        } else {
            Version::new(self.major, self.minor, self.patch + 1)
        }
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Version) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version {}

impl std::hash::Hash for Version {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (self.major, self.minor, self.patch, &self.pre).hash(state);
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Version) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Version) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        for (i, ident) in self.pre.iter().enumerate() {
            write!(f, "{}{ident}", if i == 0 { '-' } else { '.' })?;
        }
        for (i, ident) in self.build.iter().enumerate() {
            write!(f, "{}{ident}", if i == 0 { '+' } else { '.' })?;
        }
        Ok(())
    }
}

impl std::str::FromStr for Version {
    type Err = Error;
    fn from_str(text: &str) -> Result<Version, Error> {
        Version::parse(text)
    }
}

/// A comparison operator in a [`Requirement`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `=1.2.3`: exactly, or `=1.2` for any 1.2.x.
    Exact,
    /// `>1.2.3`
    Greater,
    /// `>=1.2.3`
    GreaterEq,
    /// `<1.2.3`
    Less,
    /// `<=1.2.3`
    LessEq,
    /// `~1.2.3`: patch updates only.
    Tilde,
    /// `^1.2.3` or a bare `1.2.3`: updates that keep the left-most non-zero part.
    Caret,
    /// `1.2.*` or `*`.
    Wildcard,
}

/// One comparator: an operator and a possibly partial version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparator {
    /// The operator.
    pub op: Op,
    /// Major part.
    pub major: Option<u64>,
    /// Minor part, if given.
    pub minor: Option<u64>,
    /// Patch part, if given.
    pub patch: Option<u64>,
    /// Pre-release identifiers, if given.
    pub pre: Vec<Identifier>,
}

/// A version requirement: comparators separated by commas, all of which
/// must match, such as `>=1.2, <2`.
///
/// A pre-release version only matches if some comparator names a
/// pre-release of the same `major.minor.patch`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    /// The comparators.
    pub comparators: Vec<Comparator>,
}

impl Requirement {
    /// Parses a requirement. A bare version means `^`; `*` matches every release.
    pub fn parse(text: &str) -> Result<Requirement, Error> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error("empty requirement"));
        }
        let comparators = text
            .split(',')
            .map(|part| Comparator::parse(part.trim()))
            .collect::<Result<_, _>>()?;
        Ok(Requirement { comparators })
    }

    /// Whether `version` satisfies every comparator.
    pub fn matches(&self, version: &Version) -> bool {
        if !self.comparators.iter().all(|c| c.matches(version)) {
            return false;
        }
        if !version.is_prerelease() {
            return true;
        }
        self.comparators.iter().any(|c| {
            !c.pre.is_empty()
                && c.major == Some(version.major)
                && c.minor == Some(version.minor)
                && c.patch == Some(version.patch)
        })
    }

    /// The highest version in `versions` that matches.
    pub fn best_match<'a>(
        &self,
        versions: impl IntoIterator<Item = &'a Version>,
    ) -> Option<&'a Version> {
        versions.into_iter().filter(|v| self.matches(v)).max()
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, c) in self.comparators.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

impl Comparator {
    fn parse(text: &str) -> Result<Comparator, Error> {
        let (op, rest) = [
            (">=", Op::GreaterEq),
            ("<=", Op::LessEq),
            (">", Op::Greater),
            ("<", Op::Less),
            ("=", Op::Exact),
            ("~", Op::Tilde),
            ("^", Op::Caret),
        ]
        .iter()
        .find_map(|(prefix, op)| {
            text.strip_prefix(prefix)
                .map(|rest| (Some(*op), rest.trim_start()))
        })
        .unwrap_or((None, text));
        if rest.is_empty() {
            return Err(Error("missing version in requirement"));
        }
        let (core, pre) = match rest.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (rest, None),
        };
        let mut parts = core.split('.');
        let mut field = |name| -> Result<Option<u64>, Error> {
            match parts.next() {
                None => Ok(None),
                Some("*" | "x" | "X") => Ok(None),
                Some(n) => number(n, name).map(Some),
            }
        };
        let major = field("major")?;
        let minor = field("minor")?;
        let patch = field("patch")?;
        if parts.next().is_some() {
            return Err(Error("too many version parts"));
        }
        let wildcard = core.contains(['*', 'x', 'X']);
        if wildcard && op.is_some_and(|op| op != Op::Exact) {
            return Err(Error("wildcards cannot follow an operator"));
        }
        if (major.is_none() && minor.is_some()) || (minor.is_none() && patch.is_some()) {
            return Err(Error("parts after a wildcard"));
        }
        let mut comparator = Comparator {
            op: if wildcard {
                Op::Wildcard
            } else {
                op.unwrap_or(Op::Caret)
            },
            major,
            minor,
            patch,
            pre: Vec::new(),
        };
        if let Some(pre) = pre {
            if patch.is_none() {
                return Err(Error("pre-release needs a full version"));
            }
            comparator.pre = Version::parse(&format!("0.0.0-{pre}"))?.pre;
        }
        if comparator.major.is_none() && comparator.op != Op::Wildcard {
            return Err(Error("missing major version"));
        }
        Ok(comparator)
    }

    fn lower(&self) -> Version {
        Version {
            major: self.major.unwrap_or(0),
            minor: self.minor.unwrap_or(0),
            patch: self.patch.unwrap_or(0),
            pre: self.pre.clone(),
            build: Vec::new(),
        }
    }

    /// Whether `version` satisfies this comparator (ignoring the
    /// pre-release rule of [`Requirement::matches`]).
    pub fn matches(&self, v: &Version) -> bool {
        let low = self.lower();
        // The exclusive upper bound of a partial version: =1.2 means <1.3.0-0.
        let partial_upper = || match (self.major, self.minor, self.patch) {
            (Some(ma), None, _) => Some(Version::new(ma + 1, 0, 0)),
            (Some(ma), Some(mi), None) => Some(Version::new(ma, mi + 1, 0)),
            _ => None,
        };
        let below = |upper: Version| {
            let mut floor = upper;
            floor.pre = vec![Identifier::Numeric(0)];
            *v < floor
        };
        match self.op {
            Op::Exact | Op::Wildcard => match partial_upper() {
                Some(upper) => *v >= low && below(upper),
                None if self.major.is_none() => true,
                None => *v == low,
            },
            Op::Greater => match partial_upper() {
                Some(upper) => {
                    let mut floor = upper;
                    floor.pre = vec![Identifier::Numeric(0)];
                    *v >= floor
                }
                None => *v > low,
            },
            Op::GreaterEq => *v >= low,
            Op::Less => {
                let mut bound = low;
                if bound.pre.is_empty() {
                    bound.pre = vec![Identifier::Numeric(0)];
                }
                *v < bound
            }
            Op::LessEq => match partial_upper() {
                Some(upper) => below(upper),
                None => *v <= low,
            },
            Op::Tilde => {
                let upper = match (self.major, self.minor) {
                    (Some(ma), Some(mi)) => Version::new(ma, mi + 1, 0),
                    (Some(ma), None) => Version::new(ma + 1, 0, 0),
                    _ => return true,
                };
                *v >= low && below(upper)
            }
            Op::Caret => {
                let (ma, mi, pa) = (self.major.unwrap_or(0), self.minor, self.patch);
                let upper = if ma > 0 {
                    Version::new(ma + 1, 0, 0)
                } else {
                    match (mi, pa) {
                        (None, _) => Version::new(1, 0, 0),
                        (Some(mi), _) if mi > 0 => Version::new(0, mi + 1, 0),
                        (Some(_), None) => Version::new(0, 1, 0),
                        (Some(mi), Some(pa)) => Version::new(0, mi, pa + 1),
                    }
                };
                *v >= low && below(upper)
            }
        }
    }
}

impl fmt::Display for Comparator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let op = match self.op {
            Op::Exact => "=",
            Op::Greater => ">",
            Op::GreaterEq => ">=",
            Op::Less => "<",
            Op::LessEq => "<=",
            Op::Tilde => "~",
            Op::Caret => "^",
            Op::Wildcard => "",
        };
        f.write_str(op)?;
        let star = |part: Option<u64>| part.map_or("*".to_string(), |n| n.to_string());
        match (self.major, self.minor, self.patch) {
            (None, _, _) => f.write_str("*")?,
            (Some(ma), None, _) if self.op == Op::Wildcard => write!(f, "{ma}.*")?,
            (Some(ma), Some(mi), None) if self.op == Op::Wildcard => write!(f, "{ma}.{mi}.*")?,
            (Some(ma), mi, pa) => {
                write!(f, "{ma}")?;
                if let Some(mi) = mi {
                    write!(f, ".{mi}")?;
                    if pa.is_some() {
                        write!(f, ".{}", star(pa))?;
                    }
                }
            }
        }
        for (i, ident) in self.pre.iter().enumerate() {
            write!(f, "{}{ident}", if i == 0 { '-' } else { '.' })?;
        }
        Ok(())
    }
}
