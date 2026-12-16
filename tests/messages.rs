//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! octet into it.

use ltr8_http::{MediaType, MediaTypeParser, MediaTypeParserError};

/// Each refusal of the syntax, by the text refused: its message, and its `Debug`. The text starts
/// with a character beyond ASCII where the grammar admits one before it, so that no index is 0 by
/// chance and each counts bytes.
#[test]
fn a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text() {
    let read = |text: &[u8]| MediaType::parse(text).unwrap_err();
    let cases: [(_, &str, &str); 14] = [
        (
            read(b"text"),
            "no slash between the type and the subtype",
            "Syntax { reason: NoSlash, index: None }",
        ),
        (
            read(b"a/*"),
            "a media range, a type or a subtype that is *, at byte 2",
            "Syntax { reason: MediaRange, index: Some(2) }",
        ),
        (
            read(b"/b"),
            "the type is empty or longer than 127 characters, at byte 0",
            "Syntax { reason: TypeLength, index: Some(0) }",
        ),
        (
            read("a\u{e9}/b".as_bytes()),
            "a character that a type does not hold here, at byte 1",
            "Syntax { reason: TypeCharacter, index: Some(1) }",
        ),
        (
            read(b"text/;a=b"),
            "the subtype is empty or longer than 127 characters, at byte 5",
            "Syntax { reason: SubtypeLength, index: Some(5) }",
        ),
        (
            read("a/b\u{e9}".as_bytes()),
            "a character that a subtype does not hold here, at byte 3",
            "Syntax { reason: SubtypeCharacter, index: Some(3) }",
        ),
        (
            read(b"a/b;c=d \t"),
            "whitespace that ends the text after no semicolon, at byte 7",
            "Syntax { reason: TrailingWhitespace, index: Some(7) }",
        ),
        (
            read(b"a/b;c=d/"),
            "a character where a semicolon or the end belongs, at byte 7",
            "Syntax { reason: Separator, index: Some(7) }",
        ),
        (
            read(b"a/b;c"),
            "a parameter that is not a name and an equals sign, at byte 5",
            "Syntax { reason: ParameterName, index: Some(5) }",
        ),
        (
            read(b"a/b;c=\"d"),
            "a quoted value that is not closed, at byte 6",
            "Syntax { reason: UnclosedQuote, index: Some(6) }",
        ),
        (
            read(b"a/b;c=\"\\\x01\""),
            "a backslash that no tab, space or visible character follows, at byte 7",
            "Syntax { reason: QuotedPair, index: Some(7) }",
        ),
        (
            read(b"a/b;c=\"d\xC3\xA9\""),
            "a character that a quoted value does not hold, at byte 8",
            "Syntax { reason: QuotedCharacter, index: Some(8) }",
        ),
        (
            read(b"a/b;c="),
            "an equals sign that no value follows, at byte 6",
            "Syntax { reason: NoValue, index: Some(6) }",
        ),
        (
            read(b"a/b;c=d;C=e"),
            "a parameter named as an earlier one is, at byte 8",
            "Syntax { reason: DuplicateParameter, index: Some(8) }",
        ),
    ];
    for (refusal, message, debug) in cases {
        assert_eq!(refusal.to_string(), message);
        assert_eq!(format!("{refusal:?}"), debug);
    }
}

/// The text refused never reaches a message or a `Debug`.
#[test]
fn a_refusal_holds_nothing_of_the_text() {
    let texts = [
        "SECRET",
        "SECRET/",
        "a/SECRET\u{1}",
        "a/b;SECRET",
        "a/b;SECRET=\"x",
        "a/b;a=\"SECRET\\\u{1}\"",
        "a/b;a=SECRET;A=SECRET",
        "a/b;a=\"SECRET\u{e9}\"",
        "\u{e9}SECRET/b",
        "a/b;a=SECRET ;\u{1}",
        "*/SECRET",
        "a/b;a=SECRET/",
    ];
    for text in texts {
        let refusal = MediaType::parse(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"), "{text}");
        assert!(!format!("{refusal:?}").contains("SECRET"), "{text}");
    }
    let parser = MediaTypeParser::builder()
        .max_length(8)
        .types(&["image"])
        .build()
        .unwrap();
    for text in ["SECRET/SECRET", "SECRET/a", "a/SECRET"] {
        let refusal = parser.parse(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"), "{text}");
        assert!(!format!("{refusal:?}").contains("SECRET"), "{text}");
    }
}

/// A refusal of an option says which, and holds no text, no media type and no number.
#[test]
fn a_refusal_of_an_option_names_the_option() {
    let longer = MediaTypeParser::builder().max_length(3).build().unwrap();
    let shorter = MediaTypeParser::builder().min_length(50).build().unwrap();
    let refusal = longer.parse("\u{e9}\u{e9}\u{e9}\u{e9}").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is longer than max_length code points"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: MaxLength, bound: Some(3) }"
    );
    let refusal = shorter.parse("a/b").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is shorter than min_length code points"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: MinLength, bound: Some(50) }"
    );
    let value = |build: ltr8_http::MediaTypeParserBuilder<'_>, text: &str| {
        build.build().unwrap().parse(text).unwrap_err()
    };
    let b = MediaTypeParser::builder;
    let refusal = value(b().allow_parameters(false), "a/b;SECRET=c");
    assert_eq!(
        refusal.to_string(),
        "the media type has a parameter, which allow_parameters refuses"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: AllowParameters, bound: None }"
    );
    let refusal = value(b().types(&["image"]), "SECRET/b");
    assert_eq!(refusal.to_string(), "the type is none of the types");
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: Types, bound: None }"
    );
    let refusal = value(b().suffixes(&["json"]), "a/SECRET");
    assert_eq!(
        refusal.to_string(),
        "the subtype has no suffix that is one of the suffixes"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: Suffixes, bound: None }"
    );
}

/// A refusal of a length carries the figure the length was held to, the default of `max_length`
/// where it is not set, and every other refusal of an option carries none.
#[test]
fn a_refusal_of_a_length_carries_its_bound() {
    let figure = |error: MediaTypeParserError| match error {
        MediaTypeParserError::Constraint { bound, .. } => bound,
        other => panic!("{other:?} is no constraint"),
    };
    let default = MediaTypeParser::builder().build().unwrap();
    assert_eq!(
        figure(default.parse(&"a/".repeat(600)).unwrap_err()),
        Some(1024)
    );
    let raised = MediaTypeParser::builder().max_length(8192).build().unwrap();
    assert_eq!(
        figure(raised.parse(&"a/".repeat(5000)).unwrap_err()),
        Some(8192)
    );
    let types = MediaTypeParser::builder()
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(figure(types.parse("a/b").unwrap_err()), None);
}

/// The message of options that make no parser, and `Debug` of a parser, which shows its options.
#[test]
fn a_build_refusal_says_why_and_a_parser_shows_its_options() {
    let refusal = MediaTypeParser::builder()
        .max_length(0)
        .build()
        .unwrap_err();
    assert_eq!(refusal.to_string(), "max_length is 0, which admits no text");
    assert_eq!(
        format!("{refusal:?}"),
        "BuildError(\"max_length is 0, which admits no text\")"
    );
    let parser = MediaTypeParser::builder()
        .min_length(2)
        .max_length(9)
        .allow_parameters(false)
        .types(&["text"])
        .suffixes(&["json"])
        .build()
        .unwrap();
    assert_eq!(
        format!("{parser:?}"),
        "MediaTypeParser { min_length: Some(2), max_length: Some(9), allow_parameters: \
         Some(false), types: Some([\"text\"]), suffixes: Some([\"json\"]) }"
    );
    assert_eq!(
        format!("{:?}", MediaTypeParser::ANY),
        "MediaTypeParser { min_length: None, max_length: None, allow_parameters: None, \
         types: None, suffixes: None }"
    );
}

/// No path of a refusal shows any of the text: not a character, not the name of one by its code
/// point, not an octet written out. Each reason and each constraint is reached through the read of a
/// `str`, of a `String`, of octets, of a range of a larger text and of a parser, over texts that
/// hold a marker and a character beyond ASCII, and what the error shows by each of its formats holds
/// neither, and has no cause.
#[test]
fn no_path_of_a_refusal_shows_the_text() {
    use std::error::Error;

    let texts: [&[u8]; 14] = [
        "SECRETx".as_bytes(),
        "SECRETx/*".as_bytes(),
        "/SECRETx".as_bytes(),
        "SECRETx\u{e9}/b".as_bytes(),
        "SECRETx/".as_bytes(),
        "SECRETx/b\u{e9}".as_bytes(),
        "SECRETx/b \t".as_bytes(),
        "SECRETx/b c".as_bytes(),
        "SECRETx/b;c".as_bytes(),
        "SECRETx/b;c=\"d".as_bytes(),
        b"SECRETx/b;c=\"\\\x01\"",
        "SECRETx/b;c=\"\u{e9}\"".as_bytes(),
        "SECRETx/b;c=;".as_bytes(),
        "SECRETx/b;c=1;C=2".as_bytes(),
    ];
    let long = format!("SECRETx/{}", "\u{e9}".repeat(1100));
    let ill_formed = b"SECRETx/\xE2\x82\xFF;a=\xC3";
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let options = MediaTypeParser::builder()
        .min_length(40)
        .types(&["image"])
        .suffixes(&["json"])
        .allow_parameters(false)
        .build()
        .unwrap();
    let mut refusals = Vec::new();
    for text in texts.iter().copied().chain([long.as_bytes(), ill_formed]) {
        let larger = [b"\xE2\x82".as_slice(), text, b"\xFF"].concat();
        refusals.push(MediaType::parse(text).unwrap_err());
        refusals.push(MediaType::parse(&larger[2..2 + text.len()]).unwrap_err());
        refusals.push(parser.parse(text).unwrap_err());
        refusals.push(options.parse(text).unwrap_err());
        if let Ok(text) = std::str::from_utf8(text) {
            refusals.push(MediaType::parse(text).unwrap_err());
            refusals.push(MediaType::parse(&text.to_owned()).unwrap_err());
            refusals.push(text.parse::<MediaType>().unwrap_err());
        }
    }
    for text in ["SECRETx/b", "image/SECRETx", "image/a+json;SECRETx=\u{e9}"] {
        refusals.push(options.parse(text).unwrap_err());
    }
    let mut constraints = 0;
    for refusal in &refusals {
        for shown in [
            refusal.to_string(),
            format!("{refusal:?}"),
            format!("{refusal:#?}"),
        ] {
            for held in ["SECRET", "\u{e9}", "U+", "\\u{", "\\x", "\u{fffd}"] {
                assert!(!shown.contains(held), "{refusal:?} shows {held:?}: {shown}");
            }
        }
        assert!(refusal.source().is_none(), "{refusal:?} has a cause");
        constraints += usize::from(matches!(refusal, MediaTypeParserError::Constraint { .. }));
    }
    assert_eq!(
        (refusals.len(), constraints),
        (112, 24),
        "refusals and constraints"
    );
}
