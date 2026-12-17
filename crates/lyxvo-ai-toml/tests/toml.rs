// Lyxvo.ai: Rust fullstack framework
// Copyright (c) 2026 PT LYXVO DIGITAL TEKNOLOGI
// https://lyxvo.ai
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Tests for Lyxvo.ai toml, many taken from examples in the TOML 1.0 specification.

#![allow(clippy::approx_constant)]

use lyxvo_ai_toml::*;

fn get<'a>(table: &'a Table, path: &str) -> &'a Value {
    table
        .get_path(path)
        .unwrap_or_else(|| panic!("missing {path}"))
}

#[test]
fn full_example() {
    let doc = parse(
        r#"
# This is a TOML document

title = "TOML Example"

[owner]
name = "Tom Preston-Werner"
dob = 1979-05-27T07:32:00-08:00

[database]
enabled = true
ports = [ 8000, 8001, 8002 ]
data = [ ["delta", "phi"], [3.14] ]
temp_targets = { cpu = 79.5, case = 72.0 }

[servers]

[servers.alpha]
ip = "10.0.0.1"
role = "frontend"

[servers.beta]
ip = "10.0.0.2"
role = "backend"
"#,
    )
    .unwrap();
    assert_eq!(get(&doc, "title").as_str(), Some("TOML Example"));
    let dob = get(&doc, "owner.dob").as_datetime().unwrap();
    assert_eq!(dob.kind(), DatetimeKind::OffsetDateTime);
    assert_eq!(dob.date(), Some((1979, 5, 27)));
    assert_eq!(dob.time(), Some((7, 32, 0)));
    assert_eq!(get(&doc, "database.enabled").as_bool(), Some(true));
    assert_eq!(get(&doc, "database.ports.2").as_integer(), Some(8002));
    assert_eq!(get(&doc, "database.data.1.0").as_float(), Some(3.14));
    assert_eq!(
        get(&doc, "database.temp_targets.case").as_float(),
        Some(72.0)
    );
    assert_eq!(get(&doc, "servers.beta.role").as_str(), Some("backend"));
    assert_eq!(
        doc.keys().collect::<Vec<_>>(),
        ["title", "owner", "database", "servers"]
    );
}

#[test]
fn keys() {
    let doc = parse(
        r#"
bare_key = 1
bare-key = 2
1234 = 3
"127.0.0.1" = 4
"ʎǝʞ" = 5
'quoted "value"' = 6
"" = 7
physical.color = "orange"
site."google.com" = true
fruit . flavor = "banana"
3.14159 = "pi"
"#,
    )
    .unwrap();
    assert_eq!(doc.get("1234").and_then(Value::as_integer), Some(3));
    assert_eq!(doc.get("127.0.0.1").and_then(Value::as_integer), Some(4));
    assert_eq!(doc.get("ʎǝʞ").and_then(Value::as_integer), Some(5));
    assert_eq!(
        doc.get("quoted \"value\"").and_then(Value::as_integer),
        Some(6)
    );
    assert_eq!(doc.get("").and_then(Value::as_integer), Some(7));
    assert_eq!(get(&doc, "physical.color").as_str(), Some("orange"));
    let site = get(&doc, "site").as_table().unwrap();
    assert_eq!(site.get("google.com").and_then(Value::as_bool), Some(true));
    assert_eq!(get(&doc, "fruit.flavor").as_str(), Some("banana"));
    assert_eq!(get(&doc, "3.14159").as_str(), Some("pi"));
}

#[test]
fn strings() {
    let doc = parse(
        "basic = \"I'm a string. \\\"You can quote me\\\". Name\\tJos\\u00E9\\nLocation\\tSF.\"\n\
         emoji = \"\\U0001F680\"\n\
         ml = \"\"\"\nRoses are red\nViolets are blue\"\"\"\n\
         trimmed = \"\"\"\\\n       The quick brown \\\n\n\n       fox jumps over \\\n         the lazy dog.\\\n       \"\"\"\n\
         quotes = \"\"\"Here are two quotation marks: \"\". Simple enough.\"\"\"\n\
         five = \"\"\"Here are fifteen quotation marks: \\\"\"\"\\\"\"\"\\\"\"\"\\\"\"\"\\\"\"\".\"\"\"\n\
         edge = \"\"\"\"This,\" she said, \"is just a pointless statement.\"\"\"\"\n\
         winpath = 'C:\\Users\\nodejs\\templates'\n\
         regex = '<\\i\\c*\\s*>'\n\
         lines = '''\nThe first newline is\ntrimmed in raw strings.\n'''\n\
         lit_quotes = ''''That,' she said, 'is still pointless.''''\n",
    )
    .unwrap();
    assert_eq!(
        get(&doc, "basic").as_str(),
        Some("I'm a string. \"You can quote me\". Name\tJosé\nLocation\tSF.")
    );
    assert_eq!(get(&doc, "emoji").as_str(), Some("🚀"));
    assert_eq!(
        get(&doc, "ml").as_str(),
        Some("Roses are red\nViolets are blue")
    );
    assert_eq!(
        get(&doc, "trimmed").as_str(),
        Some("The quick brown fox jumps over the lazy dog.")
    );
    assert_eq!(
        get(&doc, "quotes").as_str(),
        Some("Here are two quotation marks: \"\". Simple enough.")
    );
    assert_eq!(
        get(&doc, "five").as_str(),
        Some("Here are fifteen quotation marks: \"\"\"\"\"\"\"\"\"\"\"\"\"\"\".")
    );
    assert_eq!(
        get(&doc, "edge").as_str(),
        Some("\"This,\" she said, \"is just a pointless statement.\"")
    );
    assert_eq!(
        get(&doc, "winpath").as_str(),
        Some("C:\\Users\\nodejs\\templates")
    );
    assert_eq!(get(&doc, "regex").as_str(), Some("<\\i\\c*\\s*>"));
    assert_eq!(
        get(&doc, "lines").as_str(),
        Some("The first newline is\ntrimmed in raw strings.\n")
    );
    assert_eq!(
        get(&doc, "lit_quotes").as_str(),
        Some("'That,' she said, 'is still pointless.'")
    );
}

#[test]
fn numbers() {
    let doc = parse(
        "a = +99\nb = 42\nc = 0\nd = -17\ne = 1_000\nf = 5_349_221\ng = 0xDEADBEEF\nh = 0xdead_beef\n\
         i = 0o755\nj = 0b11010110\nk = +1.0\nl = 3.1415\nm = -0.01\nn = 5e+22\no = 1e06\np = -2E-2\n\
         q = 6.626e-34\nr = 224_617.445_991_228\ns = inf\nt = -inf\nu = nan\nv = 9223372036854775807\n\
         w = -9223372036854775808\nx = -0.0\n",
    )
    .unwrap();
    let ints = [
        ("a", 99),
        ("b", 42),
        ("c", 0),
        ("d", -17),
        ("e", 1000),
        ("f", 5_349_221),
        ("g", 0xdead_beef),
        ("h", 0xdead_beef),
        ("i", 0o755),
        ("j", 0b1101_0110),
        ("v", i64::MAX),
        ("w", i64::MIN),
    ];
    for (key, expected) in ints {
        assert_eq!(get(&doc, key).as_integer(), Some(expected), "{key}");
    }
    let floats = [
        ("k", 1.0),
        ("l", 3.1415),
        ("m", -0.01),
        ("n", 5e22),
        ("o", 1e6),
        ("p", -0.02),
        ("q", 6.626e-34),
        ("r", 224_617.445_991_228),
        ("s", f64::INFINITY),
        ("t", f64::NEG_INFINITY),
    ];
    for (key, expected) in floats {
        assert_eq!(get(&doc, key), &Value::Float(expected), "{key}");
    }
    assert!(get(&doc, "u").as_float().unwrap().is_nan());
    assert!(get(&doc, "x").as_float().unwrap().is_sign_negative());
}

#[test]
fn datetimes() {
    let doc = parse(
        "odt1 = 1979-05-27T07:32:00Z\nodt2 = 1979-05-27T00:32:00-07:00\nodt3 = 1979-05-27T00:32:00.999999-07:00\n\
         odt4 = 1979-05-27 07:32:00Z\nldt1 = 1979-05-27T07:32:00\nldt2 = 1979-05-27T00:32:00.999999\n\
         ld1 = 1979-05-27\nlt1 = 07:32:00\nlt2 = 00:32:00.999999\nleap = 2024-02-29\n",
    )
    .unwrap();
    let kind = |k: &str| get(&doc, k).as_datetime().unwrap().kind();
    assert_eq!(kind("odt1"), DatetimeKind::OffsetDateTime);
    assert_eq!(kind("odt3"), DatetimeKind::OffsetDateTime);
    assert_eq!(
        get(&doc, "odt4").as_datetime().unwrap().as_str(),
        "1979-05-27T07:32:00Z"
    );
    assert_eq!(kind("ldt2"), DatetimeKind::LocalDateTime);
    assert_eq!(kind("ld1"), DatetimeKind::LocalDate);
    assert_eq!(kind("lt2"), DatetimeKind::LocalTime);
    assert_eq!(
        get(&doc, "lt1").as_datetime().unwrap().time(),
        Some((7, 32, 0))
    );
    assert_eq!(get(&doc, "lt1").as_datetime().unwrap().date(), None);
    assert_eq!(
        get(&doc, "ld1")
            .to_owned()
            .as_datetime()
            .unwrap()
            .to_string(),
        "1979-05-27"
    );
}

#[test]
fn tables_and_arrays_of_tables() {
    let doc = parse(
        r#"
[x.y.z.w]
[x]

[fruit]
apple.color = "red"
apple.taste.sweet = true

[fruit.apple.texture]
smooth = true

[[products]]
name = "Hammer"
sku = 738594937

[[products]]

[[products]]
name = "Nail"
color = "gray"

[[fruits]]
name = "apple"

[fruits.physical]
color = "red"

[[fruits.varieties]]
name = "red delicious"

[[fruits.varieties]]
name = "granny smith"

[[fruits]]
name = "banana"

[[fruits.varieties]]
name = "plantain"
"#,
    )
    .unwrap();
    assert!(get(&doc, "x.y.z.w").as_table().unwrap().is_empty());
    assert_eq!(get(&doc, "fruit.apple.taste.sweet").as_bool(), Some(true));
    assert_eq!(
        get(&doc, "fruit.apple.texture.smooth").as_bool(),
        Some(true)
    );
    assert_eq!(get(&doc, "products").as_array().unwrap().len(), 3);
    assert!(get(&doc, "products.1").as_table().unwrap().is_empty());
    assert_eq!(get(&doc, "products.2.color").as_str(), Some("gray"));
    assert_eq!(get(&doc, "fruits.0.physical.color").as_str(), Some("red"));
    assert_eq!(
        get(&doc, "fruits.0.varieties.1.name").as_str(),
        Some("granny smith")
    );
    assert_eq!(
        get(&doc, "fruits.1.varieties.0.name").as_str(),
        Some("plantain")
    );
}

#[test]
fn arrays_and_inline_tables() {
    let doc = parse(
        "integers = [ 1, 2, 3 ]\nnested_mixed = [ [ 1, 2 ], [\"a\", \"b\", \"c\"] ]\n\
         multi = [\n  1, # one\n  2,\n]\nempty = [ ]\n\
         point = { x = 1, y = 2 }\nanimal = { type.name = \"pug\" }\n\
         contributors = [ \"Foo Bar <foo@example.com>\", { name = \"Baz Qux\", email = \"bazqux@example.com\" } ]\n",
    )
    .unwrap();
    assert_eq!(get(&doc, "multi").as_array().unwrap().len(), 2);
    assert!(get(&doc, "empty").as_array().unwrap().is_empty());
    assert_eq!(get(&doc, "nested_mixed.1.2").as_str(), Some("c"));
    assert_eq!(get(&doc, "point.y").as_integer(), Some(2));
    assert_eq!(get(&doc, "animal.type.name").as_str(), Some("pug"));
    assert_eq!(get(&doc, "contributors.1.name").as_str(), Some("Baz Qux"));
}

#[test]
fn rejects_invalid_documents() {
    let invalid = [
        "key = # missing value",
        "first = \"Tom\" last = \"Preston-Werner\"",
        "= \"no key name\"",
        "name = \"Tom\"\nname = \"Pradyun\"",
        "spelling = \"favorite\"\n\"spelling\" = \"favourite\"",
        "fruit.apple = 1\nfruit.apple.smooth = true",
        "[fruit]\napple = \"red\"\n[fruit]\norange = \"orange\"",
        "[fruit]\napple = \"red\"\n[fruit.apple]\ntexture = \"smooth\"",
        "[fruit]\napple.color = \"red\"\n[fruit.apple]",
        "[product]\ntype = { name = \"Nail\" }\ntype.edible = false",
        "[product]\ntype.name = \"Nail\"\ntype = { edible = false }",
        "fruits = []\n[[fruits]]",
        "[[fruits]]\nname = \"apple\"\n[fruit.x]\n[fruits]",
        "[a.b.c]\n[a]\nb.d = 1",
        "leading = 012",
        "under = 1__000",
        "trail = 1_",
        "lead = _1",
        "hexsign = +0xFF",
        "dot = .7",
        "dot2 = 7.",
        "exp = 3.e+20",
        "big = 9223372036854775808",
        "bad_escape = \"\\x41\"",
        "surrogate = \"\\uD800\"",
        "nl = \"a\nb\"",
        "ml_key = 1\n\"\"\"k\"\"\" = 2",
        "inline = { a = 1, }",
        "inline = { a = 1\n, b = 2 }",
        "arr = [1 2]",
        "date = 1979-02-30",
        "time = 25:00:00",
        "odt = 1979-05-27T07:32:00+25:00",
        "bool = True",
        "bool = truely",
        "cr = 1\r",
        "[table",
        "[]",
        "[a]]",
        "ctrl = \"\u{1}\"",
        "# comment with \u{7f}",
        "x = \"\"\"a\"\"\"\"\"\"",
        "unterminated = 'abc",
    ];
    for input in invalid {
        assert!(parse(input).is_err(), "should reject {input:?}");
    }
}

#[test]
fn error_positions() {
    let error = parse("a = 1\nb = \"x\nc = 3").unwrap_err();
    assert_eq!((error.line(), error.column()), (2, 7));
    assert_eq!(error.message(), "newline in single-line string");
    let error = parse("a = 1\n\n  a = 2").unwrap_err();
    assert_eq!((error.line(), error.column()), (3, 3));
    assert!(
        error
            .to_string()
            .starts_with("[Lyxvo.ai] TOML: duplicate key `a` at line 3")
    );
}

#[test]
fn crlf_and_empty() {
    assert!(parse("").unwrap().is_empty());
    assert!(parse("# only a comment").unwrap().is_empty());
    let doc = parse("a = 1\r\n[t]\r\nb = \"\"\"\r\nx\r\ny\"\"\"\r\n").unwrap();
    assert_eq!(get(&doc, "t.b").as_str(), Some("x\ny"));
}
