//! The format's reads and writes: each agrees with the others, a range is a slice, octets are read
//! as a text is, a write goes back to what was read, a refused write writes nothing, and a caller
//! makes its own error at the call.

mod random;

use ltr8_http::{Constraint, MediaType, MediaTypeFormat, MediaTypeParserError, Reason};
use random::Random;

/// Names, spaces, values and pieces that break a media type.
const NAMES: [&str; 10] = [
    "text", "Text", "a", "A", "plain", "ld+json", "x.y", "*", "json", "q",
];
const SPACES: [&str; 4] = ["", " ", "\t", " \t "];
const VALUES: [&str; 8] = [
    "b",
    "UTF-8",
    "\"\"",
    "\"a b\"",
    "\"a\\\"b\"",
    "\"\u{e9}\"",
    "x y",
    "\"\\",
];
const BREAKS: [&str; 10] = [
    "/",
    ";",
    "=",
    "\"",
    ",",
    " ",
    "\u{e9}",
    "\u{1f600}",
    "\\",
    "a",
];

/// A text that is a media type more often than not, and then broken at a place, a time in four.
fn text(random: &mut Random, most: usize) -> Vec<u8> {
    let mut text = String::new();
    text.push_str(random.one_of(&NAMES));
    text.push('/');
    text.push_str(random.one_of(&NAMES));
    for _ in 0..random.below(most / 2 + 1) {
        text.push_str(random.one_of(&SPACES));
        text.push(';');
        text.push_str(random.one_of(&SPACES));
        if random.below(6) != 0 {
            text.push_str(random.one_of(&NAMES));
            text.push('=');
            text.push_str(random.one_of(&VALUES));
        }
    }
    let mut text = text.into_bytes();
    if random.below(4) == 0 {
        let at = random.below(text.len() + 1);
        let piece = random.one_of(&BREAKS).as_bytes();
        text.splice(at..at, piece.iter().copied());
    }
    if random.below(16) == 0 {
        let at = random.below(text.len() + 1);
        text.insert(at, random.one_of(&[0x80, 0xFF, 0xC3, 0x00, 0x7F]));
    }
    if random.below(16) == 0 {
        text.truncate(random.below(text.len() + 1));
    }
    text
}

fn formats() -> [MediaTypeFormat<'static>; 5] {
    let b = MediaTypeFormat::builder;
    [
        MediaTypeFormat::STANDARD,
        b().min_length(8).max_length(20).build().unwrap(),
        b().refuse_parameters(true).build().unwrap(),
        b().types(&["text", "A"]).build().unwrap(),
        b().suffixes(&["json", "plain"])
            .max_length(8192)
            .build()
            .unwrap(),
    ]
}

/// Every read of a text, of its octets and of a slice of a larger text answers alike, and the reads
/// of one format agree: the read, the text as given, the parts, each quiet form and the check.
#[test]
fn every_read_of_a_text_octets_and_a_slice_answers_alike() {
    let mut random = Random(0x004D_4544_4941);
    let (mut read, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let text = text(&mut random, 8);
        let larger = [b"x/y;".as_slice(), &text, b";\"\\"].concat();
        let slice = &larger[4..4 + text.len()];
        for format in formats() {
            let answer = format.read(&text);
            assert_eq!(format.read(slice), answer);
            if let Ok(given) = std::str::from_utf8(&text) {
                assert_eq!(format.read(given), answer);
                assert_eq!(format.read(&given.to_owned()), answer);
            }
            assert_eq!(format.try_read(&text), answer.clone().ok());
            assert_eq!(format.is_valid(&text), answer.is_ok());
            let given = format.read_str(&text);
            let parts = format.read_value(&text, |given, slash, end| (given, slash, end));
            match &answer {
                Ok(media_type) => {
                    read += 1;
                    assert_eq!(given.map(str::as_bytes), Ok(text.as_slice()));
                    let (given, slash, end) = parts.unwrap();
                    assert!(core::ptr::eq(given.as_bytes(), text.as_slice()));
                    assert!(given[..slash].eq_ignore_ascii_case(media_type.type_()));
                    assert!(given[slash + 1..end].eq_ignore_ascii_case(media_type.subtype()));
                    assert_eq!(
                        format.try_read_value(&text, |_, slash, end| (slash, end)),
                        Some((slash, end))
                    );
                    assert_eq!(format.try_read_str(&text), Some(given));
                }
                Err(error) => {
                    refused += 1;
                    assert_eq!(given.as_ref().err(), Some(error));
                    assert_eq!(parts.as_ref().err(), Some(error));
                    assert_eq!(format.try_read_str(&text), None);
                    let mut called = false;
                    assert_eq!(format.try_read_value(&text, |_, _, _| called = true), None);
                    assert!(!called, "the value function is called for a text refused");
                }
            }
        }
    }
    assert!(read > 10_000 && refused > 20_000, "{read} {refused}");
}

/// The text as given is the caller's own, borrowed and not copied.
#[test]
fn the_text_as_given_is_the_callers_own() {
    let text = String::from("Text/HTML ; Charset=\"UTF-8\"");
    let given = MediaTypeFormat::STANDARD.read_str(&text).unwrap();
    assert!(core::ptr::eq(given, text.as_str()));
    let octets = text.clone().into_bytes();
    let given = MediaTypeFormat::STANDARD.try_read_str(&octets).unwrap();
    assert!(core::ptr::eq(given.as_bytes(), octets.as_slice()));
    // A text the options refuse is refused as `read` refuses it.
    let image = MediaTypeFormat::builder()
        .types(&["image"])
        .build()
        .unwrap();
    assert_eq!(image.read_str(&text), Err(image.read(&text).unwrap_err()));
}

/// The value function is called once, after the whole text is judged, with where the parts stand,
/// and never for a text refused.
#[test]
fn the_value_function_is_handed_the_parts_once() {
    let format = MediaTypeFormat::builder().types(&["text"]).build().unwrap();
    let mut calls = 0;
    let answer = format.read_value("Text/HTML;a=b", |given, slash, end| {
        calls += 1;
        (given.to_owned(), slash, end)
    });
    assert_eq!(answer, Ok(("Text/HTML;a=b".to_owned(), 4, 9)));
    assert_eq!(calls, 1);
    for refused in ["image/png", "text/html;a", "text/html;a=b;A=c"] {
        let answer = format.read_value(refused, |_, _, _| calls += 1);
        assert_eq!(answer, Err(format.read(refused).unwrap_err()), "{refused}");
    }
    assert_eq!(calls, 1);
    // The subtype ends at a `;`, a space, a tab or the end.
    let ends =
        |text: &str| MediaTypeFormat::STANDARD.read_value(text, |_, slash, end| (slash, end));
    assert_eq!(ends("a/b"), Ok((1, 3)));
    assert_eq!(ends("ab/cd ;e=f"), Ok((2, 5)));
    assert_eq!(ends("a/b\t;"), Ok((1, 3)));
    assert_eq!(ends("a/b;"), Ok((1, 3)));
}

/// A media type is written in its canonical text, into a text or into octets, after what the sink
/// holds, and reads back to the same media type.
#[test]
fn a_media_type_is_written_in_its_canonical_text_into_a_text_or_octets() {
    let media_type = MediaTypeFormat::STANDARD
        .read("Text/HTML ; Q=\"a\\\"b\"; charset=UTF-8;;")
        .unwrap();
    let mut text = String::from("[");
    let mut octets = b"[".to_vec();
    MediaTypeFormat::STANDARD
        .write(&mut text, &media_type)
        .unwrap();
    MediaTypeFormat::STANDARD
        .write(&mut octets, &media_type)
        .unwrap();
    assert_eq!(text, "[text/html;charset=utf-8;q=\"a\\\"b\"");
    assert_eq!(octets, text.as_bytes());
    assert_eq!(text[1..], media_type.to_string());
    assert_eq!(MediaTypeFormat::STANDARD.read(&text[1..]), Ok(media_type));
}

/// A write is held to the bounds and the options, and a refused one writes nothing.
#[test]
fn a_write_is_held_to_the_bounds_and_a_refused_one_writes_nothing() {
    let media_type = MediaTypeFormat::STANDARD
        .read("application/ld+json;  profile=x")
        .unwrap();
    let b = MediaTypeFormat::builder;
    let cases: [(MediaTypeFormat<'static>, Option<MediaTypeParserError>); 7] = [
        (MediaTypeFormat::STANDARD, None),
        (b().min_length(29).max_length(29).build().unwrap(), None),
        (
            b().max_length(28).build().unwrap(),
            Some(length(Constraint::MaxLength, 29, 28)),
        ),
        (
            b().min_length(30).build().unwrap(),
            Some(length(Constraint::MinLength, 29, 30)),
        ),
        (
            b().refuse_parameters(true).build().unwrap(),
            Some(parameter()),
        ),
        (
            b().refuse_parameters(true).max_length(28).build().unwrap(),
            Some(length(Constraint::MaxLength, 29, 28)),
        ),
        (
            b().suffixes(&["xml"]).build().unwrap(),
            Some(option(Constraint::Suffixes, 11, 19)),
        ),
    ];
    for (format, refusal) in cases {
        let mut text = String::from("before");
        let mut octets = b"before".to_vec();
        let answer = format.write(&mut text, &media_type);
        assert_eq!(format.write(&mut octets, &media_type), answer);
        assert_eq!(answer.err(), refusal, "{format:?}");
        assert_eq!(format.is_writable(&media_type), refusal.is_none());
        if refusal.is_some() {
            assert_eq!(
                (text.as_str(), octets.as_slice()),
                ("before", b"before".as_slice())
            );
        } else {
            assert_eq!(text, "beforeapplication/ld+json;profile=x");
        }
    }
}

fn length(constraint: Constraint, count: u64, bound: u64) -> MediaTypeParserError {
    match MediaTypeFormat::builder()
        .min_length(if constraint == Constraint::MinLength {
            bound
        } else {
            0
        })
        .max_length(if constraint == Constraint::MaxLength {
            bound
        } else {
            8192
        })
        .build()
        .unwrap()
        .read(&"a".repeat(usize::try_from(count).unwrap()))
    {
        Err(error) => error,
        Ok(_) => panic!("no refusal of a length"),
    }
}

/// The refusal of a write of a media type with a parameter under `refuse_parameters`, which is the
/// read's of the canonical text, here `application/ld+json;profile=x`, its first parameter at 20.
fn parameter() -> MediaTypeParserError {
    let error = MediaTypeFormat::builder()
        .refuse_parameters(true)
        .build()
        .unwrap()
        .read("application/ld+json;profile=x")
        .unwrap_err();
    assert!(matches!(
        error,
        MediaTypeParserError::Syntax {
            reason: Reason::Parameter,
            index: Some(20),
            ..
        }
    ));
    error
}

/// A write of a media type under `refuse_parameters` is refused exactly as the read of the
/// canonical text it would have appended: the reason, and the index of the first parameter in that
/// text, after the `;` that ends the subtype, whatever spelling the value was read from. The
/// options after it, and a length before it, keep their order.
#[test]
fn a_write_refused_for_a_parameter_is_refused_as_the_read_of_its_canonical_text() {
    let b = MediaTypeFormat::builder;
    let formats = [
        b().refuse_parameters(true).build().unwrap(),
        b().refuse_parameters(true)
            .max_length(8192)
            .build()
            .unwrap(),
        b().refuse_parameters(true).types(&["zz"]).build().unwrap(),
        b().refuse_parameters(true)
            .suffixes(&["json"])
            .build()
            .unwrap(),
        b().refuse_parameters(true).min_length(30).build().unwrap(),
    ];
    for (text, at) in [
        ("a/b;c=d", 4),
        ("a/b ; c=d", 4),
        ("A/B;\tc=d;e=f", 4),
        ("text/html; charset=UTF-8", 10),
        ("application/ld+json;  profile=\"x y\"", 20),
        ("x.y/a+b+json;;;q=\"\\\"\"", 13),
        (&format!("{}/{};z=1", "t".repeat(127), "s".repeat(127)), 256),
    ] {
        let media_type = MediaTypeFormat::builder()
            .max_length(8192)
            .build()
            .unwrap()
            .read(text)
            .unwrap();
        let canonical = media_type.to_string();
        for format in formats {
            let mut sink = String::from("<");
            let written = format.write(&mut sink, &media_type);
            assert_eq!(written, format.read(&canonical).map(|_| ()), "{text}");
            assert_eq!(sink, "<");
            assert!(!format.is_writable(&media_type));
            if format.min_length() == 0 {
                assert!(
                    matches!(
                        written,
                        Err(MediaTypeParserError::Syntax {
                            reason: Reason::Parameter,
                            index: Some(index),
                            ..
                        }) if index == at
                    ),
                    "{text}: {written:?}"
                );
            }
        }
    }
}

fn option(constraint: Constraint, slash: usize, subtype_end: usize) -> MediaTypeParserError {
    // A text of that type and subtype, with a parameter, refused by the option.
    let text = format!(
        "{}/{}+json;a=b",
        "a".repeat(slash),
        "b".repeat(subtype_end - slash - 6)
    );
    let b = MediaTypeFormat::builder;
    let format = match constraint {
        Constraint::Types => b().types(&["zz"]).build(),
        _ => b().suffixes(&["xml"]).build(),
    };
    format.unwrap().read(&text).unwrap_err()
}

/// The text as given is written where it is read, as it is, under every option, and refused with
/// the error its read gives, an index into the caller's text.
#[test]
fn the_text_as_given_is_written_where_it_is_read() {
    let mut random = Random(0x0057_5249_5445);
    for _ in 0..10_000 {
        let Ok(text) = String::from_utf8(text(&mut random, 8)) else {
            continue;
        };
        for format in formats() {
            let mut sink = String::from("<");
            let answer = format.write_str(&mut sink, &text);
            assert_eq!(answer, format.read_str(&text).map(|_| ()), "{text:?}");
            assert_eq!(format.is_writable_str(&text), answer.is_ok());
            if answer.is_ok() {
                assert_eq!(sink, format!("<{text}"));
            } else {
                assert_eq!(sink, "<");
            }
        }
    }
    let refused = MediaTypeFormat::STANDARD.write_str(&mut String::new(), "text/ html");
    assert_eq!(
        format!("{:?}", refused.unwrap_err()),
        "Syntax { reason: SubtypeLength, index: Some(5) }"
    );
}

/// A text is written by its parts where they stand where a read hands them, and is judged as a
/// read judges it; parts that a read would not hand are a fault of the caller's.
#[test]
fn a_text_is_written_by_its_parts_where_a_read_hands_them() {
    let format = MediaTypeFormat::builder().types(&["text"]).build().unwrap();
    let mut sink = String::new();
    format
        .write_parts(&mut sink, "Text/HTML; a=b", 4, 9)
        .unwrap();
    assert_eq!(sink, "Text/HTML; a=b");
    assert!(format.is_writable_parts("Text/HTML; a=b", 4, 9));
    // The parts of a text that is refused are where its read would hand them, and the refusal is
    // the read's.
    let refused = format.write_parts(&mut sink, "image/png", 5, 9);
    assert_eq!(refused, Err(format.read("image/png").unwrap_err()));
    let refused = format.write_parts(&mut sink, "text", 4, 4);
    assert!(matches!(
        refused,
        Err(MediaTypeParserError::Syntax {
            reason: Reason::NoSlash,
            index: None,
            ..
        })
    ));
    let refused = format.write_parts(&mut sink, &"t".repeat(1025), 1025, 1025);
    assert!(matches!(refused, Err(MediaTypeParserError::Length { .. })));
    assert_eq!(sink, "Text/HTML; a=b");
    // Parts that are not the text's are not writable.
    for (slash, end) in [(3, 9), (4, 8), (4, 14), (0, 0), (100, 100)] {
        assert!(!format.is_writable_parts("Text/HTML; a=b", slash, end));
    }
    let caught = std::panic::catch_unwind(|| {
        let _ = MediaTypeFormat::STANDARD.write_parts(&mut String::new(), "a/b", 2, 3);
    });
    assert!(caught.is_err(), "parts that are no parts of the text");
    assert_eq!(sink, "Text/HTML; a=b");
    // The length is judged before the parts, as the hub's `docs/surface.md` has a write by parts
    // judge them, "after the length is judged": a text over the bound is refused for its length
    // whatever parts it is given, and nothing panics.
    let short = MediaTypeFormat::builder().max_length(4).build().unwrap();
    let refused = short.write_parts(&mut sink, "abcdef/g", 0, 0);
    assert!(matches!(
        refused,
        Err(MediaTypeParserError::Length {
            constraint: Constraint::MaxLength,
            count: 8,
            bound: 4,
            ..
        })
    ));
    assert!(!short.is_writable_parts("abcdef/g", 0, 0));
    // A subtype ends where a read ends it, at `;`, a space or the end, and not at a `,`: a part
    // that ends at a `,` is no part of the text.
    let caught = std::panic::catch_unwind(|| {
        let _ = MediaTypeFormat::STANDARD.write_parts(&mut String::new(), "a/b,c", 1, 3);
    });
    assert!(caught.is_err(), "a subtype that ends at a comma");
    assert!(!MediaTypeFormat::STANDARD.is_writable_parts("a/b,c", 1, 3));
    assert_eq!(sink, "Text/HTML; a=b");
    // Every text a read reads, with the whitespace about its `;`, its quoting and its case, is
    // written by the parts the read hands as it is given, byte for byte.
    let widest = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let mut random = Random(0x0050_4152_5453);
    let mut written = 0;
    for _ in 0..30_000 {
        let text = text(&mut random, 8);
        let Ok((given, slash, end)) = widest.read_value(&text, |t, s, e| (t, s, e)) else {
            continue;
        };
        let mut appended = String::from("before");
        widest
            .write_parts(&mut appended, given, slash, end)
            .unwrap();
        assert_eq!(appended, format!("before{given}"), "{given:?}");
        written += 1;
    }
    assert!(written > 5_000, "{written} texts read");
}

/// What a format reads it writes, to a text its read gives back as an equal media type, but where
/// `min_length` judges the canonical text, which is never longer than the text read and may be
/// shorter; and what it would refuse to read it refuses to write, with the same error.
#[test]
fn what_a_format_reads_it_writes_but_where_min_length_judges_the_spelling() {
    let mut random = Random(0x0052_4F55_4E44);
    let (mut written, mut excepted) = (0, 0);
    for _ in 0..30_000 {
        let text = text(&mut random, 8);
        let Ok(media_type) = MediaTypeFormat::builder()
            .max_length(8192)
            .build()
            .unwrap()
            .read(&text)
        else {
            continue;
        };
        for format in formats() {
            let mut sink = String::new();
            match format.write(&mut sink, &media_type) {
                Ok(()) => {
                    written += 1;
                    assert_eq!(format.read(&sink), Ok(media_type.clone()), "{sink}");
                }
                Err(error) => {
                    // The canonical text is refused by the read as the write refused it, its index
                    // among the rest.
                    let canonical = media_type.to_string();
                    assert_eq!(format.read(&canonical), Err(error), "{canonical}");
                    if format.is_valid(&text) {
                        assert!(matches!(
                            error,
                            MediaTypeParserError::Length {
                                constraint: Constraint::MinLength,
                                ..
                            }
                        ));
                        excepted += 1;
                    }
                }
            }
        }
    }
    assert!(written > 5_000 && excepted > 50, "{written} {excepted}");
    // `a/b ; c=d`, read under a `min_length` of 9, writes `a/b;c=d`, of 7.
    let at_least = MediaTypeFormat::builder().min_length(9).build().unwrap();
    let media_type = at_least.read("a/b ; c=d").unwrap();
    assert!(!at_least.is_writable(&media_type));
    assert!(at_least.is_writable_str("a/b ; c=d"));
}

/// A caller makes its own error from the library's at the call, where it holds the very text it
/// gave and the format, and the library's error holds none of either.
#[test]
fn a_caller_makes_its_own_error_holding_its_own_text() {
    #[derive(Debug)]
    struct Mine<'t> {
        text: &'t str,
        types: Option<&'static [&'static str]>,
        error: MediaTypeParserError,
    }
    static IMAGES: MediaTypeFormat = match MediaTypeFormat::builder().types(&["image"]).build() {
        Ok(format) => format,
        Err(_) => panic!("no format"),
    };
    let read = |text: &'static str| {
        IMAGES.read(text).map_err(|error| Mine {
            text,
            types: IMAGES.types(),
            error,
        })
    };
    let text: &'static str = "Text/HTML";
    let mine = read(text).unwrap_err();
    assert!(core::ptr::eq(mine.text, text));
    assert_eq!(mine.types, Some(["image"].as_slice()));
    let MediaTypeParserError::Constraint {
        constraint: Constraint::Types,
        slash,
        subtype_end,
        ..
    } = mine.error
    else {
        panic!("{:?}", mine.error);
    };
    // The caller names the type it does not take from its own text and the places.
    assert_eq!(
        (&text[..slash], &text[slash + 1..subtype_end]),
        ("Text", "HTML")
    );
    // The caller's function is called for a text refused, and never for one read.
    let mut called = 0;
    let _ = IMAGES.read("image/png").map_err(|_| called += 1);
    let _ = IMAGES.read(text).map_err(|_| called += 1);
    assert_eq!(called, 1);
}

/// A format holds nothing of what it read: one format read from many threads at once answers each
/// as it answers alone, and is the same value after.
#[test]
fn a_format_is_shared_between_threads_and_does_not_change() {
    static WIDE: MediaTypeFormat = match MediaTypeFormat::builder()
        .max_length(8192)
        .suffixes(&["json"])
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no format"),
    };
    let before = WIDE;
    std::thread::scope(|scope| {
        for seed in 0..4_u64 {
            scope.spawn(move || {
                let mut random = Random(seed);
                for _ in 0..2_000 {
                    let text = text(&mut random, 8);
                    assert_eq!(WIDE.read(&text), WIDE.read(text.as_slice()));
                    assert_eq!(WIDE.is_valid(&text), WIDE.try_read(&text).is_some());
                    if let Some(media_type) = WIDE.try_read(&text) {
                        let mut sink = Vec::new();
                        WIDE.write(&mut sink, &media_type).unwrap();
                        assert_eq!(WIDE.read(&sink), Ok(media_type));
                    }
                }
            });
        }
    });
    assert_eq!(WIDE, before);
}

/// `FromStr` is the read of `STANDARD`, and `Display` the canonical text held to no bound.
#[test]
fn from_str_is_the_standard_read_and_display_is_unbounded() {
    for text in ["Text/Plain; a=b", "a/b;c", "*/*", ""] {
        assert_eq!(
            text.parse::<MediaType>(),
            MediaTypeFormat::STANDARD.read(text)
        );
    }
    let long = MediaTypeFormat::builder()
        .max_length(8192)
        .build()
        .unwrap()
        .read(&format!("a/b;c={}", "d".repeat(2000)))
        .unwrap();
    assert_eq!(long.to_string().len(), 2006);
    assert!(!MediaTypeFormat::STANDARD.is_writable(&long));
}

/// A write of a text, and of its parts, answers as the read of the same slice: written whole where
/// it is read, and refused with the read's error where it is refused, an index counted in bytes
/// from the slice's start. The slice is cut from a larger text that holds a character beyond U+FFFF
/// before it, so an index of the larger text's would differ. Each sink, a `String` and a `Vec<u8>`
/// that hold text already, the second octets that are no UTF-8, keeps what it held, gains the text
/// alone where the write succeeds and nothing where it is refused; and each check answers true
/// exactly where its write succeeds.
#[test]
fn a_write_of_a_slice_answers_as_its_read_and_keeps_what_its_sink_held() {
    let widest = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let mut random = Random(0x0053_4C49_4345);
    let before = "\u{1F600}x/y;";
    let (mut written, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let Ok(text) = String::from_utf8(text(&mut random, 8)) else {
            continue;
        };
        let larger = format!("{before}{text};\"\\");
        let slice = &larger[before.len()..before.len() + text.len()];
        let parts = widest.read_value(slice, |_, slash, end| (slash, end)).ok();
        for format in formats() {
            let read = format.read(slice).map(|_| ());
            let mut sink = String::from("\u{1F600}<");
            let mut octets = b"\xFF\xC3<".to_vec();
            assert_eq!(format.write_str(&mut sink, slice), read, "{slice:?}");
            assert_eq!(format.write_str(&mut octets, slice), read);
            assert_eq!(format.is_writable_str(slice), read.is_ok());
            if let Some((slash, end)) = parts {
                assert_eq!(format.write_parts(&mut sink, slice, slash, end), read);
                assert_eq!(format.write_parts(&mut octets, slice, slash, end), read);
                assert_eq!(format.is_writable_parts(slice, slash, end), read.is_ok());
            }
            let times = if parts.is_some() { 2 } else { 1 };
            if read.is_ok() {
                written += 1;
                assert_eq!(sink, format!("\u{1F600}<{}", slice.repeat(times)));
                assert_eq!(
                    octets,
                    [b"\xFF\xC3<", slice.repeat(times).as_bytes()].concat()
                );
            } else {
                refused += 1;
                assert_eq!(sink, "\u{1F600}<");
                assert_eq!(octets, b"\xFF\xC3<");
            }
        }
    }
    assert!(written > 10_000 && refused > 20_000, "{written} {refused}");
    // A fault after the character beyond U+FFFF is at its byte in the slice, and not in the
    // larger text: a quoted value that holds one is refused at its first octet, 7.
    let larger = format!("{before}a/b;c=\"\u{1F600}\"");
    let slice = &larger[before.len()..];
    let fault = MediaTypeFormat::STANDARD.read(slice).unwrap_err();
    assert!(matches!(
        fault,
        MediaTypeParserError::Syntax {
            reason: Reason::QuotedCharacter,
            index: Some(7),
            ..
        }
    ));
    let mut sink = String::from("<");
    assert_eq!(
        MediaTypeFormat::STANDARD.write_str(&mut sink, slice),
        Err(fault)
    );
    assert_eq!(
        MediaTypeFormat::STANDARD.write_parts(&mut sink, slice, 1, 3),
        Err(fault)
    );
    // Octets that are no UTF-8 before the slice change nothing of it either.
    let octets = [b"\xFF\xFE/".as_slice(), b"a/b;c=\"\xF0\x9F\x98\x80\""].concat();
    assert_eq!(MediaTypeFormat::STANDARD.read(&octets[3..]), Err(fault));
    assert_eq!(sink, "<");
}
