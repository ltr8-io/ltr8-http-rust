//! Octets that are no UTF-8, asked of every entry point that takes bytes: each with the fault as
//! the last octet, alone in an array, and as a range of a larger one.

use ltr8_http::{MediaType, MediaTypeFormat, MediaTypeParserError, Reason, is_media_type_name};

/// An octet or a run that is no UTF-8: a lead that nothing continues, a continuation that nothing
/// leads, an octet no UTF-8 has, and a surrogate's encoding.
const BAD: [&[u8]; 9] = [
    b"\x80",
    b"\xBF",
    b"\xC0",
    b"\xC3",
    b"\xE2\x82",
    b"\xF0\x9F\x98",
    b"\xF5",
    b"\xFF",
    b"\xED\xA0\x80",
];

/// Texts that are refused at the first octet of the bad run, by place.
fn places(bad: &[u8]) -> Vec<(Vec<u8>, Reason, usize)> {
    let make =
        |before: &[u8], after: &[u8], reason, index| ([before, bad, after].concat(), reason, index);
    vec![
        make(b"a", b"/b", Reason::TypeCharacter, 1),
        make(b"a/b", b"", Reason::SubtypeCharacter, 3),
        make(b"a/b;c", b"=d", Reason::ParameterName, 5),
        make(b"a/b;c=", b"", Reason::NoValue, 6),
        make(b"a/b;c=d", b"", Reason::Separator, 7),
        make(b"a/b;c=\"", b"\"", Reason::QuotedCharacter, 7),
        make(b"a/b;c=\"", b"", Reason::QuotedCharacter, 7),
    ]
}

fn every_read(text: &[u8]) -> Vec<Result<MediaType, MediaTypeParserError>> {
    let wide = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let mut larger = b"\xFF\xBF;".to_vec();
    larger.extend(text);
    larger.extend(b"\x80/");
    vec![
        MediaTypeFormat::STANDARD.read(text),
        MediaTypeFormat::STANDARD.read(&text.to_vec()),
        MediaTypeFormat::STANDARD.read(text),
        wide.read(text),
        MediaTypeFormat::STANDARD.read(&larger[3..3 + text.len()]),
        wide.read(&larger[3..3 + text.len()]),
    ]
}

fn assert_refused(
    answer: Result<MediaType, MediaTypeParserError>,
    wanted: (Reason, Option<usize>),
) {
    match answer {
        Err(MediaTypeParserError::Syntax { reason, index, .. }) => {
            assert_eq!((reason, index), wanted)
        }
        other => panic!("{other:?}, expected {wanted:?}"),
    }
}

#[test]
fn octets_that_are_no_utf8_are_refused_by_every_entry_point_where_they_stand() {
    for bad in BAD {
        for answer in every_read(bad) {
            assert_refused(answer, (Reason::NoSlash, None));
        }
        for (text, reason, index) in places(bad) {
            for answer in every_read(&text) {
                assert_refused(answer, (reason, Some(index)));
            }
            assert!(!MediaTypeFormat::STANDARD.is_valid(&text));
            assert!(!MediaTypeFormat::STANDARD.is_valid(&text));
        }
    }
}

/// The bad octets alone, and at the end of a name of 127 characters, which counts code points.
#[test]
fn bad_octets_alone_and_at_the_end_of_a_name_of_127_characters() {
    for bad in BAD {
        assert!(!is_media_type_name(bad));
        assert!(!is_media_type_name(&[b"a".as_slice(), bad].concat()));
        for answer in every_read(&[bad, b"/b"].concat()) {
            assert_refused(answer, (Reason::TypeCharacter, Some(0)));
        }
        // 127 letters and the run are 128 code points or more, each maximal subpart of the run
        // one, so the name is refused for its length. 126 letters and a run of one subpart are 127
        // and are refused for the run's first octet; a surrogate's encoding is three subparts.
        let subparts = if bad == b"\xED\xA0\x80" { 3 } else { 1 };
        let text = [vec![b'a'; 127].as_slice(), bad, b"/b"].concat();
        for answer in every_read(&text) {
            assert_refused(answer, (Reason::TypeLength, Some(0)));
        }
        let text = [vec![b'a'; 126].as_slice(), bad, b"/b"].concat();
        let wanted = if subparts == 1 {
            (Reason::TypeCharacter, Some(126))
        } else {
            (Reason::TypeLength, Some(0))
        };
        for answer in every_read(&text) {
            assert_refused(answer, wanted);
        }
    }
}
