//! The length limits at their sizes: 1,024 code points by default and 8,192 at the upper bound,
//! each and one more, through every read, and a text of any size. The suite holds these texts too.

use std::fmt::Write;

use ltr8_http::{Constraint, MediaType, MediaTypeParser, MediaTypeParserError, Reason};

fn syntax(error: &MediaTypeParserError) -> (Reason, Option<usize>) {
    match error {
        MediaTypeParserError::Syntax { reason, index, .. } => (*reason, *index),
        other => panic!("{other:?} is no refusal of the syntax"),
    }
}

fn constraint(error: &MediaTypeParserError) -> Constraint {
    match error {
        MediaTypeParserError::Constraint { constraint, .. } => *constraint,
        other => panic!("{other:?} is no refusal of an option"),
    }
}

/// A media type of exactly this many octets: `text/plain` and parameters `;a=b` and then letters.
fn media_type_of(length: usize) -> String {
    assert!(length >= 13);
    format!("text/plain;a={}", "b".repeat(length - 13))
}

/// Every read the default has, answered for a text.
fn plain(text: &[u8]) -> Vec<Result<MediaType, MediaTypeParserError>> {
    let mut larger = b"/;\"".to_vec();
    larger.extend(text);
    larger.extend(b"\\;");
    let mut answers = vec![
        MediaType::parse(text),
        MediaType::parse(&larger[3..3 + text.len()]),
        MediaTypeParser::ANY.parse(text),
    ];
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(MediaType::parse(text));
        answers.push(MediaType::parse(&text.to_owned()));
        answers.push(text.parse());
    }
    answers
}

fn at_the_default(text: &str, one_more: &str) {
    for answer in plain(text.as_bytes()) {
        assert!(answer.is_ok(), "{answer:?}");
    }
    assert!(MediaType::is_valid(text) && MediaTypeParser::ANY.is_valid(text));
    for answer in plain(one_more.as_bytes()) {
        assert_eq!(constraint(&answer.unwrap_err()), Constraint::MaxLength);
    }
    assert!(!MediaType::is_valid(one_more) && !MediaTypeParser::ANY.is_valid(one_more));
}

#[test]
fn a_media_type_of_1024_octets_is_read_and_one_more_is_refused() {
    at_the_default(&media_type_of(1024), &media_type_of(1025));
    // A character is its octets, and the text is counted as it is written, with its quoting.
    let quoted = format!("text/plain;a=\"{}\"", "\\\\".repeat(504));
    assert_eq!(quoted.len(), 1023);
    at_the_default(&format!("{quoted};"), &format!("{quoted};;"));
    let spaces = format!("text/plain{}", " ".repeat(1013));
    assert_eq!(spaces.len(), 1023);
    // Trailing whitespace is refused for what it is, and not for its length, at the limit.
    let error = MediaType::parse(&format!("{spaces} ")).unwrap_err();
    assert_eq!(syntax(&error), (Reason::TrailingWhitespace, Some(10)));
    // Four octets a character, and a character beyond the Basic Multilingual Plane, are one code
    // point: 1,024 of them are read as far as their form, and 1,025 are refused for their length.
    let faces = format!("text/plain;a=\"{}\"", "\u{1F600}".repeat(1009));
    assert_eq!(faces.chars().count(), 1024);
    assert!(faces.len() > 4000, "{}", faces.len());
    assert_eq!(
        syntax(&MediaType::parse(&faces).unwrap_err()),
        (Reason::QuotedCharacter, Some(14))
    );
    let more = format!("{faces};");
    assert_eq!(more.chars().count(), 1025);
    assert_eq!(
        constraint(&MediaType::parse(&more).unwrap_err()),
        Constraint::MaxLength
    );
}

/// A text is counted in code points, whatever the octets of each: a character of one to four octets
/// and each maximal subpart of an ill-formed sequence, of one to three octets, are one. At each
/// limit, one under and one over, in a quoted value, where each unit but a letter is refused for its
/// form and the text is read as far as it.
#[test]
fn a_length_counts_code_points_and_not_octets() {
    let head = b"text/plain;a=\"";
    let units: [(&str, &[u8]); 7] = [
        ("one octet", b"a"),
        ("two octets", "\u{e9}".as_bytes()),
        ("three octets", "\u{20ac}".as_bytes()),
        ("four octets", "\u{1f600}".as_bytes()),
        ("a truncated lead, one subpart", &[0xE2, 0x82]),
        ("a continuation alone, one subpart", &[0xBF]),
        (
            "a surrogate's encoding, three subparts",
            &[0xED, 0xA0, 0x80],
        ),
    ];
    for limit in [1024usize, 8192] {
        let parser = MediaTypeParser::builder()
            .max_length(limit)
            .build()
            .unwrap();
        for (name, unit) in units {
            let width = if unit == [0xED, 0xA0, 0x80] { 3 } else { 1 };
            // The units that fit: the most whole ones that the limit holds.
            let fits = (limit - head.len()) / width;
            let text = |units: usize| [head.as_slice(), &unit.repeat(units)].concat();
            let (at, under, over) = (text(fits), text(fits - 1), text(fits + 1));
            let points = head.len() + fits * width;
            assert!(points <= limit && points + width > limit);
            let want = if unit == b"a" {
                (Reason::UnclosedQuote, Some(13))
            } else {
                (Reason::QuotedCharacter, Some(head.len()))
            };
            for fits in [&at, &under] {
                assert_eq!(
                    syntax(&parser.parse(fits).unwrap_err()),
                    want,
                    "{name}, {limit}"
                );
                assert!(!parser.is_valid(fits));
            }
            assert_eq!(
                constraint(&parser.parse(&over).unwrap_err()),
                Constraint::MaxLength,
                "{name}, {limit}"
            );
            // The least counts the same way.
            let least = MediaTypeParser::builder()
                .min_length(points)
                .max_length(limit)
                .build()
                .unwrap();
            assert_eq!(
                constraint(&least.parse(&under).unwrap_err()),
                Constraint::MinLength,
                "{name}, {limit}"
            );
            assert_eq!(
                syntax(&least.parse(&at).unwrap_err()),
                want,
                "{name}, {limit}"
            );
        }
    }
}

/// A parser at its upper bound reads the text of that length, and refuses one more.
#[test]
fn the_upper_bound_is_read_and_one_more_is_refused() {
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let text = media_type_of(8192);
    assert!(parser.parse(&text).is_ok() && parser.is_valid(&text));
    let more = media_type_of(8193);
    assert_eq!(
        constraint(&parser.parse(&more).unwrap_err()),
        Constraint::MaxLength
    );
    assert!(!parser.is_valid(&more));
    // The default, by comparison, refuses the first.
    assert!(!MediaType::is_valid(&text));
    // Between the two, a limit given is the one that holds.
    let middle = MediaTypeParser::builder().max_length(2000).build().unwrap();
    assert!(middle.is_valid(&media_type_of(2000)) && !middle.is_valid(&media_type_of(2001)));
    // A text of many parameters, each of a different name.
    let names: String = (0..1000).fold(String::new(), |mut all, n| {
        write!(all, ";p{n:03}=v").unwrap();
        all
    });
    let distinct = format!("a/b{names}");
    let value = parser.parse(&distinct).unwrap();
    assert_eq!(value.parameters().len(), 1000);
}

/// A `min_length` admits a text of that length and refuses one of fewer octets.
#[test]
fn a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read() {
    let parser = MediaTypeParser::builder().min_length(10).build().unwrap();
    assert!(parser.parse("text/plain").is_ok() && parser.is_valid("text/plain"));
    assert!(parser.parse("text/plain;").is_ok());
    for short in ["text/pla", "a/b", "", "text/plai"] {
        assert_eq!(
            constraint(&parser.parse(short).unwrap_err()),
            Constraint::MinLength
        );
        assert!(!parser.is_valid(short));
    }
    // A character is one code point, of however many octets: ten of two are refused for what they
    // are, and five, which are ten octets, are short.
    let accents = "\u{e9}".repeat(10);
    assert_eq!(
        syntax(&parser.parse(&accents).unwrap_err()),
        (Reason::NoSlash, None)
    );
    assert_eq!(
        constraint(&parser.parse(&accents[..10]).unwrap_err()),
        Constraint::MinLength
    );
    let short = MediaTypeParser::builder().min_length(3).build().unwrap();
    assert_eq!(
        constraint(&short.parse("\u{e9}\u{e9}").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        syntax(&short.parse("\u{e9}\u{e9}\u{e9}").unwrap_err()),
        (Reason::NoSlash, None)
    );
}

/// The length is refused whatever else is wrong, so a text that is no media type at all is refused
/// for its length first, and the first of `min_length` and `max_length` that is broken is named.
#[test]
fn the_length_is_refused_whatever_else_is_wrong() {
    let long = "*".repeat(1025);
    assert_eq!(
        constraint(&MediaType::parse(&long).unwrap_err()),
        Constraint::MaxLength
    );
    let parser = MediaTypeParser::builder()
        .min_length(5)
        .max_length(8)
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(
        constraint(&parser.parse("*").unwrap_err()),
        Constraint::MinLength
    );
    assert_eq!(
        constraint(&parser.parse(&"\u{e9}".repeat(9)).unwrap_err()),
        Constraint::MaxLength
    );
    assert_eq!(
        syntax(&parser.parse(&"\u{e9}".repeat(5)).unwrap_err()),
        (Reason::NoSlash, None)
    );
    // Within the length, the syntax comes before the options on the media type.
    assert_eq!(
        syntax(&parser.parse("text;a").unwrap_err()),
        (Reason::NoSlash, None)
    );
    assert_eq!(
        constraint(&parser.parse("text/pl").unwrap_err()),
        Constraint::Types
    );
}

/// A range of a larger text is held to its own length and not the larger one's.
#[test]
fn a_range_is_held_to_its_own_length() {
    let larger = format!("{}{}", "x".repeat(2000), media_type_of(1024));
    let range = &larger.as_bytes()[2000..];
    assert!(MediaType::parse(range).is_ok());
    let range = &larger.as_bytes()[1999..];
    assert_eq!(
        constraint(&MediaType::parse(range).unwrap_err()),
        Constraint::MaxLength
    );
    // An index counts from the range's start.
    let range = &b"zzzzz\xFFtext/plain"[5..];
    assert_eq!(
        syntax(&MediaType::parse(range).unwrap_err()),
        (Reason::TypeCharacter, Some(0))
    );
    let range = &b"zzzzztext/pl ain"[5..];
    assert_eq!(
        syntax(&MediaType::parse(range).unwrap_err()),
        (Reason::Separator, Some(8))
    );
}

/// A text of 1 GiB is refused for its size alone: it is made of zeros that no read touches, and
/// the refusal is the one a 1,025 octet text gets.
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let text = vec![0u8; 1 << 30];
    let error = MediaType::parse(&text).unwrap_err();
    assert_eq!(constraint(&error), Constraint::MaxLength);
    assert!(!MediaType::is_valid(&text));
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    assert_eq!(
        constraint(&parser.parse(&text).unwrap_err()),
        Constraint::MaxLength
    );
}
