//! The tables of the grammar, each held by an input for every row: every octet in every place that
//! a character stands, against a list of the characters that the RFCs allow there, written out in
//! full and not as the code writes it.

use ltr8_http::{MediaTypeFormat, MediaTypeParserError, Reason, is_media_type_name};

const DIGITS: &str = "0123456789";
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// RFC 6838 section 4.2: `restricted-name-first = ALPHA / DIGIT`.
fn name_first(octet: u8) -> bool {
    format!("{LETTERS}{DIGITS}").as_bytes().contains(&octet)
}

/// RFC 6838 section 4.2: `restricted-name-chars`.
fn name_char(octet: u8) -> bool {
    format!("{LETTERS}{DIGITS}!#$&-^_.+")
        .as_bytes()
        .contains(&octet)
}

/// RFC 9110 section 5.6.2: `tchar`.
fn token_char(octet: u8) -> bool {
    format!("{LETTERS}{DIGITS}!#$%&'*+-.^_`|~")
        .as_bytes()
        .contains(&octet)
}

/// RFC 9110 section 5.6.4: `qdtext` without `obs-text`, which is HTAB, SP, `!`, `#` to `[` and `]`
/// to `~`.
fn quoted_char(octet: u8) -> bool {
    octet == b'\t'
        || octet == b' '
        || octet == b'!'
        || (b'#'..=b'[').contains(&octet)
        || (b']'..=b'~').contains(&octet)
}

/// RFC 9110 section 5.6.4: what follows a `\`, HTAB, SP or VCHAR.
fn pair_char(octet: u8) -> bool {
    octet == b'\t' || octet == b' ' || (0x21..=0x7E).contains(&octet)
}

fn refusal(text: &[u8]) -> Option<(Reason, Option<usize>)> {
    match MediaTypeFormat::STANDARD.read(text) {
        Ok(_) => None,
        Err(MediaTypeParserError::Syntax { reason, index, .. }) => Some((reason, index)),
        Err(other) => panic!("{other:?}"),
    }
}

/// Each place is a prefix, an octet, a suffix, and what is read of the text where the octet is not
/// allowed there. A place that an octet of some kind changes the shape of, as `/` in a type does,
/// is held out and read by the suite and the second reading.
struct Place {
    name: &'static str,
    before: &'static [u8],
    after: &'static [u8],
    allowed: fn(u8) -> bool,
    /// The reason where the octet is not allowed, at the octet's place.
    reason: Reason,
    /// The octets that end or change what stands there, which are not asked.
    shape: &'static [u8],
}

const PLACES: [Place; 8] = [
    Place {
        name: "type first",
        before: b"",
        after: b"/b",
        allowed: name_first,
        reason: Reason::TypeCharacter,
        shape: b"/*",
    },
    Place {
        name: "type later",
        before: b"a",
        after: b"/b",
        allowed: name_char,
        reason: Reason::TypeCharacter,
        shape: b"/",
    },
    Place {
        name: "subtype first",
        before: b"a/",
        after: b"",
        allowed: name_first,
        reason: Reason::SubtypeCharacter,
        shape: b"*; \t",
    },
    Place {
        name: "subtype later",
        before: b"a/b",
        after: b"",
        allowed: name_char,
        reason: Reason::SubtypeCharacter,
        shape: b"; \t",
    },
    Place {
        name: "subtype later, before a parameter",
        before: b"a/b",
        after: b";c=d",
        allowed: name_char,
        reason: Reason::SubtypeCharacter,
        shape: b"; \t",
    },
    Place {
        name: "name first",
        before: b"a/b;",
        after: b"=c",
        allowed: token_char,
        reason: Reason::ParameterName,
        shape: b"; \t=",
    },
    Place {
        name: "name later",
        before: b"a/b;a",
        after: b"=c",
        allowed: token_char,
        reason: Reason::ParameterName,
        shape: b"=",
    },
    Place {
        name: "value first",
        before: b"a/b;c=",
        after: b"",
        allowed: token_char,
        reason: Reason::NoValue,
        shape: b"\"",
    },
];

#[test]
fn every_octet_is_judged_in_every_place_as_the_rfcs_judge_it() {
    for place in PLACES {
        for octet in 0..=255u8 {
            if place.shape.contains(&octet) {
                continue;
            }
            let mut text = place.before.to_vec();
            text.push(octet);
            text.extend(place.after);
            let found = refusal(&text);
            if (place.allowed)(octet) {
                assert_eq!(found, None, "{}: {octet:#04X}", place.name);
            } else {
                assert_eq!(
                    found,
                    Some((place.reason, Some(place.before.len()))),
                    "{}: {octet:#04X}",
                    place.name
                );
            }
        }
    }
}

/// A value that is a token goes on until an octet that is no token, which is where the text is
/// refused for a separator, and a `;`, space or tab, which are not.
#[test]
fn every_octet_after_a_token_value_is_judged() {
    for octet in 0..=255u8 {
        let text = [b"a/b;c=d".as_slice(), &[octet]].concat();
        let found = refusal(&text);
        match octet {
            _ if token_char(octet) || octet == b';' => assert_eq!(found, None, "{octet:#04X}"),
            b' ' | b'\t' => assert_eq!(
                found,
                Some((Reason::TrailingWhitespace, Some(7))),
                "{octet:#04X}"
            ),
            _ => assert_eq!(found, Some((Reason::Separator, Some(7))), "{octet:#04X}"),
        }
        // The same before a following parameter, where whitespace is allowed.
        let text = [b"a/b;c=d".as_slice(), &[octet], b";e=f"].concat();
        let found = refusal(&text);
        match octet {
            _ if token_char(octet) => assert_eq!(found, None, "{octet:#04X}"),
            b' ' | b'\t' | b';' => assert_eq!(found, None, "{octet:#04X}"),
            _ => assert_eq!(found, Some((Reason::Separator, Some(7))), "{octet:#04X}"),
        }
    }
}

#[test]
fn every_octet_in_a_quoted_string_and_after_a_backslash_is_judged() {
    for octet in 0..=255u8 {
        // Inside, the `"` closes the string and the `\` begins a pair, and are asked below.
        if octet != b'"' && octet != b'\\' {
            let text = [b"a/b;c=\"".as_slice(), &[octet], b"\""].concat();
            let found = refusal(&text);
            if quoted_char(octet) {
                assert_eq!(found, None, "{octet:#04X}");
            } else {
                assert_eq!(
                    found,
                    Some((Reason::QuotedCharacter, Some(7))),
                    "{octet:#04X}"
                );
            }
            // Unclosed, the octet that may not stand is the fault and not the opening quote.
            let text = [b"a/b;c=\"".as_slice(), &[octet]].concat();
            let found = refusal(&text);
            if quoted_char(octet) {
                assert_eq!(
                    found,
                    Some((Reason::UnclosedQuote, Some(6))),
                    "{octet:#04X}"
                );
            } else {
                assert_eq!(
                    found,
                    Some((Reason::QuotedCharacter, Some(7))),
                    "{octet:#04X}"
                );
            }
        }
        let text = [b"a/b;c=\"\\".as_slice(), &[octet], b"\""].concat();
        let found = refusal(&text);
        if pair_char(octet) {
            // The pair is closed by the `"` after it, `\"` itself among them.
            assert_eq!(found, None, "{octet:#04X}");
        } else {
            assert_eq!(found, Some((Reason::QuotedPair, Some(7))), "{octet:#04X}");
        }
    }
}

/// The `\` at the end of the text, and a pair that has no octet after it.
#[test]
fn a_backslash_at_the_end_is_a_pair_that_is_no_pair() {
    assert_eq!(refusal(b"a/b;c=\"\\"), Some((Reason::QuotedPair, Some(7))));
    assert_eq!(refusal(b"a/b;c=\"x\\"), Some((Reason::QuotedPair, Some(8))));
    assert_eq!(refusal(b"a/b;c=\"\\\\\""), None);
}

/// An octet from 80 on is refused where it stands, whatever octet follows, and whether it could
/// begin a character, continue one or neither: a character is refused at its first octet.
#[test]
fn an_octet_beyond_ascii_is_refused_where_it_stands_whatever_follows() {
    let places: [(&[u8], &[u8], Reason, usize); 5] = [
        (b"a", b"/b", Reason::TypeCharacter, 1),
        (b"a/b", b"", Reason::SubtypeCharacter, 3),
        (b"a/b;c", b"=d", Reason::ParameterName, 5),
        (b"a/b;c=", b"", Reason::NoValue, 6),
        (b"a/b;c=\"", b"\"", Reason::QuotedCharacter, 7),
    ];
    for (before, after, reason, index) in places {
        for lead in 0x80..=0xFFu8 {
            for second in 0..=0xFFu8 {
                let text = [before, &[lead, second], after].concat();
                assert_eq!(
                    refusal(&text),
                    Some((reason, Some(index))),
                    "{lead:#04X} {second:#04X} after {before:?}"
                );
            }
            // As the last octet of the text, alone.
            let text = [before, &[lead]].concat();
            assert!(refusal(&text).is_some());
        }
    }
}

/// A `restricted-name` alone is the same set of characters, and answers `false` of anything else,
/// the octets that are no UTF-8 among it.
#[test]
fn a_restricted_name_alone_is_judged_by_the_same_rows() {
    for octet in 0..=255u8 {
        assert_eq!(
            is_media_type_name(&[octet]),
            name_first(octet),
            "{octet:#04X}"
        );
        assert_eq!(
            is_media_type_name(&[b'a', octet]),
            name_char(octet),
            "{octet:#04X}"
        );
        assert_eq!(
            is_media_type_name(&[octet, b'a']),
            name_first(octet),
            "{octet:#04X}"
        );
    }
    assert!(!is_media_type_name(""));
    assert!(!is_media_type_name("*"));
}

/// The length of a name counts characters: every `char` is one, whichever its leading octet, and
/// an octet that is no UTF-8 where it stands is one, as each maximal subpart is.
#[test]
fn a_character_of_every_kind_counts_one_in_the_length_of_a_name() {
    let letters = |n: usize| "a".repeat(n);
    for character in ('\u{80}'..=char::MAX).step_by(1) {
        let mut one = [0u8; 4];
        let one = character.encode_utf8(&mut one);
        // 126 letters and a character: of 127 characters, so refused for the character and not for
        // the length, and 127 letters and one are 128 characters, refused for the length.
        let text = format!("{}{one}/b", letters(126));
        assert_eq!(
            refusal(text.as_bytes()),
            Some((Reason::TypeCharacter, Some(126)))
        );
        let text = format!("{}{one}/b", letters(127));
        assert_eq!(
            refusal(text.as_bytes()),
            Some((Reason::TypeLength, Some(0)))
        );
        let text = format!("a/{}{one}", letters(127));
        assert_eq!(
            refusal(text.as_bytes()),
            Some((Reason::SubtypeLength, Some(2)))
        );
    }
    // Each octet that is no UTF-8 where it stands is one maximal subpart, a code point: 127 letters
    // and one are 128, and 126 letters and one are 127, refused for the octet.
    for octet in 0x80..=0xFFu8 {
        let text = [letters(127).as_bytes(), &[octet], b"/b"].concat();
        assert_eq!(
            refusal(&text),
            Some((Reason::TypeLength, Some(0))),
            "{octet:#04X}"
        );
        let text = [letters(126).as_bytes(), &[octet], b"/b"].concat();
        assert_eq!(
            refusal(&text),
            Some((Reason::TypeCharacter, Some(126))),
            "{octet:#04X}"
        );
    }
    // Where it is the only octet, a continuation octet is no empty name.
    assert_eq!(refusal(b"\xBF/b"), Some((Reason::TypeCharacter, Some(0))));
    assert_eq!(refusal(b"\xC3/b"), Some((Reason::TypeCharacter, Some(0))));
    assert_eq!(refusal(b"/b"), Some((Reason::TypeLength, Some(0))));
    assert_eq!(
        refusal(b"a/\xBF"),
        Some((Reason::SubtypeCharacter, Some(2)))
    );
    assert_eq!(refusal(b"a/"), Some((Reason::SubtypeLength, Some(2))));
}
