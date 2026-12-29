//! `AcceptFormat`, `Accept` and `MediaRange`: each read and write, the quiet forms and the checks,
//! a text, octets and a slice, each refusal with its reason and its index, the weight a field gives
//! a media type, the canonical text and the write rule, the options and a caller's own error.

mod random;

use ltr8_http::{
    Accept, AcceptFormat, AcceptParserError, AcceptReason, Constraint, MediaRange, MediaType,
    MediaTypeFormat,
};
use random::Random;

fn syntax(text: &str) -> (AcceptReason, usize) {
    match AcceptFormat::STANDARD.read(text) {
        Err(AcceptParserError::Syntax { reason, index, .. }) => (reason, index),
        other => panic!("{text:?} answered {other:?}"),
    }
}

fn syntax_of_range(text: &str) -> (AcceptReason, usize) {
    match AcceptFormat::STANDARD.read_media_range(text) {
        Err(AcceptParserError::Syntax { reason, index, .. }) => (reason, index),
        other => panic!("{text:?} answered {other:?}"),
    }
}

/// A range as its type, subtype, parameters and weight.
type Parts<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str)>, u16);

fn media(text: &str) -> MediaType {
    MediaTypeFormat::STANDARD.read(text).unwrap()
}

/// Every read of a format agrees, of a text, octets and a slice of a larger text.
fn agreed(format: &AcceptFormat, text: &str) -> Result<Accept, AcceptParserError> {
    let read = format.read(text);
    let mut larger = b"\xF0\x9F\x98\x80z".to_vec();
    larger.extend(text.as_bytes());
    larger.push(b'z');
    let slice = &larger[5..5 + text.len()];
    assert_eq!(format.read(slice), read, "{text:?}");
    assert_eq!(format.read(text.as_bytes()), read, "{text:?}");
    assert_eq!(format.read(&text.to_owned()), read, "{text:?}");
    assert_eq!(format.try_read(text), read.clone().ok(), "{text:?}");
    assert_eq!(format.is_valid(slice), read.is_ok(), "{text:?}");
    match &read {
        Ok(_) => {
            assert_eq!(format.read_str(slice), Ok(text));
            assert_eq!(format.try_read_str(text), Some(text));
        }
        Err(error) => {
            assert_eq!(format.read_str(slice), Err(*error));
            assert_eq!(format.try_read_str(text), None);
        }
    }
    read
}

/// A field's ranges, each its type, subtype, parameters and weight, in the field's order.
#[test]
fn a_field_is_read_to_its_ranges_in_order() {
    let accept = agreed(
        &AcceptFormat::STANDARD,
        "Text/HTML;Level=1;q=0.5, , application/*;q=0, */*;Q=1.",
    )
    .unwrap();
    let ranges: Vec<Parts<'_>> = accept
        .ranges()
        .iter()
        .map(|range| {
            (
                range.type_(),
                range.subtype(),
                range.parameters().collect(),
                range.weight(),
            )
        })
        .collect();
    assert_eq!(
        ranges,
        [
            ("text", "html", vec![("level", "1")], 500),
            ("application", "*", vec![], 0),
            ("*", "*", vec![], 1000),
        ]
    );
    assert_eq!(accept.ranges()[0].parameter("LEVEL"), Some("1"));
    assert_eq!(accept.ranges()[0].parameter("q"), None);
    // A `q` is the weight wherever it stands, and a parameter after it is the range's.
    let range = AcceptFormat::STANDARD
        .read_media_range("text/html;q=0.5;level=1")
        .unwrap();
    assert_eq!(range.to_string(), "text/html;level=1;q=0.5");
    // Two ranges alike are both kept, and the empty field, `,` and `, ,` hold none.
    assert_eq!(
        agreed(&AcceptFormat::STANDARD, "a/b,a/b")
            .unwrap()
            .ranges()
            .len(),
        2
    );
    for empty in ["", ",", ", ,", " , "] {
        assert!(
            agreed(&AcceptFormat::STANDARD, empty)
                .unwrap()
                .ranges()
                .is_empty()
        );
    }
}

/// Each reason, at its index in bytes into the whole field, by the README's examples.
#[test]
fn each_refusal_names_its_reason_and_its_index_into_the_field() {
    use AcceptReason::*;
    for (text, expected) in [
        (" ", (NoSlash, 0)),
        ("a/b, c", (NoSlash, 5)),
        ("/b", (TypeLength, 0)),
        ("*/html", (TypeCharacter, 0)),
        (" text/html", (TypeCharacter, 0)),
        ("te\"xt, a/b", (TypeCharacter, 2)),
        ("a/", (SubtypeLength, 2)),
        ("text/*html", (SubtypeCharacter, 5)),
        ("text/html ", (TrailingWhitespace, 9)),
        ("a/b c", (Separator, 4)),
        ("a/b;q=2;c", (ParameterName, 9)),
        ("a/b;c=\"d", (UnclosedQuote, 6)),
        ("a/b;c=\"\\\u{1}\"", (QuotedPair, 7)),
        ("a/b;c=\"\u{e9}\"", (QuotedCharacter, 7)),
        ("a/b;c=", (NoValue, 6)),
        ("a/b;q=2;q=3", (DuplicateParameter, 8)),
        ("a/b;c=d;C=e", (DuplicateParameter, 8)),
        ("a/b;q=\"0.5\"", (Weight, 6)),
        ("\u{1F600}/b", (TypeCharacter, 0)),
        ("a/b, \u{e9}/b", (TypeCharacter, 5)),
    ] {
        assert_eq!(syntax(text), expected, "{text:?}");
        let read = agreed(&AcceptFormat::STANDARD, text);
        assert!(read.is_err());
    }
    // A range read alone: the empty text, whitespace at either end and a comma.
    for (text, expected) in [
        ("", (NoSlash, 0)),
        ("a/b,c/d", (SubtypeCharacter, 3)),
        (" a/b", (TypeCharacter, 0)),
        ("a/b ", (TrailingWhitespace, 3)),
        ("a/b;q=1.001", (Weight, 10)),
    ] {
        assert_eq!(syntax_of_range(text), expected, "{text:?}");
        assert_eq!(AcceptFormat::STANDARD.try_read_media_range(text), None);
        assert!(!AcceptFormat::STANDARD.is_valid_media_range(text));
    }
    assert!(AcceptFormat::STANDARD.is_valid_media_range("a/b; "));
}

/// The weight is the `qvalue` grammar's, in thousandths, read by no parser of a number.
#[test]
fn a_weight_is_read_by_the_grammar_of_a_qvalue() {
    for (q, weight) in [
        ("0", 0),
        ("1", 1000),
        ("0.", 0),
        ("1.", 1000),
        ("0.5", 500),
        ("0.05", 50),
        ("0.001", 1),
        ("0.999", 999),
        ("1.000", 1000),
    ] {
        let range = AcceptFormat::STANDARD
            .read_media_range(&format!("a/b;q={q}"))
            .unwrap();
        assert_eq!(range.weight(), weight, "{q}");
    }
    // The index is the first character the grammar does not admit where it stands.
    for (q, at) in [
        (".5", 0),
        ("00.5", 1),
        ("+0.5", 0),
        ("0.1234", 5),
        ("1.001", 4),
        ("2", 0),
        ("1e0", 1),
        ("NaN", 0),
        ("0.a", 2),
    ] {
        assert_eq!(
            syntax_of_range(&format!("a/b;q={q}")),
            (AcceptReason::Weight, 6 + at),
            "{q}"
        );
    }
}

/// The weight a field gives a media type: the most specific range that matches, then the first;
/// RFC 9110 section 12.5.1's Table 5 as its verified erratum 7138 corrects it.
#[test]
fn a_field_gives_a_media_type_the_weight_of_its_most_specific_range() {
    let accept: Accept = "text/*;q=0.3, text/plain;q=0.7, text/plain;format=flowed, \
                          text/plain;format=fixed;q=0.4, */*;q=0.5"
        .parse()
        .unwrap();
    for (media_type, weight) in [
        ("text/plain;format=flowed", 1000),
        ("text/plain", 700),
        ("text/html", 300),
        ("image/jpeg", 500),
        ("text/plain;format=fixed", 400),
        ("text/html;level=3", 300),
    ] {
        assert_eq!(accept.weight(&media(media_type)), weight, "{media_type}");
    }
    // Values compare as two media types compare them: a quoted value equal to its token, and
    // `charset`'s without case. Of two as specific, the first in the field.
    let accept: Accept = "text/plain;charset=UTF-8;q=0.2, text/plain;a=\"b\";q=0.9"
        .parse()
        .unwrap();
    assert_eq!(accept.weight(&media("text/plain;charset=\"utf-8\"")), 200);
    assert_eq!(accept.weight(&media("text/plain;a=b;charset=utf-8")), 200);
    assert_eq!(accept.weight(&media("text/plain;a=B")), 0);
    // No range matches, and a field of no range: 0.
    assert_eq!(accept.weight(&media("image/png")), 0);
    let none = AcceptFormat::STANDARD.read("").unwrap();
    assert_eq!(none.weight(&media("a/b")), 0);
    let range: MediaRange = "text/*;a=b".parse().unwrap();
    assert!(range.matches(&media("text/x;a=b;c=d")));
    assert!(!range.matches(&media("text/x")));
    assert!(!range.matches(&media("image/x;a=b")));
}

/// The canonical text: each range as a media type is written, `;q=` and the fewest digits where
/// the weight is not 1, joined by `", "`; written into a text or octets, and read back.
#[test]
fn a_field_is_written_in_its_canonical_text() {
    for (text, canonical) in [
        ("", ""),
        ("a/b", "a/b"),
        ("A/B ; Q=1.000", "a/b"),
        ("a/b;q=0.500,c/*;q=0.050", "a/b;q=0.5, c/*;q=0.05"),
        ("*/*;q=0.", "*/*;q=0"),
        ("a/b;q=0.001;Z=\"x y\";c=d", "a/b;c=d;z=\"x y\";q=0.001"),
        ("a/b,a/b", "a/b, a/b"),
    ] {
        let accept = AcceptFormat::STANDARD.read(text).unwrap();
        assert_eq!(accept.to_string(), canonical);
        assert_eq!(format!("{accept:>3}").trim_start(), canonical);
        let mut written = String::from("x");
        let mut octets = b"x".to_vec();
        AcceptFormat::STANDARD.write(&mut written, &accept).unwrap();
        AcceptFormat::STANDARD.write(&mut octets, &accept).unwrap();
        assert_eq!(written, format!("x{canonical}"));
        assert_eq!(octets, written.as_bytes());
        assert_eq!(AcceptFormat::STANDARD.read(canonical), Ok(accept));
    }
    let range = AcceptFormat::STANDARD
        .read_media_range("A/B;q=0.7")
        .unwrap();
    let mut written = Vec::new();
    AcceptFormat::STANDARD
        .write_media_range(&mut written, &range)
        .unwrap();
    assert_eq!(written, b"a/b;q=0.7");
    assert!(AcceptFormat::STANDARD.is_writable_media_range(&range));
    assert_eq!(
        format!("{range:?}"),
        "MediaRange { type: \"a\", subtype: \"b\", parameters: {}, weight: 700 }"
    );
}

/// What a format reads it writes, but where a length judges the canonical spelling: an `Accept`
/// joined by bare commas is longer written, and a range written may be shorter than read. A refused
/// write writes nothing, and the text as given goes both ways.
#[test]
fn a_write_is_held_to_the_length_and_a_refused_one_writes_nothing() {
    let narrow = AcceptFormat::builder().max_length(7).build().unwrap();
    let accept = narrow.read("a/b,a/b").unwrap();
    let mut sink = String::from("x");
    assert_eq!(
        narrow.write(&mut sink, &accept),
        Err(constraint_error(Constraint::MaxLength, 8, 7))
    );
    assert!(!narrow.is_writable(&accept));
    assert_eq!(sink, "x");
    narrow.write_str(&mut sink, "a/b,a/b").unwrap();
    assert_eq!(sink, "xa/b,a/b");
    assert!(narrow.is_writable_str("a/b,a/b"));
    let long = AcceptFormat::builder().min_length(9).build().unwrap();
    let range = long.read_media_range("a/b;q=1.0").unwrap();
    let mut octets = Vec::new();
    assert_eq!(
        long.write_media_range(&mut octets, &range),
        Err(constraint_error(Constraint::MinLength, 3, 9))
    );
    assert!(octets.is_empty());
    assert!(!long.is_writable_media_range(&range));
    // A write of a text is judged as a read is, its index into the text given.
    let error = AcceptFormat::STANDARD
        .write_str(&mut sink, "a/b, c")
        .unwrap_err();
    assert!(matches!(
        error,
        AcceptParserError::Syntax {
            reason: AcceptReason::NoSlash,
            index: 5,
            ..
        }
    ));
    assert!(!AcceptFormat::STANDARD.is_writable_str("a/b, c"));
    assert_eq!(sink, "xa/b,a/b");
}

/// The refusal of a length, as a read of a text of `count` letters by a format of the bound makes
/// it: a program cannot make one itself.
fn constraint_error(constraint: Constraint, count: u64, bound: u64) -> AcceptParserError {
    let text = "a".repeat(usize::try_from(count).unwrap());
    let format = match constraint {
        Constraint::MinLength => AcceptFormat::builder().min_length(bound).build(),
        _ => AcceptFormat::builder().max_length(bound).build(),
    }
    .unwrap();
    format.read(&text).unwrap_err()
}

/// The length is judged first, in code points, whatever else is wrong, and its refusal carries
/// the count and the bound.
#[test]
fn the_length_is_judged_first_in_code_points() {
    let format = AcceptFormat::builder()
        .min_length(3)
        .max_length(6)
        .build()
        .unwrap();
    for (text, expected) in [
        ("ab", Some((Constraint::MinLength, 2, 3))),
        ("\u{1F600}\u{1F600}", Some((Constraint::MinLength, 2, 3))),
        ("a/b", None),
        ("\u{e9}/\u{e9}/\u{e9}/", None),
        (
            "\u{e9}/\u{e9}/\u{e9}/b",
            Some((Constraint::MaxLength, 7, 6)),
        ),
        ("a/b, c/d", Some((Constraint::MaxLength, 8, 6))),
    ] {
        let read = format.read(text);
        match expected {
            Some((constraint, count, bound)) => {
                let Err(AcceptParserError::Length {
                    constraint: c,
                    count: n,
                    bound: b,
                    ..
                }) = read
                else {
                    panic!("{text:?}: {read:?}");
                };
                assert_eq!((c, n, b), (constraint, count, bound), "{text:?}");
                assert!(matches!(
                    format.read_media_range(text),
                    Err(AcceptParserError::Length { .. })
                ));
            }
            None => assert!(!matches!(read, Err(AcceptParserError::Length { .. }))),
        }
    }
    // 1,024 by default, and 8,192 at most.
    let field = |n: usize| format!("a/{}", "b".repeat(n - 2));
    assert!(
        AcceptFormat::STANDARD
            .read(&field(1024))
            .is_err_and(|e| matches!(
                e,
                AcceptParserError::Syntax {
                    reason: AcceptReason::SubtypeLength,
                    ..
                }
            ))
    );
    let many = "a/b,".repeat(256);
    assert_eq!(many.len(), 1024);
    assert_eq!(
        AcceptFormat::STANDARD.read(&many).unwrap().ranges().len(),
        256
    );
    assert!(matches!(
        AcceptFormat::STANDARD.read(&format!("{many},")),
        Err(AcceptParserError::Length {
            constraint: Constraint::MaxLength,
            count: 1025,
            bound: 1024,
            ..
        })
    ));
    let widest = AcceptFormat::builder().max_length(8192).build().unwrap();
    assert!(widest.is_valid(&many.repeat(8)));
    assert!(!widest.is_valid(&format!("{},", many.repeat(8))));
}

/// A text of 1 GiB is refused for its size alone: no quiet read and no check touches its zeros.
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let text = vec![0u8; 1 << 30];
    assert!(!AcceptFormat::STANDARD.is_valid(&text));
    assert!(AcceptFormat::STANDARD.try_read(&text).is_none());
    assert!(AcceptFormat::STANDARD.try_read_media_range(&text).is_none());
    assert!(matches!(
        AcceptFormat::STANDARD.read(&text),
        Err(AcceptParserError::Length {
            constraint: Constraint::MaxLength,
            count: 1_073_741_824,
            bound: 1024,
            ..
        })
    ));
}

/// Options that admit nothing make no format, with the message that says which; the accessors
/// answer the options in force, and a format built again from them is equal to it.
#[test]
fn the_options_are_judged_at_build_and_answered_by_the_accessors() {
    for (builder, message) in [
        (
            AcceptFormat::builder().max_length(0),
            "max_length is 0, which admits no text",
        ),
        (
            AcceptFormat::builder().max_length(8193),
            "max_length is above 8192, the most there is",
        ),
        (
            AcceptFormat::builder().min_length(1025),
            "min_length is above max_length",
        ),
        (
            AcceptFormat::builder().min_length(5).max_length(4),
            "min_length is above max_length",
        ),
    ] {
        assert_eq!(builder.build().unwrap_err().to_string(), message);
    }
    let format = AcceptFormat::builder()
        .max_length(9)
        .max_length(8192)
        .min_length(8192)
        .build()
        .unwrap();
    assert_eq!((format.min_length(), format.max_length()), (8192, 8192));
    let again = AcceptFormat::builder()
        .min_length(format.min_length())
        .max_length(format.max_length())
        .build()
        .unwrap();
    assert_eq!(again, format);
    assert_eq!(
        AcceptFormat::builder().max_length(1024).build(),
        Ok(AcceptFormat::STANDARD)
    );
    assert_eq!(
        (
            AcceptFormat::STANDARD.min_length(),
            AcceptFormat::STANDARD.max_length()
        ),
        (0, 1024)
    );
    assert_eq!(AcceptFormat::default(), AcceptFormat::STANDARD);
    assert_eq!(
        format!("{:?}", AcceptFormat::STANDARD),
        "AcceptFormat { min_length: 0, max_length: 1024 }"
    );
    assert_eq!(
        format!("{:?}", AcceptFormat::builder().max_length(5)),
        "AcceptFormatBuilder { min_length: None, max_length: Some(5) }"
    );
    static NARROW: AcceptFormat = match AcceptFormat::builder().max_length(64).build() {
        Ok(format) => format,
        Err(_) => panic!("options that admit something"),
    };
    assert!(NARROW.is_valid("text/html"));
}

/// A caller makes its own error at the call, holding its own text, from the library's error.
#[test]
fn a_caller_makes_its_own_error_holding_its_own_text() {
    #[derive(Debug, PartialEq)]
    struct Mine {
        text: String,
        index: Option<usize>,
    }
    let read = |text: &str| {
        AcceptFormat::STANDARD.read(text).map_err(|error| Mine {
            text: text.to_owned(),
            index: match error {
                AcceptParserError::Syntax { index, .. } => Some(index),
                _ => None,
            },
        })
    };
    assert_eq!(
        read("text/html, image/png;q=2"),
        Err(Mine {
            text: "text/html, image/png;q=2".into(),
            index: Some(23),
        })
    );
    assert!(read("text/html").is_ok());
}

/// A format shared between threads answers as it does alone.
#[test]
fn a_format_is_shared_between_threads() {
    let format = AcceptFormat::builder().max_length(100).build().unwrap();
    let answers: Vec<bool> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|n| scope.spawn(move || format.is_valid(&"a/b,".repeat(n * 10))))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_eq!(answers, [true, true, true, false]);
    assert_eq!(format.max_length(), 100);
}

/// Pieces of a field, and pieces that break one.
const RANGES: [&str; 10] = [
    "a/b",
    "*/*",
    "text/*",
    "Text/HTML",
    "a/b;c=d",
    "a/b;q=0.5",
    "a/b ;Q=1",
    "a/b;c=\"x, y\"",
    "a/b;q=0.123;c",
    "*/html",
];
const COMMAS: [&str; 6] = [",", ", ", " ,", ",,", "\t, ", ", ,"];
const BREAKS: [&str; 9] = [";", "=", "\"", " ", "\u{1F600}", "\\", "q=2", ",", "/"];

/// A field that is an `Accept` more often than not, and then broken at a place, a time in four.
fn field(random: &mut Random) -> String {
    let mut text = String::new();
    for at in 0..random.below(5) {
        if at > 0 {
            text.push_str(random.one_of(&COMMAS));
        }
        text.push_str(random.one_of(&RANGES));
    }
    if random.below(4) == 0 {
        let at = random.below(text.len() + 1);
        if text.is_char_boundary(at) {
            text.insert_str(at, random.one_of(&BREAKS));
        }
    }
    text
}

/// Every read of a slice answers as its check, and every write of it, of the field it reads to and
/// of the range it reads to, answers as the read of the text the write would append: a field
/// written in its canonical text, longer than the field read where its commas are bare, is refused
/// for a length it breaks with that text's count. The slice is cut from a larger text that holds a
/// character beyond U+FFFF before it, so an index of the larger text's would differ. Each sink, a
/// `String` and a `Vec<u8>` that hold text already, the second octets that are no UTF-8, keeps
/// what it held, gains each text written alone and nothing of a refused write; and each check
/// answers true exactly where its write succeeds.
#[test]
fn a_write_of_a_slice_answers_as_its_read_and_keeps_what_its_sink_held() {
    let b = AcceptFormat::builder;
    let formats = [
        AcceptFormat::STANDARD,
        b().min_length(9).max_length(30).build().unwrap(),
        b().max_length(12).build().unwrap(),
        b().min_length(1).max_length(8192).build().unwrap(),
    ];
    let widest = b().max_length(8192).build().unwrap();
    let mut random = Random(0x0041_4343_4550);
    let before = "\u{1F600}z";
    let (mut written, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let text = field(&mut random);
        let larger = format!("{before}{text}z");
        let slice = &larger[before.len()..before.len() + text.len()];
        let accept = widest.read(slice).ok();
        let range = widest.read_media_range(slice).ok();
        for format in formats {
            let read = format.read(slice).map(|_| ());
            let read_range = format.read_media_range(slice).map(|_| ());
            assert_eq!(format.is_valid(slice), read.is_ok(), "{slice:?}");
            assert_eq!(format.try_read(slice).is_some(), read.is_ok());
            assert_eq!(format.is_valid_media_range(slice), read_range.is_ok());
            assert_eq!(
                format.try_read_media_range(slice).is_some(),
                read_range.is_ok()
            );
            let mut sink = String::from("\u{1F600}<");
            let mut octets = b"\xFF\xC3<".to_vec();
            let mut appended = String::new();
            assert_eq!(format.write_str(&mut sink, slice), read, "{slice:?}");
            assert_eq!(format.write_str(&mut octets, slice), read);
            assert_eq!(format.is_writable_str(slice), read.is_ok());
            if read.is_ok() {
                appended.push_str(slice);
            }
            if let Some(accept) = &accept {
                let canonical = accept.to_string();
                let answer = format.write(&mut sink, accept);
                assert_eq!(format.write(&mut octets, accept), answer);
                assert_eq!(answer, format.read(&canonical).map(|_| ()), "{canonical:?}");
                assert_eq!(format.is_writable(accept), answer.is_ok());
                if answer.is_ok() {
                    appended.push_str(&canonical);
                }
                count(&mut written, &mut refused, answer.is_ok());
            }
            if let Some(range) = &range {
                let canonical = range.to_string();
                let answer = format.write_media_range(&mut sink, range);
                assert_eq!(format.write_media_range(&mut octets, range), answer);
                assert_eq!(answer, format.read_media_range(&canonical).map(|_| ()));
                assert_eq!(format.is_writable_media_range(range), answer.is_ok());
                if answer.is_ok() {
                    appended.push_str(&canonical);
                }
                count(&mut written, &mut refused, answer.is_ok());
            }
            assert_eq!(sink, format!("\u{1F600}<{appended}"));
            assert_eq!(octets, [b"\xFF\xC3<", appended.as_bytes()].concat());
        }
    }
    assert!(written > 20_000 && refused > 5_000, "{written} {refused}");
}

fn count(written: &mut usize, refused: &mut usize, ok: bool) {
    if ok {
        *written += 1;
    } else {
        *refused += 1;
    }
}
