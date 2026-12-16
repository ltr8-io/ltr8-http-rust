//! The options: what makes no parser, what each admits, the order they are judged in, and a list
//! as a set.

use ltr8_http::{BuildError, Constraint, MediaType, MediaTypeParser, MediaTypeParserError};

fn refused(parser: &MediaTypeParser<'_>, text: &str) -> Constraint {
    match parser.parse(text) {
        Err(MediaTypeParserError::Constraint { constraint, .. }) => constraint,
        other => panic!("{text}: {other:?}"),
    }
}

fn message(built: Result<MediaTypeParser<'_>, BuildError>) -> String {
    built.unwrap_err().to_string()
}

/// Each way that options make no parser, once, with the message that says which.
#[test]
fn options_that_admit_nothing_make_no_parser() {
    let b = MediaTypeParser::builder;
    let cases = [
        (
            b().max_length(0).build(),
            "max_length is 0, which admits no text",
        ),
        (
            b().max_length(8193).build(),
            "max_length is above 8192, the most there is",
        ),
        (
            b().max_length(usize::MAX).build(),
            "max_length is above 8192, the most there is",
        ),
        (
            b().min_length(1025).build(),
            "min_length is above max_length",
        ),
        (
            b().min_length(11).max_length(10).build(),
            "min_length is above max_length",
        ),
        (
            b().min_length(usize::MAX).max_length(8192).build(),
            "min_length is above max_length",
        ),
        (
            b().types(&[]).build(),
            "types is empty, which admits no media type",
        ),
        (
            b().types(&["text", ""]).build(),
            "types holds a name that is no restricted-name",
        ),
        (
            b().types(&["*"]).build(),
            "types holds a name that is no restricted-name",
        ),
        (
            b().types(&["te xt"]).build(),
            "types holds a name that is no restricted-name",
        ),
        (
            b().types(&["text", "-a"]).build(),
            "types holds a name that is no restricted-name",
        ),
        (
            b().types(&["\u{e9}"]).build(),
            "types holds a name that is no restricted-name",
        ),
        (
            b().suffixes(&[]).build(),
            "suffixes is empty, which admits no media type",
        ),
        (
            b().suffixes(&["json", ""]).build(),
            "suffixes holds a name that is no restricted-name",
        ),
        (
            b().suffixes(&["j son"]).build(),
            "suffixes holds a name that is no restricted-name",
        ),
        (
            b().suffixes(&["a+b"]).build(),
            "suffixes holds a name with a plus",
        ),
        (
            b().suffixes(&["json", "x+"]).build(),
            "suffixes holds a name with a plus",
        ),
    ];
    for (built, said) in cases {
        assert_eq!(message(built), said);
    }
    // A name of 128 characters is no restricted-name, and one of 127 is.
    let long = "a".repeat(128);
    assert!(b().types(&[&long]).build().is_err());
    assert!(b().types(&[&long[1..]]).build().is_ok());
    assert!(b().suffixes(&[&long]).build().is_err());
    assert!(b().suffixes(&[&long[1..]]).build().is_ok());
    // The first that is found is the one said: max_length, min_length, types, then suffixes.
    assert_eq!(
        message(b().max_length(0).min_length(5).types(&[]).build()),
        "max_length is 0, which admits no text"
    );
    assert_eq!(
        message(b().min_length(9000).types(&[]).suffixes(&[]).build()),
        "min_length is above max_length"
    );
    assert_eq!(
        message(b().types(&[]).suffixes(&[]).build()),
        "types is empty, which admits no media type"
    );
}

#[test]
fn options_that_admit_something_make_a_parser() {
    let b = MediaTypeParser::builder;
    assert_eq!(b().build(), Ok(MediaTypeParser::ANY));
    assert!(b().max_length(1).build().is_ok());
    assert!(b().max_length(8192).build().is_ok());
    assert!(b().min_length(0).build().is_ok());
    assert!(b().min_length(1024).build().is_ok());
    assert!(b().min_length(8192).max_length(8192).build().is_ok());
    assert!(b().min_length(10).max_length(10).build().is_ok());
    assert!(b().allow_parameters(false).build().is_ok());
    assert!(b().types(&["a"]).build().is_ok());
    assert!(b().suffixes(&["json", "xml"]).build().is_ok());
    // The names of RFC 6838 section 4.2, whatever their case.
    assert!(b().types(&["!#$&-^_.+a"]).build().is_err());
    assert!(b().types(&["a!#$&-^_.+", "9", "Z"]).build().is_ok());
}

/// A setter called twice keeps the second, and a `max_length` given as the default is no option
/// unset, though it admits what none does.
#[test]
fn an_option_given_twice_keeps_the_second() {
    let b = MediaTypeParser::builder;
    let first = b().max_length(5).max_length(2000).build().unwrap();
    assert_eq!(first, b().max_length(2000).build().unwrap());
    assert!(first.is_valid(&format!("a/b;c={}", "b".repeat(1500))));
    let first = b().min_length(5000).min_length(0).build().unwrap();
    assert_eq!(first, b().min_length(0).build().unwrap());
    let first = b()
        .allow_parameters(false)
        .allow_parameters(true)
        .build()
        .unwrap();
    assert!(first.is_valid("a/b;c=d"));
    let first = b().types(&["a"]).types(&["b"]).build().unwrap();
    assert!(first.is_valid("b/c") && !first.is_valid("a/c"));
    let first = b().suffixes(&["a"]).suffixes(&["b"]).build().unwrap();
    assert!(first.is_valid("c/b") && !first.is_valid("c/a"));
    // A setter that was given something that makes no parser is replaced by the second.
    assert!(b().max_length(0).max_length(5).build().is_ok());
    assert!(b().types(&[]).types(&["a"]).build().is_ok());
    let given_default = b().max_length(1024).build().unwrap();
    assert_ne!(given_default, MediaTypeParser::ANY);
    assert_eq!(
        given_default.is_valid("a/b"),
        MediaTypeParser::ANY.is_valid("a/b")
    );
}

#[test]
fn allow_parameters_false_admits_a_media_type_with_no_parameter() {
    let parser = MediaTypeParser::builder()
        .allow_parameters(false)
        .build()
        .unwrap();
    for text in [
        "a/b",
        "text/plain;",
        "text/plain; ;",
        "text/plain ; ;;",
        "A/B ;",
    ] {
        assert!(parser.parse(text).is_ok(), "{text}");
    }
    for text in ["a/b;c=d", "a/b;;c=d", "a/b; c=\"\"", "a/b;c=d;"] {
        assert_eq!(
            refused(&parser, text),
            Constraint::AllowParameters,
            "{text}"
        );
    }
    let allowing = MediaTypeParser::builder()
        .allow_parameters(true)
        .build()
        .unwrap();
    assert!(allowing.is_valid("a/b;c=d"));
    // A text that is no media type is refused for that first.
    assert!(matches!(
        parser.parse("a/b;c"),
        Err(MediaTypeParserError::Syntax { .. })
    ));
}

#[test]
fn types_and_suffixes_compare_without_case_and_suffixes_end_a_subtype_after_a_plus() {
    let types = MediaTypeParser::builder()
        .types(&["TEXT", "Image"])
        .build()
        .unwrap();
    for text in ["text/a", "TEXT/a", "image/a", "IMAGE/a", "tExT/a"] {
        assert!(types.is_valid(text), "{text}");
    }
    for text in ["texts/a", "tex/a", "application/a", "t/a", "text+x/a"] {
        assert_eq!(refused(&types, text), Constraint::Types, "{text}");
    }
    let suffixes = MediaTypeParser::builder()
        .suffixes(&["JSON", "xml"])
        .build()
        .unwrap();
    for text in [
        "a/json",
        "a/JSON",
        "a/b+json",
        "a/b+JSON",
        "a/b+c+xml",
        "a/b++xml",
        "a/XML",
    ] {
        assert!(suffixes.is_valid(text), "{text}");
    }
    for text in [
        "a/xjson",
        "a/b-json",
        "a/json+",
        "a/json+x",
        "a/b+jsonx",
        "a/b.json",
        "a/jso",
        "a/b+",
        "a/a+b+json+c",
        "a/b_json",
    ] {
        assert_eq!(refused(&suffixes, text), Constraint::Suffixes, "{text}");
    }
    // The name given in one case admits the subtype in each, a list is a set, and a name twice is
    // as it would be once.
    let twice = MediaTypeParser::builder()
        .suffixes(&["json", "JSON", "json"])
        .build()
        .unwrap();
    assert!(twice.is_valid("a/b+Json") && !twice.is_valid("a/b+xml"));
    let twice = MediaTypeParser::builder()
        .types(&["a", "A"])
        .build()
        .unwrap();
    assert!(twice.is_valid("a/b") && twice.is_valid("A/b") && !twice.is_valid("b/b"));
}

/// The options on the media type are judged in the order of the table, and the first broken is
/// named; the length is judged before them.
#[test]
fn the_options_on_the_media_type_are_judged_in_their_order() {
    let all = MediaTypeParser::builder()
        .allow_parameters(false)
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert_eq!(refused(&all, "text/plain;a=b"), Constraint::AllowParameters);
    assert_eq!(refused(&all, "text/plain"), Constraint::Types);
    assert_eq!(refused(&all, "image/plain"), Constraint::Suffixes);
    assert!(all.is_valid("image/svg+xml"));
    let two = MediaTypeParser::builder()
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert_eq!(refused(&two, "text/plain;a=b"), Constraint::Types);
    let short = MediaTypeParser::builder()
        .max_length(5)
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(refused(&short, "text/plain"), Constraint::MaxLength);
}

/// The judgement of a value is of the options on a media type, whatever its length.
#[test]
fn a_value_is_judged_by_the_options_on_a_media_type_and_not_by_the_length() {
    let value = MediaType::parse("text/plain;a=b").unwrap();
    let parser = MediaTypeParser::builder()
        .min_length(1000)
        .max_length(1001)
        .allow_parameters(false)
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert_eq!(parser.violation(&value), Some(Constraint::AllowParameters));
    let without = MediaType::parse("text/plain").unwrap();
    assert_eq!(parser.violation(&without), Some(Constraint::Types));
    let length_only = MediaTypeParser::builder().min_length(1000).build().unwrap();
    assert_eq!(length_only.violation(&value), None);
    assert_eq!(MediaTypeParser::ANY.violation(&value), None);
    // A value the parser reads is never one it judges to break an option.
    let admitting = MediaTypeParser::builder()
        .types(&["text"])
        .suffixes(&["plain"])
        .build()
        .unwrap();
    assert_eq!(
        admitting.violation(&admitting.parse("TEXT/PLAIN;a=b").unwrap()),
        None
    );
}

/// A list that a caller gives is as it was after a call: the parser borrows it.
#[test]
fn a_list_a_caller_holds_is_unchanged_by_a_parser() {
    let mut names = vec!["Zed", "alpha", "Beta", "alpha"];
    let before = names.clone();
    {
        let parser = MediaTypeParser::builder().types(&names).build().unwrap();
        assert!(parser.is_valid("zed/a") && parser.is_valid("BETA/a"));
    }
    assert_eq!(names, before);
    names.push("gamma");
    let parser = MediaTypeParser::builder().types(&names).build().unwrap();
    assert!(parser.is_valid("gamma/a"));
}
