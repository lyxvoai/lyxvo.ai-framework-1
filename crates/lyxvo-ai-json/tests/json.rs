// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai json.

use std::collections::BTreeMap;

use lyxvo_ai_json::*;

#[test]
fn accepts_valid_documents() {
    let valid = [
        "null",
        "true",
        "false",
        "0",
        "-0",
        "1",
        "-1",
        "1.5",
        "1e10",
        "1E+2",
        "1e-2",
        "-0.0e0",
        "\"\"",
        "\"a\"",
        "[]",
        "{}",
        " [ 1 , 2 ] ",
        "{\"a\":{\"b\":[null]}}",
        "\t\r\n 1 \n",
        "\"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u0041\\u00e9\\ud83d\\ude80\"",
        "123456789012345678901234567890",
        "18446744073709551615",
        "-9223372036854775808",
        "\"\u{7f}é日本🚀\"",
    ];
    for input in valid {
        assert!(
            parse(input).is_ok(),
            "should accept {input:?}: {:?}",
            parse(input)
        );
    }
}

#[test]
fn rejects_invalid_documents() {
    let invalid = [
        "",
        " ",
        "nul",
        "True",
        "01",
        "-",
        "1.",
        ".5",
        "1e",
        "1e+",
        "+1",
        "0x10",
        "NaN",
        "Infinity",
        "[1,]",
        "[,1]",
        "{\"a\":1,}",
        "{a:1}",
        "{'a':1}",
        "{\"a\" 1}",
        "[1 2]",
        "\"abc",
        "\"\\x\"",
        "\"\\u12\"",
        "\"\\ud800\"",
        "\"\\udc00\"",
        "\"\\ud800\\u0041\"",
        "\"tab\there\"",
        "[1]]",
        "1 2",
        "{}x",
        "[",
        "{",
        "\"\\",
        "1e400",
        "\u{feff}1",
        "/* c */ 1",
    ];
    for input in invalid {
        assert!(parse(input).is_err(), "should reject {input:?}");
    }
}

#[test]
fn values_and_numbers() {
    let value = parse(r#"{"i": -5, "u": 18446744073709551615, "f": 2.5, "big": 1e300, "s": "x", "b": true, "n": null}"#).unwrap();
    assert_eq!(value.get("i").and_then(Value::as_i64), Some(-5));
    assert_eq!(value.get("i").and_then(Value::as_u64), None);
    assert_eq!(value.get("u").and_then(Value::as_u64), Some(u64::MAX));
    assert_eq!(value.get("u").and_then(Value::as_i64), None);
    assert_eq!(value.get("f").and_then(Value::as_f64), Some(2.5));
    assert!(
        !value
            .get("f")
            .and_then(Value::as_number)
            .unwrap()
            .is_integer()
    );
    assert_eq!(value.get("big").and_then(Value::as_f64), Some(1e300));
    assert_eq!(value.get("s").and_then(Value::as_str), Some("x"));
    assert_eq!(value.get("b").and_then(Value::as_bool), Some(true));
    assert!(value.get("n").unwrap().is_null());
    assert_eq!(value.get("missing"), None);
    assert_eq!(value.type_name(), "object");
}

#[test]
fn strings_decode_escapes() {
    let value = parse(r#""\u0041\u00e9\ud83d\ude80\n\/""#).unwrap();
    assert_eq!(value.as_str(), Some("Aé🚀\n/"));
}

#[test]
fn objects_keep_order_and_last_duplicate() {
    let value = parse(r#"{"z":1,"a":2,"z":3}"#).unwrap();
    let map = value.as_object().unwrap();
    assert_eq!(map.keys().collect::<Vec<_>>(), ["z", "a"]);
    assert_eq!(map.get("z"), Some(&Value::from(3)));
}

#[test]
fn serialization() {
    let value = parse(r#" { "a" : [1, 2.5, -0.0, 1e21, "x\ny", true, null], "b": {} , "c": [] } "#)
        .unwrap();
    assert_eq!(
        value.to_string(),
        r#"{"a":[1,2.5,-0.0,1e21,"x\ny",true,null],"b":{},"c":[]}"#
    );
    assert_eq!(
        to_string_pretty(&value),
        "{\n  \"a\": [\n    1,\n    2.5,\n    -0.0,\n    1e21,\n    \"x\\ny\",\n    true,\n    null\n  ],\n  \"b\": {},\n  \"c\": []\n}"
    );
    assert_eq!(
        Value::from("\u{1}\u{1f}\"\\").to_string(),
        r#""\u0001\u001f\"\\""#
    );
    assert_eq!(Value::from(1.0).to_string(), "1.0");
    assert_eq!(Value::from(f64::NAN), Value::Null);
    let mut out = String::new();
    write_string(&mut out, "é");
    assert_eq!(out, "\"é\"");
}

#[test]
fn script_safe_output() {
    let value = Value::from(Map::new().with("html", "</script><!-- & \u{2028}\u{2029}"));
    let text = to_string_script_safe(&value);
    assert_eq!(
        text,
        r#"{"html":"\u003c/script\u003e\u003c!-- \u0026 \u2028\u2029"}"#
    );
    assert!(!text.contains('<') && !text.contains('>') && !text.contains('&'));
    assert_eq!(parse(&text).unwrap(), value);
}

#[test]
fn json_pointer() {
    let value = parse(r#"{"a/b": {"m~n": [10, 20]}, "": 1, "list": [{"t": "x"}]}"#).unwrap();
    assert_eq!(value.pointer(""), Some(&value));
    assert_eq!(value.pointer("/a~1b/m~0n/1"), Some(&Value::from(20)));
    assert_eq!(value.pointer("/"), Some(&Value::from(1)));
    assert_eq!(
        value.pointer("/list/0/t").and_then(Value::as_str),
        Some("x")
    );
    assert_eq!(value.pointer("/list/01"), None);
    assert_eq!(value.pointer("/list/-"), None);
    assert_eq!(value.pointer("/list/5"), None);
    assert_eq!(value.pointer("list"), None);
    assert_eq!(value.at(0), None);
}

#[test]
fn error_positions() {
    let error = parse("{\n  \"a\": tru\n}").unwrap_err();
    assert_eq!(error.kind(), &ErrorKind::UnexpectedCharacter('\n'));
    assert_eq!((error.line(), error.column()), (2, 11));
    assert!(error.to_string().starts_with("[Lyxvo.ai] JSON: "));
    let error = parse("[1, 2").unwrap_err();
    assert_eq!(error.kind(), &ErrorKind::UnexpectedEnd);
    let error = parse("\"é\u{1}\"").unwrap_err();
    assert_eq!(error.kind(), &ErrorKind::ControlCharacter);
    assert_eq!(error.column(), 3);
    assert_eq!(
        parse("1 x").unwrap_err().kind(),
        &ErrorKind::TrailingCharacters
    );
    assert_eq!(
        parse("\"\\ud800\"").unwrap_err().kind(),
        &ErrorKind::LoneSurrogate
    );
    assert_eq!(parse("01").unwrap_err().kind(), &ErrorKind::InvalidNumber);
}

#[test]
fn depth_limit() {
    let deep = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
    assert!(parse(&deep(DEFAULT_MAX_DEPTH)).is_ok());
    assert_eq!(
        parse(&deep(DEFAULT_MAX_DEPTH + 1)).unwrap_err().kind(),
        &ErrorKind::TooDeep
    );
    assert_eq!(
        parse(&deep(1_000_000)).unwrap_err().kind(),
        &ErrorKind::TooDeep
    );
    let objects = format!("{}1{}", "{\"a\":".repeat(200), "}".repeat(200));
    assert_eq!(parse(&objects).unwrap_err().kind(), &ErrorKind::TooDeep);
    assert!(Parser::new().max_depth(300).parse(&objects).is_ok());
}

#[test]
fn map_operations() {
    let mut map: Map = [("a", 1), ("b", 2)].into_iter().collect();
    assert_eq!(map.insert("a", 9), Some(Value::from(1)));
    assert_eq!(map.remove("a"), Some(Value::from(9)));
    assert!(!map.contains_key("a"));
    assert_eq!(map.len(), 1);
    *map.get_mut("b").unwrap() = Value::from("x");
    assert_eq!(Value::from(map).to_string(), r#"{"b":"x"}"#);
    let array: Value = (1..=3).collect();
    assert_eq!(array.to_string(), "[1,2,3]");
    assert_eq!(Value::from(None::<i32>), Value::Null);
}

#[test]
fn conversions() {
    assert_eq!(decode::<Vec<u8>>("[1, 2, 255]").unwrap(), [1, 2, 255]);
    assert!(decode::<Vec<u8>>("[256]").is_err());
    assert!(decode::<u32>("-1").is_err());
    assert!(decode::<i64>("1.5").is_err());
    assert_eq!(decode::<Option<String>>("null").unwrap(), None);
    assert_eq!(decode::<f64>("3").unwrap(), 3.0);
    let tree: BTreeMap<String, bool> = decode(r#"{"b": true, "a": false}"#).unwrap();
    assert_eq!(encode(&tree), r#"{"a":false,"b":true}"#);
    assert_eq!(encode(&vec![Some(1), None]), "[1,null]");
    assert_eq!(encode("x"), r#""x""#);
    let object = parse(r#"{"name": "Lyxvo.ai", "n": null}"#).unwrap();
    let map = object.as_object().unwrap();
    assert_eq!(map.require::<String>("name").unwrap(), "Lyxvo.ai");
    assert_eq!(map.optional::<String>("n").unwrap(), None);
    assert_eq!(map.optional::<String>("none").unwrap(), None);
    let missing = map.require::<String>("other").unwrap_err();
    assert_eq!(missing.kind(), &ErrorKind::MissingField("other".into()));
    assert_eq!(
        missing.to_string(),
        "[Lyxvo.ai] JSON: missing field \"other\""
    );
    assert_eq!(object.decode::<Map>().unwrap().len(), 2);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_value(rng: &mut Rng, depth: usize) -> Value {
    let kind = if depth > 4 {
        rng.below(5)
    } else {
        rng.below(7)
    };
    match kind {
        0 => Value::Null,
        1 => Value::Bool(rng.below(2) == 0),
        2 => match rng.below(3) {
            0 => Value::from(rng.next() as i64),
            1 => Value::from(rng.next()),
            _ => Value::from(f64::from_bits(rng.next())),
        },
        3 | 4 => {
            let len = rng.below(12);
            (0..len)
                .map(|_| match rng.below(4) {
                    0 => char::from_u32(rng.below(0x80) as u32).unwrap(),
                    1 => char::from_u32(rng.below(0x11_0000) as u32).unwrap_or('\u{fffd}'),
                    2 => ['"', '\\', '<', '\u{2028}'][rng.below(4) as usize],
                    _ => 'a',
                })
                .collect::<String>()
                .into()
        }
        5 => (0..rng.below(5))
            .map(|_| random_value(rng, depth + 1))
            .collect(),
        _ => Value::Object(
            (0..rng.below(5))
                .map(|i| {
                    (
                        format!("k{i}{}", rng.below(3)),
                        random_value(rng, depth + 1),
                    )
                })
                .collect(),
        ),
    }
}

#[test]
fn random_round_trips() {
    let mut rng = Rng(0x4c79_7876_6f2e_6169);
    for _ in 0..3000 {
        let value = random_value(&mut rng, 0);
        for text in [
            to_string(&value),
            to_string_pretty(&value),
            to_string_script_safe(&value),
        ] {
            assert_eq!(parse(&text).unwrap(), value, "round trip of {text}");
        }
    }
}

#[test]
fn never_panics_on_mutated_input() {
    let mut rng = Rng(7);
    let seed = r#"{"a":[1,-2.5e3,"x\u00e9\n",true,null,{"b":{}}],"c":"\ud83d\ude80"}"#;
    for _ in 0..20_000 {
        let mut bytes = seed.as_bytes().to_vec();
        for _ in 0..=rng.below(4) {
            let index = rng.below(bytes.len() as u64) as usize;
            match rng.below(3) {
                0 => bytes[index] = b"{}[],:\"\\0123456789eE.-+tfnul ux"[rng.below(31) as usize],
                1 => {
                    bytes.remove(index);
                }
                _ => bytes.insert(index, b"[{\"\\"[rng.below(4) as usize]),
            }
            if bytes.is_empty() {
                break;
            }
        }
        if let Ok(text) = std::str::from_utf8(&bytes) {
            if let Ok(value) = parse(text) {
                assert_eq!(parse(&value.to_string()).unwrap(), value);
            }
        }
    }
}
