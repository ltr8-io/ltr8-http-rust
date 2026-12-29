//! What a media type is: its parts, its equality, its canonical text and how it is written.

use std::collections::HashSet;
use std::fmt::Write;

use ltr8_http::{MediaType, MediaTypeFormat};

fn read(text: &str) -> MediaType {
    MediaTypeFormat::STANDARD.read(text).unwrap()
}

#[test]
fn a_media_type_is_made_of_its_parts_in_lower_case() {
    let m = read("Application/VND.Api+JSON ; Zed=\"A b\\\"c\" ;a=B;Charset=\"UTF-8\"");
    assert_eq!(m.type_(), "application");
    assert_eq!(m.subtype(), "vnd.api+json");
    assert_eq!(m.suffix(), Some("json"));
    let parameters: Vec<_> = m.parameters().collect();
    assert_eq!(
        parameters,
        [("a", "B"), ("charset", "utf-8"), ("zed", "A b\"c")]
    );
    assert_eq!(m.parameters().len(), 3);
    assert_eq!(m.parameters().next_back(), Some(("zed", "A b\"c")));
    assert_eq!(m.parameter("ZED"), Some("A b\"c"));
    assert_eq!(m.parameter("Charset"), Some("utf-8"));
    assert_eq!(m.parameter("b"), None);
    assert_eq!(m.parameter(""), None);
    assert_eq!(
        m.to_string(),
        "application/vnd.api+json;a=B;charset=utf-8;zed=\"A b\\\"c\""
    );
}

#[test]
fn the_suffix_is_the_text_after_the_last_plus() {
    assert_eq!(read("a/b").suffix(), None);
    assert_eq!(read("a/b+").suffix(), Some(""));
    assert_eq!(read("a/b+c+d").suffix(), Some("d"));
    assert_eq!(read("a/b++c").suffix(), Some("c"));
}

/// Only `charset` is folded: a value of another parameter keeps its case, and a quoted one too.
#[test]
fn only_the_charset_value_is_folded() {
    assert_eq!(
        read("a/b;charset=UTF-8").parameter("charset"),
        Some("utf-8")
    );
    assert_eq!(
        read("a/b;CHARSET=\"UTF-8\"").parameter("charset"),
        Some("utf-8")
    );
    assert_eq!(
        read("a/b;charsets=UTF-8").parameter("charsets"),
        Some("UTF-8")
    );
    assert_eq!(read("a/b;boundary=AbC").parameter("boundary"), Some("AbC"));
    assert_eq!(read("a/b;charset=\"\\U\"").parameter("charset"), Some("u"));
}

/// The parameter is found by a search of the ordered names, as a scan finds it, for many.
#[test]
fn a_parameter_is_found_among_many() {
    let names: Vec<String> = (0..90).map(|n| format!("P{}x{n}", n % 7)).collect();
    let mut text = String::from("a/b");
    for (n, name) in names.iter().enumerate() {
        write!(text, ";{name}=v{n}").unwrap();
    }
    let m = read(&text);
    for (n, name) in names.iter().enumerate() {
        let want = format!("v{n}");
        assert_eq!(m.parameter(name), Some(want.as_str()));
        assert_eq!(m.parameter(&name.to_lowercase()), Some(want.as_str()));
        assert_eq!(
            m.parameters()
                .find(|(k, _)| *k == name.to_lowercase())
                .map(|(_, v)| v),
            Some(want.as_str())
        );
        assert_eq!(m.parameter(&format!("{name}z")), None);
    }
    let sorted: Vec<_> = m.parameters().map(|(k, _)| k).collect();
    let mut again = sorted.clone();
    again.sort_unstable();
    assert_eq!(sorted, again);
    assert_eq!(m.parameter("p"), None);
}

/// Parameters are ordered by their lower case: `_` is below `a`, though above `A`.
#[test]
fn the_parameters_are_ordered_by_their_lower_case() {
    let m = read("a/b;a=1;_=2;B=3;A1=4");
    let names: Vec<_> = m.parameters().map(|(k, _)| k).collect();
    assert_eq!(names, ["_", "a", "a1", "b"]);
}

#[test]
fn two_media_types_are_equal_where_their_parts_are() {
    let one = read("Text/Plain; Charset=UTF-8");
    let two = read("text/plain;charset=\"utf-8\"");
    assert_eq!(one, two);
    let hashed: HashSet<MediaType> = [one.clone(), two.clone()].into_iter().collect();
    assert_eq!(hashed.len(), 1);
    for other in [
        "text/plain",
        "text/plain;charset=utf-16",
        "text/plain;charset=utf-8;a=b",
        "text/html;charset=utf-8",
        "image/plain;charset=utf-8",
        "text/plain;a=b",
        "text/plain;a=B",
    ] {
        assert_ne!(one, read(other), "{other}");
    }
    // Where a value is case-sensitive it tells two apart, and the order of parameters does not.
    assert_ne!(read("a/b;c=D"), read("a/b;c=d"));
    assert_eq!(read("a/b;c=d;e=f"), read("a/b;e=f;c=d"));
    // Where each parameter's text runs into the next, two are still two.
    assert_ne!(read("a/b;c=de"), read("a/b;cd=e"));
    assert_ne!(read("a/bc"), read("a/b;c=\"\""));
    assert_eq!(read("a/b;"), read("a/b"));
    assert_eq!(read("a/b; ;;"), read("a/b"));
}

/// The canonical text: a token where it is one, a quoted string where it is not, and `"` and `\`
/// escaped, and it reads back as the same.
#[test]
fn the_canonical_text_quotes_what_is_no_token() {
    let cases = [
        ("a/b;c=d", "a/b;c=d"),
        ("a/b;c=\"d\"", "a/b;c=d"),
        ("a/b;c=\"\"", "a/b;c=\"\""),
        ("a/b;c=\"d e\"", "a/b;c=\"d e\""),
        ("a/b;c=\"d;e\"", "a/b;c=\"d;e\""),
        ("a/b;c=\"d\\\"e\"", "a/b;c=\"d\\\"e\""),
        ("a/b;c=\"d\\\\e\"", "a/b;c=\"d\\\\e\""),
        ("a/b;c=\"\\d\"", "a/b;c=d"),
        ("a/b;c=\"{}\"", "a/b;c=\"{}\""),
        ("a/b;c=\"\t\"", "a/b;c=\"\t\""),
        ("a/b;c=\"a/b\"", "a/b;c=\"a/b\""),
        ("A/B ; Z=1 ; Y=2", "a/b;y=2;z=1"),
        ("a/b;", "a/b"),
    ];
    for (text, written) in cases {
        let m = read(text);
        assert_eq!(m.to_string(), written, "{text}");
        assert_eq!(read(written), m, "{text}");
        assert_eq!(read(written).to_string(), written, "{text}");
        assert!(written.len() <= text.len(), "{text}");
    }
}

/// `Display` pads as a `String` does, and `Debug` shows the parts.
#[test]
fn a_media_type_pads_as_a_string_does_and_debug_shows_its_parts() {
    let m = read("a/b;c=d");
    assert_eq!(format!("{m}"), "a/b;c=d");
    assert_eq!(format!("[{m:>10}]"), "[   a/b;c=d]");
    assert_eq!(format!("[{m:<10}]"), "[a/b;c=d   ]");
    assert_eq!(format!("[{m:^9}]"), "[ a/b;c=d ]");
    assert_eq!(format!("[{m:*>9.5}]"), "[****a/b;c]");
    assert_eq!(
        format!("{m:?}"),
        "MediaType { type: \"a\", subtype: \"b\", parameters: {\"c\": \"d\"} }"
    );
    assert_eq!(
        format!("{:?}", read("a/b")),
        "MediaType { type: \"a\", subtype: \"b\", parameters: {} }"
    );
}

#[test]
fn a_repeat_is_found_however_far_and_in_any_order() {
    let names: Vec<String> = (0..100).map(|n| format!("p{n:02}")).collect();
    for reversed in [false, true] {
        let mut names = names.clone();
        if reversed {
            names.reverse();
        }
        let text = names
            .iter()
            .fold(String::from("a/b"), |t, n| t + ";" + n + "=v");
        for name in &names {
            let again = format!("{text};{}=w", name.to_uppercase());
            let error = format!("{:?}", MediaTypeFormat::STANDARD.read(&again).unwrap_err());
            assert_eq!(
                error,
                format!(
                    "Syntax {{ reason: DuplicateParameter, index: Some({}) }}",
                    text.len() + 1
                )
            );
        }
    }
}

/// A precision cuts the written text, as it does a `String`, and a width pads it.
#[test]
fn a_precision_cuts_the_written_text_and_a_width_pads_it() {
    assert_eq!(format!("{:.5}", read("a/b;c=d")), "a/b;c");
    assert_eq!(format!("{:9}|", read("a/b")), "a/b      |");
    assert_eq!(format!("{:>9.5}|", read("a/b;c=d")), "    a/b;c|");
}
