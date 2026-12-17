// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! JSON numbers.

use std::fmt;

#[derive(Clone, Copy, Debug)]
enum Repr {
    Int(i64),
    UInt(u64),
    Float(f64),
}

/// A JSON number. Integers that fit `i64` or `u64` are kept exact.
#[derive(Clone, Copy, Debug)]
pub struct Number(Repr);

impl Number {
    /// Creates a number from a float; returns `None` for NaN and infinities,
    /// which JSON cannot represent.
    pub fn from_f64(value: f64) -> Option<Number> {
        value.is_finite().then_some(Number(Repr::Float(value)))
    }

    /// Returns `true` if the number is held as an integer.
    pub fn is_integer(&self) -> bool {
        !matches!(self.0, Repr::Float(_))
    }

    /// The value as `i64`, if it is an integer in range.
    pub fn as_i64(&self) -> Option<i64> {
        match self.0 {
            Repr::Int(v) => Some(v),
            Repr::UInt(v) => i64::try_from(v).ok(),
            Repr::Float(_) => None,
        }
    }

    /// The value as `u64`, if it is a non-negative integer in range.
    pub fn as_u64(&self) -> Option<u64> {
        match self.0 {
            Repr::Int(v) => u64::try_from(v).ok(),
            Repr::UInt(v) => Some(v),
            Repr::Float(_) => None,
        }
    }

    /// The value as `f64` (large integers may lose precision).
    pub fn as_f64(&self) -> f64 {
        match self.0 {
            Repr::Int(v) => v as f64,
            Repr::UInt(v) => v as f64,
            Repr::Float(v) => v,
        }
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Number) -> bool {
        match (self.0, other.0) {
            (Repr::Float(a), Repr::Float(b)) => a == b,
            (Repr::Float(_), _) | (_, Repr::Float(_)) => false,
            _ => self.as_i64() == other.as_i64() && self.as_u64() == other.as_u64(),
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Repr::Int(v) => write!(f, "{v}"),
            Repr::UInt(v) => write!(f, "{v}"),
            // Debug gives the shortest text that reads back to the same
            // value, always with a `.` or an exponent, e.g. `1.0` or `1e21`.
            Repr::Float(v) => write!(f, "{v:?}"),
        }
    }
}

macro_rules! from_signed {
    ($($t:ty)*) => {$(
        impl From<$t> for Number {
            fn from(value: $t) -> Number {
                Number(Repr::Int(i64::from(value)))
            }
        }
    )*};
}

macro_rules! from_unsigned {
    ($($t:ty)*) => {$(
        impl From<$t> for Number {
            fn from(value: $t) -> Number {
                Number(Repr::UInt(u64::from(value)))
            }
        }
    )*};
}

from_signed!(i8 i16 i32 i64);
from_unsigned!(u8 u16 u32 u64);

impl From<isize> for Number {
    fn from(value: isize) -> Number {
        Number(Repr::Int(value as i64))
    }
}

impl From<usize> for Number {
    fn from(value: usize) -> Number {
        Number(Repr::UInt(value as u64))
    }
}

pub(crate) fn parse_number(text: &str, is_integer: bool) -> Option<Number> {
    if is_integer {
        if let Ok(v) = text.parse::<i64>() {
            return Some(Number(Repr::Int(v)));
        }
        if let Ok(v) = text.parse::<u64>() {
            return Some(Number(Repr::UInt(v)));
        }
    }
    text.parse::<f64>().ok().and_then(Number::from_f64)
}
