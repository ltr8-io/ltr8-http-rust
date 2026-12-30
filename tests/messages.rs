//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! octet into it.

use ltr8_http::{
    Accept, AcceptFormat, FieldSyntaxError, MediaType, MediaTypeFormat, MediaTypeParserError, field,
};

/// Each refusal of the syntax, by the text refused: its message, and its `Debug`. The text starts
/// with a character beyond ASCII where the grammar admits one before it, so that no index is 0 by
/// chance and each counts bytes.
#[test]
fn a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text() {
    let read = |text: &[u8]| MediaTypeFormat::STANDARD.read(text).unwrap_err();
    let refusing = MediaTypeFormat::builder()
        .refuse_parameters(true)
        .build()
        .unwrap();
    let cases: [(_, &str, &str); 15] = [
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
            refusing.read(b"a/b; \t\xC3\xA9=d").unwrap_err(),
            "a parameter, which refuse_parameters refuses, at byte 6",
            "Syntax { reason: Parameter, index: Some(6) }",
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
    // A write of a value is refused at the first parameter of the canonical text it would append.
    let media_type = MediaTypeFormat::STANDARD.read("a/b; SECRET=c").unwrap();
    let refusal = refusing.write(&mut String::new(), &media_type).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "a parameter, which refuse_parameters refuses, at byte 4"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Syntax { reason: Parameter, index: Some(4) }"
    );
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
        let refusal = MediaTypeFormat::STANDARD.read(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"), "{text}");
        assert!(!format!("{refusal:?}").contains("SECRET"), "{text}");
    }
    let format = MediaTypeFormat::builder()
        .max_length(8)
        .types(&["image"])
        .build()
        .unwrap();
    for text in ["SECRET/SECRET", "SECRET/a", "a/SECRET"] {
        let refusal = format.read(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"), "{text}");
        assert!(!format!("{refusal:?}").contains("SECRET"), "{text}");
    }
}

/// A refusal of an option says which, and holds no text and no media type; a refusal of a length
/// gives its count and its bound.
#[test]
fn a_refusal_of_an_option_names_the_option() {
    let longer = MediaTypeFormat::builder().max_length(3).build().unwrap();
    let shorter = MediaTypeFormat::builder().min_length(50).build().unwrap();
    let refusal = longer.read("\u{e9}\u{e9}\u{e9}\u{e9}").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is 4 code points, longer than max_length, 3"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Length { constraint: MaxLength, count: 4, bound: 3 }"
    );
    let refusal = shorter.read("a/b").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is 3 code points, shorter than min_length, 50"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Length { constraint: MinLength, count: 3, bound: 50 }"
    );
    // One is in the singular.
    assert_eq!(
        shorter.read("a").unwrap_err().to_string(),
        "the text is 1 code point, shorter than min_length, 50"
    );
    let value = |build: ltr8_http::MediaTypeFormatBuilder<'_>, text: &str| {
        build.build().unwrap().read(text).unwrap_err()
    };
    let b = MediaTypeFormat::builder;
    let refusal = value(b().types(&["image"]), "SECRET/b");
    assert_eq!(refusal.to_string(), "the type is none of the types");
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: Types, slash: 6, subtype_end: 8 }"
    );
    let refusal = value(b().suffixes(&["json"]), "a/SECRET");
    assert_eq!(
        refusal.to_string(),
        "the subtype has no suffix that is one of the suffixes"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: Suffixes, slash: 1, subtype_end: 8 }"
    );
}

/// A refusal of a length carries the count and the figure the length was held to, the default of
/// `max_length` where it is not set, and a refusal of another option carries where the type and the
/// subtype end.
#[test]
fn a_refusal_of_a_length_carries_its_bound() {
    let figure = |error: MediaTypeParserError| match error {
        MediaTypeParserError::Length { count, bound, .. } => Some((count, bound)),
        MediaTypeParserError::Constraint { .. } => None,
        other => panic!("{other:?} is no constraint"),
    };
    let default = MediaTypeFormat::builder().build().unwrap();
    assert_eq!(
        figure(default.read(&"a/".repeat(600)).unwrap_err()),
        Some((1200, 1024))
    );
    let raised = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    assert_eq!(
        figure(raised.read(&"\u{e9}/".repeat(5000)).unwrap_err()),
        Some((10000, 8192))
    );
    let types = MediaTypeFormat::builder()
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(figure(types.read("a/b").unwrap_err()), None);
}

/// The message of options that make no format, and `Debug` of a format, which shows its options.
#[test]
fn a_build_refusal_says_why_and_a_format_shows_its_options() {
    let refusal = MediaTypeFormat::builder()
        .max_length(0)
        .build()
        .unwrap_err();
    assert_eq!(refusal.to_string(), "max_length is 0, which admits no text");
    assert_eq!(
        format!("{refusal:?}"),
        "BuildError(\"max_length is 0, which admits no text\")"
    );
    let format = MediaTypeFormat::builder()
        .min_length(2)
        .max_length(9)
        .refuse_parameters(true)
        .types(&["text"])
        .suffixes(&["json"])
        .build()
        .unwrap();
    assert_eq!(
        format!("{format:?}"),
        "MediaTypeFormat { min_length: 2, max_length: 9, refuse_parameters: true, \
         types: Some([\"text\"]), suffixes: Some([\"json\"]) }"
    );
    assert_eq!(
        format!("{:?}", MediaTypeFormat::STANDARD),
        "MediaTypeFormat { min_length: 0, max_length: 1024, refuse_parameters: false, \
         types: None, suffixes: None }"
    );
    // The builder shows the options as they were given.
    assert_eq!(
        format!("{:?}", MediaTypeFormat::builder().max_length(9)),
        "MediaTypeFormatBuilder { min_length: None, max_length: Some(9), refuse_parameters: false, \
         types: None, suffixes: None }"
    );
}

/// No path of a refusal shows any of the text: not a character, not the name of one by its code
/// point, not an octet written out. Each reason and each constraint is reached through the read of
/// a `str`, of a `String`, of octets, of a range of a larger text and of a format, over texts that
/// hold a marker and a character beyond ASCII, and what the error shows by each of its formats
/// holds neither, and has no cause.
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
    let format = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let options = MediaTypeFormat::builder()
        .min_length(40)
        .types(&["image"])
        .suffixes(&["json"])
        .refuse_parameters(true)
        .build()
        .unwrap();
    let mut refusals = Vec::new();
    for text in texts.iter().copied().chain([long.as_bytes(), ill_formed]) {
        let larger = [b"\xE2\x82".as_slice(), text, b"\xFF"].concat();
        refusals.push(MediaTypeFormat::STANDARD.read(text).unwrap_err());
        refusals.push(
            MediaTypeFormat::STANDARD
                .read(&larger[2..2 + text.len()])
                .unwrap_err(),
        );
        refusals.push(format.read(text).unwrap_err());
        refusals.push(options.read(text).unwrap_err());
        if let Ok(text) = std::str::from_utf8(text) {
            refusals.push(MediaTypeFormat::STANDARD.read(text).unwrap_err());
            refusals.push(
                MediaTypeFormat::STANDARD
                    .read(&text.to_owned())
                    .unwrap_err(),
            );
            refusals.push(text.parse::<MediaType>().unwrap_err());
        }
    }
    for text in ["SECRETx/b", "image/SECRETx", "image/a+json;SECRETx=\u{e9}"] {
        refusals.push(options.read(text).unwrap_err());
    }
    // A parameter under `refuse_parameters`, read at its first character and written as a value.
    let refusing = MediaTypeFormat::builder()
        .refuse_parameters(true)
        .build()
        .unwrap();
    refusals.push(refusing.read("SECRETx/b; SECRETx=\u{e9}").unwrap_err());
    let media_type = MediaTypeFormat::STANDARD
        .read("SECRETx/b;SECRETx=\"\\\"\"")
        .unwrap();
    refusals.push(refusing.write(&mut String::new(), &media_type).unwrap_err());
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
        constraints += usize::from(matches!(
            refusal,
            MediaTypeParserError::Length { .. } | MediaTypeParserError::Constraint { .. }
        ));
    }
    assert_eq!(
        (refusals.len(), constraints),
        (114, 24),
        "refusals and constraints"
    );
}

/// Each refusal of `Accept` and of a media range, by the text refused: its message, and its
/// `Debug`, whole.
#[test]
fn a_refusal_of_accept_says_what_and_where_and_nothing_of_the_text() {
    let read = |text: &str| AcceptFormat::STANDARD.read(text).unwrap_err();
    let cases: [(_, &str, &str); 17] = [
        (
            read("a/b, c"),
            "a media range with no slash, at byte 5",
            "Syntax { reason: NoSlash, index: 5 }",
        ),
        (
            read("/b"),
            "the type is empty or longer than 127 characters, at byte 0",
            "Syntax { reason: TypeLength, index: 0 }",
        ),
        (
            read("*/b"),
            "a character that a type does not hold here, at byte 0",
            "Syntax { reason: TypeCharacter, index: 0 }",
        ),
        (
            read("a/"),
            "the subtype is empty or longer than 127 characters, at byte 2",
            "Syntax { reason: SubtypeLength, index: 2 }",
        ),
        (
            read("a/b*"),
            "a character that a subtype does not hold here, at byte 3",
            "Syntax { reason: SubtypeCharacter, index: 3 }",
        ),
        (
            read("a/b "),
            "whitespace that ends a media range after no semicolon, at byte 3",
            "Syntax { reason: TrailingWhitespace, index: 3 }",
        ),
        (
            read("a/b c"),
            "a character where a semicolon or the end belongs, at byte 4",
            "Syntax { reason: Separator, index: 4 }",
        ),
        (
            read("a/b;c"),
            "a parameter that is not a name and an equals sign, at byte 5",
            "Syntax { reason: ParameterName, index: 5 }",
        ),
        (
            read("a/b;c=\"d"),
            "a quoted value that is not closed, at byte 6",
            "Syntax { reason: UnclosedQuote, index: 6 }",
        ),
        (
            read("a/b;c=\"\\\u{1}\""),
            "a backslash that no tab, space or visible character follows, at byte 7",
            "Syntax { reason: QuotedPair, index: 7 }",
        ),
        (
            read("a/b;c=\"\u{e9}\""),
            "a character that a quoted value does not hold, at byte 7",
            "Syntax { reason: QuotedCharacter, index: 7 }",
        ),
        (
            read("a/b;c="),
            "an equals sign that no value follows, at byte 6",
            "Syntax { reason: NoValue, index: 6 }",
        ),
        (
            read("a/b;q=1;Q=1"),
            "a parameter named as an earlier one is, at byte 8",
            "Syntax { reason: DuplicateParameter, index: 8 }",
        ),
        (
            read("a/b;q=0.1234"),
            "a weight that is no qvalue, at byte 11",
            "Syntax { reason: Weight, index: 11 }",
        ),
        (
            AcceptFormat::builder()
                .min_length(5)
                .build()
                .unwrap()
                .read("a/b")
                .unwrap_err(),
            "the text is 3 code points, shorter than min_length, 5",
            "Length { constraint: MinLength, count: 3, bound: 5 }",
        ),
        (
            read(&"\u{e9}".repeat(1025)),
            "the text is 1025 code points, longer than max_length, 1024",
            "Length { constraint: MaxLength, count: 1025, bound: 1024 }",
        ),
        (
            AcceptFormat::builder()
                .min_length(5)
                .build()
                .unwrap()
                .read("*")
                .unwrap_err(),
            "the text is 1 code point, shorter than min_length, 5",
            "Length { constraint: MinLength, count: 1, bound: 5 }",
        ),
    ];
    for (error, message, debug) in cases {
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), debug);
    }
}

/// Each refusal of the field grammar, by the text refused: its message and its `Debug`, whole.
#[test]
fn a_refusal_of_the_field_grammar_says_what_and_where_and_nothing_of_the_text() {
    let quoted = |text: &[u8]| field::read_quoted_string(text).unwrap_err();
    let value = |text: &[u8]| field::read_field_value(text).unwrap_err();
    let cases: [(FieldSyntaxError, &str, &str); 11] = [
        (
            quoted(b"a"),
            "a quoted string that does not begin with a quote, at byte 0",
            "FieldSyntaxError { reason: NoOpeningQuote, index: 0 }",
        ),
        (
            quoted(b"\"a"),
            "a quoted string that is not closed, at byte 0",
            "FieldSyntaxError { reason: UnclosedQuote, index: 0 }",
        ),
        (
            quoted(b"\"a\\"),
            "a backslash that no tab, space or visible character follows, at byte 2",
            "FieldSyntaxError { reason: QuotedPair, index: 2 }",
        ),
        (
            quoted("\"a\u{e9}\"".as_bytes()),
            "a character that a quoted string does not hold, at byte 2",
            "FieldSyntaxError { reason: QuotedCharacter, index: 2 }",
        ),
        (
            quoted(b"\"a\"b"),
            "a text that goes on after the closing quote, at byte 3",
            "FieldSyntaxError { reason: AfterClosingQuote, index: 3 }",
        ),
        (
            value(b" a"),
            "a field value that begins with whitespace, at byte 0",
            "FieldSyntaxError { reason: LeadingWhitespace, index: 0 }",
        ),
        (
            value(b"a\t"),
            "a field value that ends in whitespace, at byte 1",
            "FieldSyntaxError { reason: TrailingWhitespace, index: 1 }",
        ),
        (
            value(b"a\r\n"),
            "a CR, an LF or a NUL, which no field value holds, at byte 1",
            "FieldSyntaxError { reason: CrLfOrNul, index: 1 }",
        ),
        (
            value(b"a\x7F"),
            "a control character, which no field value holds, at byte 1",
            "FieldSyntaxError { reason: Control, index: 1 }",
        ),
        (
            value(b"ab\xFF"),
            "a character beyond ASCII, which no field value holds here, at byte 2",
            "FieldSyntaxError { reason: BeyondAscii, index: 2 }",
        ),
        (
            field::write_token_or_quoted_string(&mut String::new(), "ab\u{0}").unwrap_err(),
            "a character that a quoted string does not hold, at byte 2",
            "FieldSyntaxError { reason: QuotedCharacter, index: 2 }",
        ),
    ];
    for (error, message, debug) in cases {
        assert_eq!(error.to_string(), message);
        assert_eq!(format!("{error:?}"), debug);
    }
}

/// No refusal of `Accept`, of a media range or of the field grammar shows any of the text, by any
/// read, and none has a cause.
#[test]
fn no_refusal_of_accept_or_of_the_field_grammar_shows_the_text() {
    use std::error::Error;

    let texts = [
        "SECRETx",
        "a/SECRETx, SECRETx",
        "SECRETx\u{e9}/b",
        "a/SECRETx\u{e9}",
        "a/b;SECRETx",
        "a/b;SECRETx=\"\u{e9}\"",
        "a/b;SECRETx=\"\\\u{1}\"",
        "a/b;SECRETx=\"x",
        "a/b;q=SECRETx",
        "a/b;SECRETx=1;secretx=2",
        "a/b SECRETx",
        "a/b;SECRETx=",
    ];
    let long = format!("a/SECRETx{}", "\u{e9}".repeat(1100));
    let short = AcceptFormat::builder().min_length(100).build().unwrap();
    let mut shown = Vec::new();
    for text in texts.iter().copied().chain([long.as_str()]) {
        let errors: Vec<Box<dyn Error>> = vec![
            Box::new(AcceptFormat::STANDARD.read(text).unwrap_err()),
            Box::new(AcceptFormat::STANDARD.read(text.as_bytes()).unwrap_err()),
            Box::new(AcceptFormat::STANDARD.read_media_range(text).unwrap_err()),
            Box::new(text.parse::<Accept>().unwrap_err()),
            Box::new(short.read_str(text).unwrap_err()),
        ];
        for error in errors {
            assert!(error.source().is_none());
            shown.push(format!("{error} {error:?} {error:#?}"));
        }
    }
    for text in ["SECRETx\u{e9}", " SECRETx", "SECRETx ", "SECRETx\r"] {
        let error = field::read_field_value(text).unwrap_err();
        assert!(error.source().is_none());
        shown.push(format!("{error} {error:?} {error:#?}"));
    }
    for text in [
        "SECRETx",
        "\"SECRETx",
        "\"SECRETx\u{e9}\"",
        "\"SECRETx\"x",
        "\"\\\u{e9}",
    ] {
        let error = field::read_quoted_string(text).unwrap_err();
        shown.push(format!("{error} {error:?} {error:#?}"));
    }
    let error =
        field::write_token_or_quoted_string(&mut String::new(), "SECRETx\u{e9}").unwrap_err();
    shown.push(format!("{error} {error:?} {error:#?}"));
    assert_eq!(shown.len(), 75);
    for shown in shown {
        for held in [
            "SECRET", "secret", "\u{e9}", "U+", "\\u{", "\\x", "\u{fffd}",
        ] {
            assert!(!shown.contains(held), "{shown} shows {held:?}");
        }
    }
}
