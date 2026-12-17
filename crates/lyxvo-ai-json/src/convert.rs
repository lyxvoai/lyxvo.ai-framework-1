// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Converting Rust types to and from JSON values.

use std::collections::BTreeMap;

use crate::{Error, ErrorKind, Map, Number, Value};

/// Types that can be written as JSON.
///
/// ```
/// use lyxvo_ai_json::{Map, ToJson, Value};
///
/// struct Post {
///     title: String,
///     tags: Vec<String>,
/// }
///
/// impl ToJson for Post {
///     fn to_json(&self) -> Value {
///         Map::new().with("title", self.title.to_json()).with("tags", self.tags.to_json()).into()
///     }
/// }
///
/// let post = Post { title: "Hello".into(), tags: vec!["lyxvo.ai".into()] };
/// assert_eq!(post.to_json().to_string(), r#"{"title":"Hello","tags":["lyxvo.ai"]}"#);
/// ```
pub trait ToJson {
    /// Converts `self` to a JSON value.
    fn to_json(&self) -> Value;
}

/// Types that can be read from JSON.
///
/// ```
/// use lyxvo_ai_json::{parse, Error, FromJson, Value};
///
/// struct Post {
///     title: String,
///     stars: u32,
/// }
///
/// impl FromJson for Post {
///     fn from_json(value: &Value) -> Result<Self, Error> {
///         let object = Map::from_json(value)?;
///         Ok(Post { title: object.require("title")?, stars: object.require("stars")? })
///     }
/// }
/// # use lyxvo_ai_json::Map;
///
/// let post = Post::from_json(&parse(r#"{"title": "Hello", "stars": 5}"#).unwrap()).unwrap();
/// assert_eq!((post.title.as_str(), post.stars), ("Hello", 5));
/// ```
pub trait FromJson: Sized {
    /// Reads a value of this type.
    fn from_json(value: &Value) -> Result<Self, Error>;
}

fn wrong(expected: &'static str) -> Error {
    Error::new(ErrorKind::WrongType(expected))
}

impl Map {
    /// Reads the field `key`, failing with [`ErrorKind::MissingField`] if absent.
    pub fn require<T: FromJson>(&self, key: &str) -> Result<T, Error> {
        match self.get(key) {
            Some(value) => T::from_json(value),
            None => Err(Error::new(ErrorKind::MissingField(key.to_owned()))),
        }
    }

    /// Reads the field `key` if present and not `null`.
    pub fn optional<T: FromJson>(&self, key: &str) -> Result<Option<T>, Error> {
        match self.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => T::from_json(value).map(Some),
        }
    }
}

impl Value {
    /// Reads this value as `T`.
    pub fn decode<T: FromJson>(&self) -> Result<T, Error> {
        T::from_json(self)
    }
}

impl ToJson for Value {
    fn to_json(&self) -> Value {
        self.clone()
    }
}

impl FromJson for Value {
    fn from_json(value: &Value) -> Result<Self, Error> {
        Ok(value.clone())
    }
}

impl ToJson for Map {
    fn to_json(&self) -> Value {
        Value::Object(self.clone())
    }
}

impl FromJson for Map {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value.as_object().cloned().ok_or_else(|| wrong("object"))
    }
}

impl ToJson for bool {
    fn to_json(&self) -> Value {
        Value::Bool(*self)
    }
}

impl FromJson for bool {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value.as_bool().ok_or_else(|| wrong("boolean"))
    }
}

macro_rules! integers {
    ($($t:ty)*) => {$(
        impl ToJson for $t {
            fn to_json(&self) -> Value {
                Value::Number(Number::from(*self))
            }
        }

        impl FromJson for $t {
            fn from_json(value: &Value) -> Result<Self, Error> {
                let number = value.as_number().ok_or_else(|| wrong("integer"))?;
                number
                    .as_i64()
                    .and_then(|v| <$t>::try_from(v).ok())
                    .or_else(|| number.as_u64().and_then(|v| <$t>::try_from(v).ok()))
                    .ok_or_else(|| wrong(concat!("integer in range of ", stringify!($t))))
            }
        }
    )*};
}

integers!(i8 i16 i32 i64 isize u8 u16 u32 u64 usize);

impl ToJson for f64 {
    fn to_json(&self) -> Value {
        Value::from(*self)
    }
}

impl FromJson for f64 {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value.as_f64().ok_or_else(|| wrong("number"))
    }
}

impl ToJson for f32 {
    fn to_json(&self) -> Value {
        Value::from(*self)
    }
}

impl FromJson for f32 {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value
            .as_f64()
            .map(|v| v as f32)
            .ok_or_else(|| wrong("number"))
    }
}

impl ToJson for str {
    fn to_json(&self) -> Value {
        Value::String(self.to_owned())
    }
}

impl ToJson for String {
    fn to_json(&self) -> Value {
        Value::String(self.clone())
    }
}

impl FromJson for String {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| wrong("string"))
    }
}

impl<T: ToJson + ?Sized> ToJson for &T {
    fn to_json(&self) -> Value {
        (**self).to_json()
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToJson::to_json)
    }
}

impl<T: FromJson> FromJson for Option<T> {
    fn from_json(value: &Value) -> Result<Self, Error> {
        match value {
            Value::Null => Ok(None),
            other => T::from_json(other).map(Some),
        }
    }
}

impl<T: ToJson> ToJson for [T] {
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Value {
        self.as_slice().to_json()
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    fn from_json(value: &Value) -> Result<Self, Error> {
        value
            .as_array()
            .ok_or_else(|| wrong("array"))?
            .iter()
            .map(T::from_json)
            .collect()
    }
}

impl<T: ToJson> ToJson for BTreeMap<String, T> {
    fn to_json(&self) -> Value {
        Value::Object(self.iter().map(|(k, v)| (k.clone(), v.to_json())).collect())
    }
}

impl<T: FromJson> FromJson for BTreeMap<String, T> {
    fn from_json(value: &Value) -> Result<Self, Error> {
        let map = value.as_object().ok_or_else(|| wrong("object"))?;
        map.iter()
            .map(|(k, v)| Ok((k.to_owned(), T::from_json(v)?)))
            .collect()
    }
}
