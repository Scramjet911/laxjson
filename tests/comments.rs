use laxjson::{from_reader, from_slice, from_str, json, Deserializer, Value};

#[test]
fn line_comments() {
    let s = r#"
    {
        // Here is a comment.
        "key": "value"
    }// Another one at the end."#;
    assert_eq!(from_str::<Value>(s).unwrap(), json!({"key": "value"}));
}

#[test]
fn line_comment_ends_at_cr() {
    assert_eq!(from_str::<Value>("// c\r1").unwrap(), json!(1));
    assert_eq!(from_str::<Value>("// c\r\n1").unwrap(), json!(1));
}

#[test]
fn line_comment_at_eof() {
    assert_eq!(from_str::<Value>("1 //").unwrap(), json!(1));
    assert_eq!(from_str::<Value>("1 // c").unwrap(), json!(1));
}

#[test]
fn block_comments() {
    let s = r#"
    /*
     Comment up here.
     */
    {
        /* And one in here. */
        "key": "value"
    }/* end *//* ...back to *** back! */ /* Two trailing asterisks **/"#;
    assert_eq!(from_str::<Value>(s).unwrap(), json!({"key": "value"}));
}

#[test]
fn block_comment_asterisk_edges() {
    for s in ["/**/1", "/***/1", "/* a **/1", "/* a ***/1", "/* * / */1"] {
        assert_eq!(from_str::<Value>(s).unwrap(), json!(1), "{s}");
    }
}

#[test]
fn comments_between_tokens() {
    let s = r#"{ /*a*/ "k" /*b*/ : /*c*/ [ /*d*/ 1 /*e*/ , // f
        2 /*g*/ ] /*h*/ , "z" : { // i
        } }"#;
    assert_eq!(from_str::<Value>(s).unwrap(), json!({"k": [1, 2], "z": {}}));
}

#[test]
fn comments_in_empty_containers() {
    assert_eq!(from_str::<Value>("[ /* x */ ]").unwrap(), json!([]));
    assert_eq!(from_str::<Value>("{ // x\n }").unwrap(), json!({}));
}

#[test]
fn comment_markers_in_strings_untouched() {
    let v: Value = from_str(r#"["// no", "/* no */", "a/b"]"#).unwrap();
    assert_eq!(v, json!(["// no", "/* no */", "a/b"]));
}

#[test]
fn comments_with_utf8() {
    assert_eq!(from_str::<Value>("// héllo ✓\n1").unwrap(), json!(1));
    assert_eq!(from_str::<Value>("/* héllo ✓ */1").unwrap(), json!(1));
}

#[test]
fn comments_in_other_readers() {
    let s = "/* a */ [1, // b\n 2]";
    assert_eq!(from_slice::<Value>(s.as_bytes()).unwrap(), json!([1, 2]));
    assert_eq!(
        from_reader::<_, Value>(s.as_bytes()).unwrap(),
        json!([1, 2])
    );
}

#[test]
fn comments_in_stream() {
    let s = "1/*a*/2 //b\n3";
    let got: Vec<Value> = Deserializer::from_str(s)
        .into_iter::<Value>()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(got, [json!(1), json!(2), json!(3)]);
}

#[test]
fn comment_in_skipped_value() {
    #[derive(serde::Deserialize, Debug, PartialEq)]
    struct S {
        a: u8,
    }
    let s: S = from_str(
        r#"{"skip": [1, /* x */ {"y": 2}], "a": 1 // z
    }"#,
    )
    .unwrap();
    assert_eq!(s, S { a: 1 });
}

#[test]
fn unterminated_block_comment() {
    let err = from_str::<Value>("1 /* abc").unwrap_err();
    assert_eq!(
        err.to_string(),
        "EOF while parsing a block comment at line 1 column 8"
    );
    assert!(err.is_eof());
    assert!(from_str::<Value>("/*").unwrap_err().is_eof());
    assert!(from_str::<Value>("/* *").unwrap_err().is_eof());
}

#[test]
fn lone_slash() {
    let err = from_str::<Value>("1 /").unwrap_err();
    assert_eq!(
        err.to_string(),
        "expected `/` or `*` after `/` at line 1 column 3"
    );
    assert!(err.is_syntax());
    let err = from_str::<Value>("[1, /x]").unwrap_err();
    assert_eq!(
        err.to_string(),
        "expected `/` or `*` after `/` at line 1 column 6"
    );
}

#[test]
fn block_comments_do_not_nest() {
    let err = from_str::<Value>("/* /* */ */ 1").unwrap_err();
    assert!(err.is_syntax());
}

#[test]
fn comment_only_input() {
    let err = from_str::<Value>("// nothing").unwrap_err();
    assert!(err.is_eof());
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_keeps_comments() {
    use laxjson::value::RawValue;
    let text = "[1, // line\n 2, /* block */ 3]";
    let raw: Box<RawValue> = from_str(text).unwrap();
    assert_eq!(raw.get(), text);
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_validation_accepts_inner_comments() {
    let mut map = laxjson::Map::new();
    let text = "[1, // line\n 2, /* block */ \"http://x//y\"]";
    map.insert(
        "$serde_json::private::RawValue".to_owned(),
        Value::String(text.to_owned()),
    );
    let raw = <Box<laxjson::value::RawValue> as serde::Deserialize>::deserialize(&map).unwrap();
    assert_eq!(raw.get(), text);
}

#[cfg(feature = "raw_value")]
fn forged(text: &str) -> Result<Box<laxjson::value::RawValue>, laxjson::Error> {
    let mut map = laxjson::Map::new();
    map.insert(
        "$serde_json::private::RawValue".to_owned(),
        Value::String(text.to_owned()),
    );
    <Box<laxjson::value::RawValue> as serde::Deserialize>::deserialize(&map)
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_validation_rejects_edge_comments() {
    for text in [
        "1 //",
        "1 // c",
        "1 /* c */",
        "[1] // c",
        "/* c */ 1",
        "// c\n1",
        "/**/[1]",
        r#""a" /* c */"#,
    ] {
        let err = forged(text).unwrap_err();
        assert_eq!(
            err.to_string(),
            "RawValue has leading or trailing comment",
            "{text}"
        );
        assert!(err.is_data(), "{text}");
    }
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_validation_edge_errors_unchanged() {
    // Garbage after the value is still a trailing characters error.
    assert_eq!(
        forged("1 x").unwrap_err().to_string(),
        "trailing characters at line 1 column 3"
    );
    assert!(forged("1 //x\ny").is_err());
    // Whitespace at the edges keeps its own error.
    assert_eq!(
        forged("1 ").unwrap_err().to_string(),
        "RawValue has leading or trailing whitespace"
    );
    // Malformed comments are syntax errors, not silently accepted.
    assert!(forged("1 /").is_err());
    assert!(forged("1 /* c").is_err());
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_validation_comment_markers_in_strings() {
    for text in [
        r#""http://x//y""#,
        r#""/* c */""#,
        r#"["//", "/*"]"#,
        r#"{"//":"/**/"}"#,
    ] {
        assert_eq!(forged(text).unwrap().get(), text);
    }
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_from_str_drops_edge_comments() {
    use laxjson::value::RawValue;
    // Parsing copies only the value, so edge comments never reach the RawValue.
    let raw: Box<RawValue> = from_str("1 //").unwrap();
    assert_eq!(raw.get(), "1");
    let raw: Box<RawValue> = from_str("/* c */ [1] // c").unwrap();
    assert_eq!(raw.get(), "[1]");
}

#[cfg(feature = "raw_value")]
#[test]
fn raw_value_roundtrips_after_validation() {
    // The output of a validated RawValue parses back to the same value.
    let raw = forged("[1, /* c */ 2]").unwrap();
    let out = laxjson::to_string(&json!({ "data": raw, "role": "user" })).unwrap();
    let back: Value = from_str(&out).unwrap();
    assert_eq!(back["role"], "user");
    assert_eq!(back["data"], json!([1, 2]));
}
