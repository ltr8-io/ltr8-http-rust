//! The field grammar of `ltr8_http::field`: each question of a whole text, of octets and of a slice
//! of a larger one, each refusal with its reason and its index, the quiet forms and the checks, and
//! the writer and its rule.

use std::borrow::Cow;

use ltr8_http::{FieldReason, FieldSyntaxError, field};

/// The text inside a larger one, as a slice: what stands about it would change the answer of a
/// read that strayed outside it, and an index counts from the slice's start.
fn inside<'a>(larger: &'a mut Vec<u8>, before: &str, text: &[u8], after: &str) -> &'a [u8] {
    larger.clear();
    larger.extend("\u{1F600}".as_bytes());
    larger.extend(before.as_bytes());
    let from = larger.len();
    larger.extend(text);
    larger.extend(after.as_bytes());
    &larger[from..from + text.len()]
}

fn refused(reason: FieldReason, index: usize) -> (FieldReason, usize) {
    (reason, index)
}

fn reason_of(error: FieldSyntaxError) -> (FieldReason, usize) {
    (error.reason, error.index)
}

/// A `tchar` is a letter or a digit of ASCII or one of fifteen symbols, and the whitespace of a
/// field a space or a tab, and nothing a host's classes take.
#[test]
fn a_tchar_and_the_whitespace_of_a_field_are_ascii_alone() {
    let tchars: Vec<char> = (0..=0x7F_u8)
        .map(char::from)
        .filter(|&c| field::is_tchar(c))
        .collect();
    let mut expected: Vec<char> = "!#$%&'*+-.^_`|~".chars().collect();
    expected.extend('0'..='9');
    expected.extend('A'..='Z');
    expected.extend('a'..='z');
    expected.sort_unstable();
    assert_eq!(tchars, expected);
    for c in [
        '\u{e9}',
        '\u{FF21}',
        '\u{0661}',
        '\u{1F600}',
        '\u{E0041}',
        '\u{10FFFF}',
    ] {
        assert!(!field::is_tchar(c), "{c:?}");
    }
    let whitespace: Vec<char> = (0..=0xFF_u8)
        .map(char::from)
        .filter(|&c| field::is_ows_char(c))
        .collect();
    assert_eq!(whitespace, ['\t', ' ']);
    for c in [
        '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{A0}', '\u{3000}', '\u{2028}',
    ] {
        assert!(!field::is_ows_char(c), "{c:?}");
    }
}

/// A token and a field name are one or more `tchar`, of a text, of octets and of a slice.
#[test]
fn a_token_and_a_field_name_are_read_of_a_text_octets_and_a_slice() {
    let mut larger = Vec::new();
    for (text, expected) in [
        (&b"max-age"[..], true),
        (b"a", true),
        (b"!#$%&'*+-.^_`|~09AZaz", true),
        (b"", false),
        (b"a b", false),
        (b"a:b", false),
        (b"a/b", false),
        (b"a\xC3\xA9", false),
        (b"a\xFF", false),
        (b"a\x00", false),
    ] {
        assert_eq!(field::is_token(text), expected, "{text:?}");
        assert_eq!(field::is_field_name(text), expected, "{text:?}");
        let slice = inside(&mut larger, "a", text, "a");
        assert_eq!(field::is_token(slice), expected, "{text:?}");
        if let Ok(text) = std::str::from_utf8(text) {
            assert_eq!(field::is_token(text), expected, "{text:?}");
            assert_eq!(field::is_field_name(&text.to_owned()), expected, "{text:?}");
        }
    }
}

/// The ends of a run of `tchar` or of whitespace count bytes, from the start of what is given.
#[test]
fn the_ends_of_a_run_count_bytes() {
    let cases: [(&str, [usize; 4]); 8] = [
        ("", [0, 0, 0, 0]),
        ("ab", [2, 0, 0, 2]),
        ("ab cd", [2, 3, 0, 5]),
        (" \tab\t ", [0, 6, 2, 4]),
        ("\u{1D400}ab", [0, 4, 0, 6]),
        ("ab\u{1D400}", [2, 6, 0, 6]),
        ("a=b", [1, 2, 0, 3]),
        ("  ", [0, 2, 2, 0]),
    ];
    let mut larger = Vec::new();
    for (text, [token_end, token_start, ows_end, ows_start]) in cases {
        assert_eq!(field::token_end(text), token_end, "{text:?}");
        assert_eq!(field::token_start(text), token_start, "{text:?}");
        assert_eq!(field::ows_end(text), ows_end, "{text:?}");
        assert_eq!(field::ows_start(text), ows_start, "{text:?}");
        let slice = inside(&mut larger, "a", text.as_bytes(), "a");
        assert_eq!(field::token_end(slice), token_end, "{text:?}");
        assert_eq!(field::token_start(slice), token_start, "{text:?}");
        let slice = inside(&mut larger, " ", text.as_bytes(), " ");
        assert_eq!(field::ows_end(slice), ows_end, "{text:?}");
        assert_eq!(field::ows_start(slice), ows_start, "{text:?}");
    }
}

/// A quoted string reads to the text it quotes, borrowed where it holds no `quoted-pair`, and its
/// reads agree.
#[test]
fn a_quoted_string_reads_to_the_text_it_quotes() {
    for (text, expected, borrowed) in [
        ("\"\"", "", true),
        ("\"a b\"", "a b", true),
        ("\"\ta\"", "\ta", true),
        ("\"a\\\"b\"", "a\"b", false),
        ("\"\\\\\"", "\\", false),
        ("\"\\a\\\t\"", "a\t", false),
        ("\"a,b;c=d\"", "a,b;c=d", true),
    ] {
        let read = field::read_quoted_string(text).unwrap();
        assert_eq!(read, expected, "{text:?}");
        assert_eq!(matches!(read, Cow::Borrowed(_)), borrowed, "{text:?}");
        assert_eq!(field::try_read_quoted_string(text), Some(read.clone()));
        assert!(field::is_quoted_string(text));
        assert_eq!(field::read_quoted_string(text.as_bytes()), Ok(read.clone()));
        let mut larger = Vec::new();
        let slice = inside(&mut larger, "\"", text.as_bytes(), "\"");
        assert_eq!(field::read_quoted_string(slice), Ok(read));
    }
}

/// Each refusal of a quoted string, with its index in bytes, the first fault from the left.
#[test]
fn a_quoted_string_is_refused_for_its_first_fault() {
    use FieldReason::{
        AfterClosingQuote, NoOpeningQuote, QuotedCharacter, QuotedPair, UnclosedQuote,
    };
    let mut larger = Vec::new();
    for (text, expected) in [
        (&b""[..], refused(NoOpeningQuote, 0)),
        (b"a\"", refused(NoOpeningQuote, 0)),
        (b" \"a\"", refused(NoOpeningQuote, 0)),
        (b"\"", refused(UnclosedQuote, 0)),
        (b"\"abc", refused(UnclosedQuote, 0)),
        (b"\"a\\", refused(QuotedPair, 2)),
        (b"\"a\\\x01\"", refused(QuotedPair, 2)),
        (b"\"a\\\xC3\xA9\"", refused(QuotedPair, 2)),
        (b"\"a\x7F\"", refused(QuotedCharacter, 2)),
        (b"\"ab\xC3\xA9\"", refused(QuotedCharacter, 3)),
        (b"\"a\xFF", refused(QuotedCharacter, 2)),
        (b"\"a\x00", refused(QuotedCharacter, 2)),
        (b"\"a\"b", refused(AfterClosingQuote, 3)),
        (b"\"a\" ", refused(AfterClosingQuote, 3)),
        (b"\"a\"\"", refused(AfterClosingQuote, 3)),
    ] {
        let error = field::read_quoted_string(text).unwrap_err();
        assert_eq!(reason_of(error), expected, "{text:?}");
        assert_eq!(field::try_read_quoted_string(text), None);
        assert!(!field::is_quoted_string(text));
        let slice = inside(&mut larger, "\"", text, "\"");
        assert_eq!(field::read_quoted_string(slice), Err(error));
    }
}

/// A field value is the text itself, and each refusal names its first fault from the left.
#[test]
fn a_field_value_is_the_text_itself_or_refused_for_its_first_fault() {
    use FieldReason::{BeyondAscii, Control, CrLfOrNul, LeadingWhitespace, TrailingWhitespace};
    for text in ["", "a", "text/html, a/b;q=0.5", "a \t b", "\"\\\"", "~!"] {
        assert_eq!(field::read_field_value(text), Ok(text));
        assert_eq!(field::try_read_field_value(text.as_bytes()), Some(text));
        assert!(field::is_field_value(text));
    }
    let mut larger = Vec::new();
    for (text, expected) in [
        (&b" a"[..], refused(LeadingWhitespace, 0)),
        (b"\t", refused(LeadingWhitespace, 0)),
        (b" \x00", refused(LeadingWhitespace, 0)),
        (b"a\rb", refused(CrLfOrNul, 1)),
        (b"a\n", refused(CrLfOrNul, 1)),
        (b"a\x00", refused(CrLfOrNul, 1)),
        (b"a\x01", refused(Control, 1)),
        (b"a\x7F", refused(Control, 1)),
        (b"a\x1F\x00", refused(Control, 1)),
        (b"a\xC2\x80", refused(BeyondAscii, 1)),
        (b"a\xC3\xA9 \x00", refused(BeyondAscii, 1)),
        (b"a\xC3\xA9\x80", refused(BeyondAscii, 1)),
        (b"a ", refused(TrailingWhitespace, 1)),
        (b"a b \t", refused(TrailingWhitespace, 3)),
    ] {
        let error = field::read_field_value(text).unwrap_err();
        assert_eq!(reason_of(error), expected, "{text:?}");
        assert_eq!(field::try_read_field_value(text), None);
        assert!(!field::is_field_value(text));
        let slice = inside(&mut larger, " ", text, " ");
        assert_eq!(field::read_field_value(slice), Err(error));
    }
}

/// A value is written as itself where it is a token and quoted otherwise, a `\` before each `"`
/// and `\` alone, into a text or octets; what is written quoted reads back to the value.
#[test]
fn a_value_is_written_as_a_token_or_quoted() {
    for (value, expected) in [
        ("utf-8", "utf-8"),
        ("", "\"\""),
        ("a b", "\"a b\""),
        ("a\"b", "\"a\\\"b\""),
        ("a\\b", "\"a\\\\b\""),
        ("\t", "\"\t\""),
        ("a,b", "\"a,b\""),
        ("a=b", "\"a=b\""),
    ] {
        let mut text = String::from("x");
        let mut octets = b"x".to_vec();
        field::write_token_or_quoted_string(&mut text, value).unwrap();
        field::write_token_or_quoted_string(&mut octets, value).unwrap();
        assert_eq!(text, format!("x{expected}"));
        assert_eq!(octets, text.as_bytes());
        assert!(field::is_writable_token_or_quoted_string(value));
        if expected.starts_with('"') {
            assert_eq!(field::read_quoted_string(expected).unwrap(), value);
        }
    }
}

/// A value that no quoted string can hold is refused at its first such character, in bytes, and
/// nothing is written.
#[test]
fn a_value_no_quoted_string_holds_is_refused_and_nothing_is_written() {
    for (value, index) in [
        ("\u{0}", 0),
        ("a\nb", 1),
        ("a\u{7F}", 1),
        ("\u{e9}", 0),
        ("ab \u{1F600}\u{0}", 3),
        ("a\u{85}", 1),
    ] {
        let mut text = String::from("x");
        let mut octets = b"x".to_vec();
        let error = field::write_token_or_quoted_string(&mut text, value).unwrap_err();
        assert_eq!(reason_of(error), (FieldReason::QuotedCharacter, index));
        assert_eq!(
            field::write_token_or_quoted_string(&mut octets, value),
            Err(error)
        );
        assert_eq!((text.as_str(), octets.as_slice()), ("x", &b"x"[..]));
        assert!(!field::is_writable_token_or_quoted_string(value));
    }
}

/// The elements of a list, as RFC 9110 section 5.6.1 has a recipient read it, by the README's
/// examples.
#[test]
fn a_list_is_split_into_its_elements() {
    let cases: [(&str, &[(usize, usize)]); 15] = [
        ("", &[]),
        (",", &[]),
        (", ,", &[]),
        ("a,,b", &[(0, 1), (3, 4)]),
        ("a , b", &[(0, 1), (4, 5)]),
        (" a", &[(0, 2)]),
        ("a ", &[(0, 2)]),
        (" \t ", &[(0, 3)]),
        (" ,a", &[(2, 3)]),
        ("a, \"b, c", &[(0, 1), (3, 8)]),
        ("a;q=\"x,y\", b", &[(0, 9), (11, 12)]),
        ("te\"xt, a/b", &[(0, 10)]),
        ("\"abc\\\", \"x\"", &[(0, 11)]),
        // A `\` outside a quoted string escapes nothing, and the `"` after it opens one.
        ("a\\\"b, c", &[(0, 7)]),
        ("\u{1F600}, a", &[(0, 4), (6, 7)]),
    ];
    for (text, expected) in cases {
        let elements: Vec<(usize, usize)> = field::list_elements(text)
            .map(|range| (range.start, range.end))
            .collect();
        assert_eq!(elements, expected, "{text:?}");
        let mut larger = Vec::new();
        let slice = inside(&mut larger, "a,", text.as_bytes(), ",a");
        let elements: Vec<(usize, usize)> = field::list_elements(slice)
            .map(|range| (range.start, range.end))
            .collect();
        assert_eq!(elements, expected, "{text:?}");
    }
    // Once done, it stays done, and a copy walks from where it was.
    let mut elements = field::list_elements("a, b");
    assert_eq!(elements.next(), Some(0..1));
    let copy = elements.clone();
    assert_eq!(elements.next(), Some(3..4));
    assert_eq!(elements.next(), None);
    assert_eq!(elements.next(), None);
    assert_eq!(
        copy.map(|at| (at.start, at.end)).collect::<Vec<_>>(),
        [(3, 4)]
    );
}

/// Each element of a list holds no comma outside a quoted string, is never empty, and is read by
/// the element's own reader: a caller splits `Accept` and reads each range alone.
#[test]
fn a_caller_splits_a_list_and_reads_each_element() {
    let text = "text/html;level=\"a,b\", ,application/xml;q=0.9";
    let weights: Vec<u16> = field::list_elements(text)
        .map(|at| {
            ltr8_http::AcceptFormat::STANDARD
                .read_media_range(&text[at])
                .unwrap()
                .weight()
        })
        .collect();
    assert_eq!(weights, [1000, 900]);
}

/// An index counts bytes from the start of what is given, after a character beyond U+FFFF and
/// after octets that are no UTF-8 alike: the octets of each are counted, one at a time, as they
/// stand. A value written into octets that hold what is no UTF-8 keeps them.
#[test]
fn an_index_counts_bytes_after_a_character_beyond_the_bmp_and_octets_that_are_no_utf8() {
    let pair = "\u{1F600}".as_bytes();
    for (before, width) in [
        (pair, 4),
        (b"\xFF\xFE".as_slice(), 2),
        (b"\xF0\x9F".as_slice(), 2),
    ] {
        let elements: Vec<(usize, usize)> = field::list_elements(&[before, b", a ,b"].concat())
            .map(|range| (range.start, range.end))
            .collect();
        assert_eq!(
            elements,
            [(0, width), (width + 2, width + 3), (width + 5, width + 6)]
        );
        assert_eq!(field::token_start(&[before, b"ab"].concat()), width);
        assert_eq!(field::ows_start(&[before, b" \t"].concat()), width);
        assert_eq!(field::token_end(&[b"ab", before].concat()), 2);
        let quoted = [b"\"a\\\"", before, b"\""].concat();
        let refused = field::read_quoted_string(&quoted);
        assert_eq!(
            refused.map(|_| ()).map_err(reason_of),
            Err((FieldReason::QuotedCharacter, 4))
        );
        let value = [b"a\t", before].concat();
        let refused = field::read_field_value(&value);
        assert_eq!(
            refused.map(|_| ()).map_err(reason_of),
            Err((FieldReason::BeyondAscii, 2))
        );
    }
    let mut octets = b"\xFF\xC3".to_vec();
    field::write_token_or_quoted_string(&mut octets, "a b").unwrap();
    assert_eq!(octets, b"\xFF\xC3\"a b\"");
    assert!(field::write_token_or_quoted_string(&mut octets, "a\u{1F600}").is_err());
    assert_eq!(octets, b"\xFF\xC3\"a b\"");
}
