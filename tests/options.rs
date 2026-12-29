//! The options: what makes no format, what each admits, the order they are judged in, and a list
//! as a set.

use ltr8_http::{BuildError, Constraint, MediaType, MediaTypeFormat, MediaTypeParserError};

fn refused(format: &MediaTypeFormat<'_>, text: &str) -> Constraint {
    match format.read(text) {
        Err(
            MediaTypeParserError::Length { constraint, .. }
            | MediaTypeParserError::Constraint { constraint, .. },
        ) => constraint,
        other => panic!("{text}: {other:?}"),
    }
}

fn message(built: Result<MediaTypeFormat<'_>, BuildError>) -> String {
    built.unwrap_err().to_string()
}

/// Each way that options make no format, once, with the message that says which.
#[test]
fn options_that_admit_nothing_make_no_format() {
    let b = MediaTypeFormat::builder;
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
            b().max_length(u64::MAX).build(),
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
            b().min_length(u64::MAX).max_length(8192).build(),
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
fn options_that_admit_something_make_a_format() {
    let b = MediaTypeFormat::builder;
    assert_eq!(b().build(), Ok(MediaTypeFormat::STANDARD));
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

/// A setter called twice keeps the second, and an option given as its default makes the format
/// that none makes.
#[test]
fn an_option_given_twice_keeps_the_second() {
    let b = MediaTypeFormat::builder;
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
    // A setter that was given something that makes no format is replaced by the second.
    assert!(b().max_length(0).max_length(5).build().is_ok());
    assert!(b().types(&[]).types(&["a"]).build().is_ok());
    let given_default = b()
        .max_length(1024)
        .min_length(0)
        .allow_parameters(true)
        .build()
        .unwrap();
    assert_eq!(given_default, MediaTypeFormat::STANDARD);
}

/// Each accessor answers the option in force, and a format built again from them is the first.
#[test]
fn a_format_built_again_from_its_accessors_is_equal_to_it() {
    let b = MediaTypeFormat::builder;
    let standard = MediaTypeFormat::STANDARD;
    assert_eq!(
        (
            standard.min_length(),
            standard.max_length(),
            standard.allow_parameters(),
            standard.types(),
            standard.suffixes()
        ),
        (0, 1024, true, None, None)
    );
    for format in [
        standard,
        b().min_length(3).max_length(90).build().unwrap(),
        b().allow_parameters(false)
            .types(&["Text", "a"])
            .build()
            .unwrap(),
        b().suffixes(&["json"]).max_length(8192).build().unwrap(),
    ] {
        let mut again = b()
            .min_length(format.min_length())
            .max_length(format.max_length())
            .allow_parameters(format.allow_parameters());
        if let Some(types) = format.types() {
            again = again.types(types);
        }
        if let Some(suffixes) = format.suffixes() {
            again = again.suffixes(suffixes);
        }
        assert_eq!(again.build(), Ok(format));
    }
    let format = b().types(&["Text", "a"]).build().unwrap();
    assert_eq!(format.types(), Some(["Text", "a"].as_slice()));
}

#[test]
fn allow_parameters_false_admits_a_media_type_with_no_parameter() {
    let format = MediaTypeFormat::builder()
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
        assert!(format.read(text).is_ok(), "{text}");
    }
    for text in ["a/b;c=d", "a/b;;c=d", "a/b; c=\"\"", "a/b;c=d;"] {
        assert_eq!(
            refused(&format, text),
            Constraint::AllowParameters,
            "{text}"
        );
    }
    let allowing = MediaTypeFormat::builder()
        .allow_parameters(true)
        .build()
        .unwrap();
    assert!(allowing.is_valid("a/b;c=d"));
    // A text that is no media type is refused for that first.
    assert!(matches!(
        format.read("a/b;c"),
        Err(MediaTypeParserError::Syntax { .. })
    ));
}

#[test]
fn types_and_suffixes_compare_without_case_and_suffixes_end_a_subtype_after_a_plus() {
    let types = MediaTypeFormat::builder()
        .types(&["TEXT", "Image"])
        .build()
        .unwrap();
    for text in ["text/a", "TEXT/a", "image/a", "IMAGE/a", "tExT/a"] {
        assert!(types.is_valid(text), "{text}");
    }
    for text in ["texts/a", "tex/a", "application/a", "t/a", "text+x/a"] {
        assert_eq!(refused(&types, text), Constraint::Types, "{text}");
    }
    let suffixes = MediaTypeFormat::builder()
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
    let twice = MediaTypeFormat::builder()
        .suffixes(&["json", "JSON", "json"])
        .build()
        .unwrap();
    assert!(twice.is_valid("a/b+Json") && !twice.is_valid("a/b+xml"));
    let twice = MediaTypeFormat::builder()
        .types(&["a", "A"])
        .build()
        .unwrap();
    assert!(twice.is_valid("a/b") && twice.is_valid("A/b") && !twice.is_valid("b/b"));
}

/// The options on the media type are judged in the order of the table, and the first broken is
/// named; the length is judged before them.
#[test]
fn the_options_on_the_media_type_are_judged_in_their_order() {
    let all = MediaTypeFormat::builder()
        .allow_parameters(false)
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert_eq!(refused(&all, "text/plain;a=b"), Constraint::AllowParameters);
    assert_eq!(refused(&all, "text/plain"), Constraint::Types);
    assert_eq!(refused(&all, "image/plain"), Constraint::Suffixes);
    assert!(all.is_valid("image/svg+xml"));
    let two = MediaTypeFormat::builder()
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert_eq!(refused(&two, "text/plain;a=b"), Constraint::Types);
    let short = MediaTypeFormat::builder()
        .max_length(5)
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(refused(&short, "text/plain"), Constraint::MaxLength);
}

/// A write of a media type is judged by the length of its canonical text and then by the options
/// on it, in their order, and names the first broken. Where it is an option, its places are in the
/// text it would have appended.
#[test]
fn a_write_is_judged_by_its_length_and_then_the_options_on_the_media_type() {
    let written = |format: &MediaTypeFormat<'_>, media_type: &MediaType| {
        let mut sink = String::from("before");
        let answer = format.write(&mut sink, media_type);
        assert_eq!(answer.is_ok(), format.is_writable(media_type));
        if answer.is_err() {
            assert_eq!(sink, "before", "a refused write wrote");
        }
        answer
    };
    let value = MediaTypeFormat::STANDARD.read("Text/Plain ; A=b").unwrap();
    let format = MediaTypeFormat::builder()
        .min_length(1000)
        .max_length(1001)
        .allow_parameters(false)
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert!(matches!(
        written(&format, &value),
        Err(MediaTypeParserError::Length {
            constraint: Constraint::MinLength,
            count: 14,
            bound: 1000,
            ..
        })
    ));
    let options = MediaTypeFormat::builder()
        .allow_parameters(false)
        .types(&["image"])
        .suffixes(&["xml"])
        .build()
        .unwrap();
    assert!(matches!(
        written(&options, &value),
        Err(MediaTypeParserError::Constraint {
            constraint: Constraint::AllowParameters,
            slash: 4,
            subtype_end: 10,
            ..
        })
    ));
    let without = MediaTypeFormat::STANDARD.read("text/plain").unwrap();
    assert!(matches!(
        written(&options, &without),
        Err(MediaTypeParserError::Constraint {
            constraint: Constraint::Types,
            ..
        })
    ));
    let image = MediaTypeFormat::STANDARD.read("image/png").unwrap();
    assert!(matches!(
        written(&options, &image),
        Err(MediaTypeParserError::Constraint {
            constraint: Constraint::Suffixes,
            slash: 5,
            subtype_end: 9,
            ..
        })
    ));
    let short = MediaTypeFormat::builder().max_length(13).build().unwrap();
    assert!(matches!(
        written(&short, &value),
        Err(MediaTypeParserError::Length {
            constraint: Constraint::MaxLength,
            count: 14,
            bound: 13,
            ..
        })
    ));
    assert!(written(&MediaTypeFormat::STANDARD, &value).is_ok());
    // A value the format reads is one it writes.
    let admitting = MediaTypeFormat::builder()
        .types(&["text"])
        .suffixes(&["plain"])
        .build()
        .unwrap();
    let read = admitting.read("TEXT/PLAIN;a=b").unwrap();
    let mut sink = Vec::new();
    admitting.write(&mut sink, &read).unwrap();
    assert_eq!(sink, b"text/plain;a=b");
}

/// A list that a caller gives is as it was after a call: the format borrows it.
#[test]
fn a_list_a_caller_holds_is_unchanged_by_a_format() {
    let mut names = vec!["Zed", "alpha", "Beta", "alpha"];
    let before = names.clone();
    {
        let format = MediaTypeFormat::builder().types(&names).build().unwrap();
        assert!(format.is_valid("zed/a") && format.is_valid("BETA/a"));
    }
    assert_eq!(names, before);
    names.push("gamma");
    let format = MediaTypeFormat::builder().types(&names).build().unwrap();
    assert!(format.is_valid("gamma/a"));
}
