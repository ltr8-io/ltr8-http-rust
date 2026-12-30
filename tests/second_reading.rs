//! An independent check: random and short texts against a second reading, written from the hub's
//! contract and not from the library, and the text written read back among them.
//!
//! The library judges a text by loops over positions. The second reading is two things that share
//! no line with it: a recogniser of RFC 9110 section 8.3.1's ABNF, which finds every place a
//! production can end and so answers the verdict alone, and a machine of states, which is told one
//! octet at a time and answers the reason, the index and the value, in the order that the
//! contract's section The reasons lists. Both are written from the contract's words.

mod random;

use ltr8_http::{
    Constraint, MediaType, MediaTypeFormat, MediaTypeParserError, Reason, is_media_type_name,
};
use random::Random;

const TCHAR: &[u8] = b"!#$%&'*+-.^_`|~";

fn is_tchar(octet: u8) -> bool {
    octet.is_ascii_alphanumeric() || TCHAR.contains(&octet)
}

fn is_name_char(octet: u8, first: bool) -> bool {
    octet.is_ascii_alphanumeric() || (!first && b"!#$&-^_.+".contains(&octet))
}

/// A media type as the contract says its value is, and its canonical text.
#[derive(Debug, PartialEq, Clone)]
struct Value {
    type_: String,
    subtype: String,
    parameters: Vec<(String, String)>,
    suffix: Option<String>,
    written: String,
}

type Refusal = (Reason, Option<usize>);

// The recogniser: each production answers every place that it can end.

fn ows(text: &[u8], from: usize) -> Vec<usize> {
    let mut ends = vec![from];
    let mut at = from;
    while at < text.len() && (text[at] == b' ' || text[at] == b'\t') {
        at += 1;
        ends.push(at);
    }
    ends
}

fn token(text: &[u8], from: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut at = from;
    while at < text.len() && is_tchar(text[at]) {
        at += 1;
        ends.push(at);
    }
    ends
}

/// `quoted-string` without `obs-text`, which can end in one place alone.
fn quoted_string(text: &[u8], from: usize) -> Vec<usize> {
    if text.get(from) != Some(&b'"') {
        return Vec::new();
    }
    let mut at = from + 1;
    while let Some(&octet) = text.get(at) {
        match octet {
            b'"' => return vec![at + 1],
            b'\\' => match text.get(at + 1) {
                Some(&next) if next == b'\t' || next == b' ' || (0x21..=0x7E).contains(&next) => {
                    at += 2;
                }
                _ => return Vec::new(),
            },
            0x09 | 0x20 | 0x21 | 0x23..=0x5B | 0x5D..=0x7E => at += 1,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// `token "=" ( token / quoted-string )`.
fn parameter(text: &[u8], from: usize) -> Vec<usize> {
    let mut ends = Vec::new();
    for after_name in token(text, from) {
        if text.get(after_name) == Some(&b'=') {
            ends.extend(token(text, after_name + 1));
            ends.extend(quoted_string(text, after_name + 1));
        }
    }
    ends
}

/// `*( OWS ";" OWS [ parameter ] )`, from each place it may start, to each place it may end.
fn parameters(text: &[u8], starts: &[usize]) -> Vec<usize> {
    let mut reached: Vec<usize> = starts.to_vec();
    let mut next = 0;
    while next < reached.len() {
        let from = reached[next];
        next += 1;
        for after_ws in ows(text, from) {
            if text.get(after_ws) != Some(&b';') {
                continue;
            }
            for start in ows(text, after_ws + 1) {
                let mut ends = vec![start];
                ends.extend(parameter(text, start));
                for end in ends {
                    if !reached.contains(&end) {
                        reached.push(end);
                    }
                }
            }
        }
    }
    reached
}

/// Whether `media-type = type "/" subtype parameters` holds, the names being RFC 6838's
/// `restricted-name`, of 1 to 127 characters.
fn recognised(text: &[u8]) -> bool {
    let name_ends = |from: usize| -> Vec<usize> {
        let mut ends = Vec::new();
        let mut at = from;
        while at < text.len() && is_name_char(text[at], at == from) {
            at += 1;
            if at - from <= 127 {
                ends.push(at);
            }
        }
        ends
    };
    name_ends(0).into_iter().any(|type_end| {
        text.get(type_end) == Some(&b'/')
            && name_ends(type_end + 1)
                .into_iter()
                .any(|subtype_end| parameters(text, &[subtype_end]).contains(&text.len()))
    })
}

// The machine of states.

#[derive(Clone, Copy)]
enum State {
    /// After the subtype or a value, where whitespace and then `;` or the end belong. Where the
    /// whitespace began.
    Before(usize),
    /// After a `;`, where whitespace, another `;`, a parameter or the end belong.
    Semi,
    /// In a name that has a token character.
    Name,
    /// After a `=`.
    Equals,
    /// In a value that is a token.
    Token,
    /// In a quoted string. Where its `"` is.
    Quote(usize),
    /// After a `\` in a quoted string.
    Escape(usize),
}

/// The code points of octets, as the contract counts them when they are no UTF-8: each well-formed
/// character is one, and each maximal subpart of an ill-formed sequence is one (Unicode section
/// 3.9, Table 3-7). Written here from the table, with no help from the library or the host's decoder.
fn characters(octets: &[u8]) -> usize {
    let mut count = 0;
    let mut at = 0;
    while at < octets.len() {
        // The ranges of the octets that follow the lead, in order, as low and high ends.
        let follows: &[(u8, u8)] = match octets[at] {
            0xC2..=0xDF => &[(0x80, 0xBF)],
            0xE0 => &[(0xA0, 0xBF), (0x80, 0xBF)],
            0xE1..=0xEC | 0xEE | 0xEF => &[(0x80, 0xBF), (0x80, 0xBF)],
            0xED => &[(0x80, 0x9F), (0x80, 0xBF)],
            0xF0 => &[(0x90, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
            0xF1..=0xF3 => &[(0x80, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
            0xF4 => &[(0x80, 0x8F), (0x80, 0xBF), (0x80, 0xBF)],
            _ => &[],
        };
        at += 1;
        for &(low, high) in follows {
            if at < octets.len() && (low..=high).contains(&octets[at]) {
                at += 1;
            } else {
                break;
            }
        }
        count += 1;
    }
    count
}

fn name_refusal(octets: &[u8], length: Reason, character: Reason, base: usize) -> Option<Refusal> {
    if octets.is_empty() || characters(octets) > 127 {
        return Some((length, Some(base)));
    }
    octets
        .iter()
        .enumerate()
        .find(|&(at, &octet)| !is_name_char(octet, at == 0))
        .map(|(at, _)| (character, Some(base + at)))
}

/// What the contract says of a text, whose length the caller has judged.
fn second_read(text: &[u8]) -> Result<Value, Refusal> {
    let Some(slash) = text.iter().position(|&octet| octet == b'/') else {
        return Err((Reason::NoSlash, None));
    };
    let type_ = &text[..slash];
    let rest = &text[slash + 1..];
    let subtype_length = rest
        .iter()
        .position(|octet| b"; \t".contains(octet))
        .unwrap_or(rest.len());
    let subtype = &rest[..subtype_length];
    if type_ == b"*" {
        return Err((Reason::MediaRange, Some(0)));
    }
    if subtype == b"*" {
        return Err((Reason::MediaRange, Some(slash + 1)));
    }
    if let Some(refusal) = name_refusal(type_, Reason::TypeLength, Reason::TypeCharacter, 0) {
        return Err(refusal);
    }
    if let Some(refusal) = name_refusal(
        subtype,
        Reason::SubtypeLength,
        Reason::SubtypeCharacter,
        slash + 1,
    ) {
        return Err(refusal);
    }

    let mut found: Vec<(String, String)> = Vec::new();
    let finish = |found: &mut Vec<(String, String)>, name_at: usize, value: Vec<u8>| {
        let name = text[name_at..]
            .iter()
            .take_while(|&&octet| is_tchar(octet))
            .map(u8::to_ascii_lowercase)
            .map(char::from)
            .collect::<String>();
        if found.iter().any(|(earlier, _)| *earlier == name) {
            return Err((Reason::DuplicateParameter, Some(name_at)));
        }
        let mut value: String = value.into_iter().map(char::from).collect();
        if name == "charset" {
            value = value.to_ascii_lowercase();
        }
        found.push((name, value));
        Ok(())
    };

    let mut state = State::Before(slash + 1 + subtype_length);
    let mut at = slash + 1 + subtype_length;
    let mut name_at = 0;
    let mut value: Vec<u8> = Vec::new();
    loop {
        let octet = text.get(at).copied();
        match (state, octet) {
            (State::Before(since), None) => {
                if at > since {
                    return Err((Reason::TrailingWhitespace, Some(since)));
                }
                break;
            }
            (State::Before(since), Some(b' ' | b'\t')) => {
                state = State::Before(since);
                at += 1;
            }
            (State::Before(_), Some(b';')) => {
                state = State::Semi;
                at += 1;
            }
            (State::Before(_), Some(_)) => return Err((Reason::Separator, Some(at))),
            (State::Semi, None) => break,
            (State::Semi, Some(b' ' | b'\t' | b';')) => at += 1,
            (State::Semi, Some(octet)) if is_tchar(octet) => {
                name_at = at;
                state = State::Name;
                at += 1;
            }
            (State::Semi, Some(_)) => return Err((Reason::ParameterName, Some(at))),
            (State::Name, Some(octet)) if is_tchar(octet) => at += 1,
            (State::Name, Some(b'=')) => {
                state = State::Equals;
                at += 1;
            }
            (State::Name, _) => return Err((Reason::ParameterName, Some(at))),
            (State::Equals, Some(b'"')) => {
                state = State::Quote(at);
                value.clear();
                at += 1;
            }
            (State::Equals, Some(octet)) if is_tchar(octet) => {
                state = State::Token;
                value.clear();
                value.push(octet);
                at += 1;
            }
            (State::Equals, _) => return Err((Reason::NoValue, Some(at))),
            (State::Token, Some(octet)) if is_tchar(octet) => {
                value.push(octet);
                at += 1;
            }
            (State::Token, _) => {
                finish(&mut found, name_at, std::mem::take(&mut value))?;
                state = State::Before(at);
            }
            (State::Quote(_), Some(b'"')) => {
                at += 1;
                finish(&mut found, name_at, std::mem::take(&mut value))?;
                state = State::Before(at);
            }
            (State::Quote(open), Some(b'\\')) => {
                state = State::Escape(open);
                at += 1;
            }
            (State::Quote(_), Some(octet @ (0x09 | 0x20..=0x7E))) => {
                value.push(octet);
                at += 1;
            }
            (State::Quote(open), None) => return Err((Reason::UnclosedQuote, Some(open))),
            (State::Quote(_), Some(_)) => return Err((Reason::QuotedCharacter, Some(at))),
            (State::Escape(open), Some(octet @ (0x09 | 0x20..=0x7E))) => {
                value.push(octet);
                state = State::Quote(open);
                at += 1;
            }
            (State::Escape(_), _) => return Err((Reason::QuotedPair, Some(at - 1))),
        }
    }
    Ok(made(type_, subtype, found))
}

fn made(type_: &[u8], subtype: &[u8], mut found: Vec<(String, String)>) -> Value {
    found.sort();
    let lower = |octets: &[u8]| -> String {
        octets
            .iter()
            .map(|&o| char::from(o.to_ascii_lowercase()))
            .collect()
    };
    let (type_, subtype) = (lower(type_), lower(subtype));
    let mut written = format!("{type_}/{subtype}");
    for (name, value) in &found {
        let plain = !value.is_empty() && value.bytes().all(is_tchar);
        let text = if plain {
            value.clone()
        } else {
            format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
        };
        written = format!("{written};{name}={text}");
    }
    let suffix = subtype.rfind('+').map(|at| subtype[at + 1..].to_owned());
    Value {
        type_,
        subtype,
        parameters: found,
        suffix,
        written,
    }
}

/// The answer of the library, held to the second reading's, whole.
fn agrees(text: &[u8]) -> Result<(), String> {
    let answer = MediaTypeFormat::STANDARD.read(text);
    let wanted = second_read(text);
    match (&answer, &wanted) {
        (Ok(media_type), Ok(value)) => {
            let got = Value {
                type_: media_type.type_().to_owned(),
                subtype: media_type.subtype().to_owned(),
                parameters: media_type
                    .parameters()
                    .map(|(name, value)| (name.to_owned(), value.to_owned()))
                    .collect(),
                suffix: media_type.suffix().map(str::to_owned),
                written: media_type.to_string(),
            };
            if got != *value {
                return Err(format!("read {got:?}, expected {value:?}"));
            }
            for name in &media_type
                .parameters()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
            {
                if media_type.parameter(name).is_none() {
                    return Err(format!("the parameter {name} is not found"));
                }
            }
        }
        (Err(MediaTypeParserError::Syntax { reason, index, .. }), Err((wanted, at)))
            if reason == wanted && index == at => {}
        _ => return Err(format!("answered {answer:?}, expected {wanted:?}")),
    }
    // The recogniser knows the grammar and no rule of names, so it agrees on whether, but for the
    // one rule that no grammar states: a text that it accepts is refused for a name repeated, and
    // a text refused for a repeated name may hold a fault of the grammar after it.
    let repeated = matches!(wanted, Err((Reason::DuplicateParameter, _)));
    if !repeated && recognised(text) != wanted.is_ok() {
        return Err(format!("the recogniser answered {}", wanted.is_err()));
    }
    if MediaTypeFormat::STANDARD.is_valid(text) != wanted.is_ok() {
        return Err("is_valid answered otherwise".into());
    }
    // A text, a range of a larger one, and an owned text read alike.
    let mut larger = b"/;".to_vec();
    larger.extend(text);
    larger.extend(b";/");
    if MediaTypeFormat::STANDARD.read(&larger[2..2 + text.len()]) != answer {
        return Err("a range of a larger text reads otherwise".into());
    }
    if let Ok(string) = std::str::from_utf8(text) {
        if MediaTypeFormat::STANDARD.read(string) != answer || string.parse::<MediaType>() != answer
        {
            return Err("a str reads otherwise".into());
        }
    }
    // What is written reads back as the same media type, written the same, and is no longer.
    if let Ok(media_type) = &answer {
        let written = media_type.to_string();
        let again = MediaTypeFormat::STANDARD
            .read(&written)
            .map_err(|e| format!("{written} does not read: {e:?}"))?;
        if again != *media_type || again.to_string() != written || written.len() > text.len() {
            return Err(format!(
                "{written} reads as {again:?}, from {} octets",
                text.len()
            ));
        }
    }
    Ok(())
}

fn check_all(texts: impl Iterator<Item = Vec<u8>>) -> usize {
    let mut count = 0;
    let mut failures = Vec::new();
    for text in texts {
        count += 1;
        if let Err(fault) = agrees(&text) {
            failures.push(format!("{:?}: {fault}", String::from_utf8_lossy(&text)));
            if failures.len() == 10 {
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    count
}

/// Every text of up to `length` octets of the alphabet, the shortest first, after `prefix`.
fn all(prefix: &[u8], alphabet: &'static [u8], length: usize) -> impl Iterator<Item = Vec<u8>> {
    let prefix = prefix.to_vec();
    let mut count = 0usize;
    for size in 0..=length {
        count += alphabet.len().pow(size as u32);
    }
    (0..count).map(move |mut number| {
        // The shortest first: the numbers below `alphabet.len()^size` stand for texts of that size.
        let mut size = 0;
        let mut below = 1;
        while number >= below {
            number -= below;
            size += 1;
            below *= alphabet.len();
        }
        let mut text = prefix.clone();
        let start = text.len();
        text.resize(start + size, 0);
        for place in (start..start + size).rev() {
            text[place] = alphabet[number % alphabet.len()];
            number /= alphabet.len();
        }
        text
    })
}

fn count_of(alphabet: usize, length: u32) -> usize {
    (alphabet.pow(length + 1) - 1) / (alphabet - 1)
}

/// Every short text of the characters that the grammar tells apart, and of octets that are no
/// UTF-8, and then the same after a type and a subtype and a parameter, so that each state of the
/// second reading is reached with each octet beside it.
#[test]
fn every_short_text_is_read_as_the_second_reading_reads_it() {
    let alphabet: &[u8] = b"a/;= \"\\*\x01\xC3\xBF.";
    assert_eq!(alphabet.len(), 12);
    let plain = check_all(all(b"", alphabet, 5));
    assert_eq!(plain, count_of(12, 5));
    let after_names = check_all(all(b"a/b", alphabet, 5));
    assert_eq!(after_names, count_of(12, 5));
    let alphabet: &[u8] = b"a;= \t\"\\\x7F\xFF+";
    assert_eq!(alphabet.len(), 10);
    let after_parameter = check_all(all(b"t/s;a=", alphabet, 6));
    assert_eq!(after_parameter, count_of(10, 6));
    let after_quote = check_all(all(b"t/s;a=\"", alphabet, 5));
    assert_eq!(after_quote, count_of(10, 5));
    let repeated = check_all(all(b"t/s;a=b;", b"aA=;\" b\\", 6));
    assert_eq!(repeated, count_of(8, 6));
}

/// A name of a length about the limit, with a fault at each place in it, and with each leading
/// octet of UTF-8 and one that continues.
#[test]
fn names_about_the_limit_are_read_as_the_second_reading_reads_them() {
    let mut texts: Vec<Vec<u8>> = Vec::new();
    let faults: [&[u8]; 9] = [
        b"*",
        b" ",
        b"\xC3\xA9",
        b"\xBF",
        b"\xFF",
        b"\x80",
        b"\xE2\x82\xAC",
        b"/",
        b";",
    ];
    for length in 124..=130 {
        let name = vec![b'a'; length];
        texts.push([&name[..], b"/b"].concat());
        texts.push([b"a/", &name[..]].concat());
        texts.push([b"a/", &name[..], b";c=d"].concat());
        for fault in faults {
            for place in [0, 1, length / 2, length - 1, length] {
                let mut with = name.clone();
                with.splice(place..place, fault.iter().copied());
                texts.push([&with[..], b"/b"].concat());
                texts.push([b"a/", &with[..], b";c=d"].concat());
                texts.push([b"a/", &with[..]].concat());
            }
        }
    }
    check_all(texts.into_iter());
}

/// One piece of a text, chosen at random: whole and well-formed, or with a fault in it.
fn piece(random: &mut Random, pieces: &[&[u8]]) -> Vec<u8> {
    random.one_of(pieces).to_vec()
}

const TYPES: &[&[u8]] = &[
    b"text",
    b"TEXT",
    b"application",
    b"a",
    b"1",
    b"*",
    b"",
    b"x y",
    b"\xC3\xA9",
    b"vnd.a+b",
    b"+a",
    b"-a",
    b"a-",
    b"!#$&-^_.+",
    b"a\xBF",
    b"\xBF",
    b"te;xt",
];
const SUBTYPES: &[&[u8]] = &[
    b"plain", b"HTML", b"ld+json", b"*", b"", b"+", b"a+", b"a++b", b"x.y-z_w", b"p l", b"\xFF",
    b"a/b", b"A+JSON", b"x\ty",
];
const SEPARATORS: &[&[u8]] = &[
    b";", b"; ", b" ;", b" ; ", b"\t;\t", b";;", b"; ;", b";  ;", b" ", b":", b",", b";\x01",
];
const NAMES: &[&[u8]] = &[
    b"a",
    b"A",
    b"b",
    b"charset",
    b"CHARSET",
    b"Charset",
    b"q",
    b"title*",
    b"name*0",
    b"x-y",
    b"",
    b"a b",
    b"a\xC3\xA9",
    b"a=",
    b"\"a\"",
    b"a.b",
    b"~",
    b"{",
];
const VALUES: &[&[u8]] = &[
    b"b",
    b"UTF-8",
    b"utf-8",
    b"\"b\"",
    b"\"\"",
    b"\"a b\"",
    b"\"a\\\"b\"",
    b"\"a\\\\b\"",
    b"\"a;b\"",
    b"\"a/b\"",
    b"\"UTF-8\"",
    b"\"abc",
    b"\"a\\",
    b"\"a\\\x01\"",
    b"\"\x01\"",
    b"\"\x7F\"",
    b"\"\xC3\xA9\"",
    b"\"\\\xC3\xA9\"",
    b"\"\t\"",
    b"\"\\\t\"",
    b"",
    b"b c",
    b"{x}",
    b"\"b\"c",
    b"b\"",
    b"\\",
    b"\"\\a\"",
    b"1.5",
    b"a/b",
    b"\"x\\ y\"",
];
const ENDINGS: &[&[u8]] = &[b"", b"", b"", b" ", b"\t", b";", b"; ", b" ;"];

/// A text that is well-formed from random pieces, which then has up to three faults put in it.
fn random_text(random: &mut Random) -> Vec<u8> {
    let mut text = piece(random, TYPES);
    text.push(b'/');
    text.extend(piece(random, SUBTYPES));
    for _ in 0..random.below(4) {
        text.extend(piece(random, SEPARATORS));
        text.extend(piece(random, NAMES));
        if random.below(8) != 0 {
            text.push(b'=');
        }
        text.extend(piece(random, VALUES));
    }
    text.extend(piece(random, ENDINGS));
    for _ in 0..random.below(4) {
        let octet = random.one_of(b"a/;= \t\"\\*+\x01\x7F\x80\xBF\xC3\xFF=".as_slice());
        let at = random.below(text.len() + 1);
        match random.below(3) {
            0 => text.insert(at, octet),
            1 if at < text.len() => {
                text.remove(at);
            }
            _ if at < text.len() => text[at] = octet,
            _ => {}
        }
    }
    text
}

#[test]
fn random_texts_are_read_as_the_second_reading_reads_them() {
    let mut random = Random(0x0071_7a86);
    let ran = check_all((0..300_000).map(|_| random_text(&mut random)));
    assert_eq!(ran, 300_000);
}

/// The same texts, with their names doubled in case and whitespace, so that a repeated name is
/// common and is found whatever else is wrong beside it.
#[test]
fn texts_that_repeat_a_name_are_read_as_the_second_reading_reads_them() {
    let mut random = Random(0xdd);
    let names: &[&[u8]] = &[b"a", b"A", b"b", b"B", b"charset", b"CharSet"];
    let values: &[&[u8]] = &[
        b"x",
        b"\"x\"",
        b"X",
        b"\"",
        b"",
        b"\"\\",
        b"\x01",
        b"\"\x01\"",
    ];
    let seps: &[&[u8]] = &[b";", b"; ", b" ;", b" ", b";;"];
    let texts = (0..100_000).map(|_| {
        let mut text = b"t/s".to_vec();
        for _ in 0..1 + random.below(4) {
            text.extend(random.one_of(seps));
            text.extend(random.one_of(names));
            text.push(b'=');
            text.extend(random.one_of(values));
        }
        text.extend(random.one_of(ENDINGS));
        text
    });
    check_all(texts);
}

/// A name judged alone is the same question that a type is asked, for every short text.
#[test]
fn a_name_is_what_a_type_is() {
    let alphabet: &[u8] = b"aZ0!#$&-^_.+*/ ;\xC3\xA9\xBF\xFF";
    for text in all(b"", alphabet, 3) {
        let name = is_media_type_name(&text);
        let mut as_type = text.clone();
        as_type.extend(b"/b");
        let type_ok = text.is_empty() || text.contains(&b'/') || text.as_slice() == b"*";
        // A type that is judged as one is refused for what it is, not for what follows it.
        let read = MediaTypeFormat::STANDARD.read(&as_type);
        if !type_ok {
            assert_eq!(name, read.is_ok(), "{text:?}: {read:?}");
        } else if name {
            panic!("{text:?} is a name that holds a slash, a star or nothing");
        }
    }
    for length in [126, 127, 128, 129] {
        let name = vec![b'a'; length];
        assert_eq!(is_media_type_name(&name), length <= 127);
    }
}

/// Options, judged by a second reading of the contract: length first, then the text, a parameter
/// under `refuse_parameters` at its first character unless a fault stands before it, then the
/// media type's own options in the order listed, each by a comparison that is written another way.
#[test]
fn options_are_judged_as_a_second_reading_judges_them() {
    let names: &[&str] = &[
        "text",
        "TEXT",
        "Application",
        "json",
        "JSON",
        "ld+json",
        "xml",
        "a",
        "x.y",
    ];
    let texts: &[&[u8]] = &[
        b"text/plain",
        b"TEXT/PLAIN;a=b",
        b"application/ld+json",
        b"application/LD+JSON;charset=utf-8",
        b"application/json",
        b"application/xml",
        b"image/svg+xml;a=b;c=d",
        b"a/+",
        b"a/b+",
        b"a/+json",
        b"a/a+b+json",
        b"x.y/x.y",
        b"text/plain;",
        b"text/plain; ;",
        b"text/",
        b"text",
        b"*/*",
        b"text/plain;a=b;A=c",
        b"text/plain; ;a",
        b"text/plain ;=",
        b"text/plain;\t\"a\"",
        b"text/plain;a=\"b",
        b"text/plain x;a=b",
        b"*/plain;a=b",
        b"text/plain;a=b ",
    ];
    let mut random = Random(7);
    let mut asked = 0;
    for _ in 0..4000 {
        let list = |random: &mut Random| -> Vec<&str> {
            (0..1 + random.below(3))
                .map(|_| random.one_of(names))
                .collect()
        };
        let types = (random.below(2) == 0).then(|| list(&mut random));
        let suffixes = (random.below(2) == 0).then(|| list(&mut random));
        let refuse = [None, Some(true), Some(false)][random.below(3)];
        let min = (random.below(3) == 0).then(|| random.below(20));
        let max = (random.below(3) == 0).then(|| 1 + random.below(30));
        let mut builder = MediaTypeFormat::builder();
        if let Some(min) = min {
            builder = builder.min_length(min as u64);
        }
        if let Some(max) = max {
            builder = builder.max_length(max as u64);
        }
        if let Some(refuse) = refuse {
            builder = builder.refuse_parameters(refuse);
        }
        if let Some(types) = &types {
            builder = builder.types(types);
        }
        if let Some(suffixes) = &suffixes {
            builder = builder.suffixes(suffixes);
        }
        // A suffix list that holds no suffix of a restricted-name, or a `+`, makes no format.
        let suffix_ok = suffixes
            .as_ref()
            .is_none_or(|list| list.iter().all(|name| !name.contains('+')));
        let wanted_to_build = suffix_ok
            && min.zip(max).is_none_or(|(min, max)| min <= max)
            && min.is_none_or(|min| min <= max.unwrap_or(1024));
        let format = match builder.build() {
            Ok(format) => {
                assert!(wanted_to_build);
                format
            }
            Err(_) => {
                assert!(!wanted_to_build);
                continue;
            }
        };
        for text in texts {
            asked += 1;
            let wanted = judged(
                text,
                min,
                max,
                refuse,
                types.as_deref(),
                suffixes.as_deref(),
            );
            let answer = format.read(text);
            match (&answer, &wanted) {
                (Ok(_), Ok(())) => {}
                (
                    Err(
                        MediaTypeParserError::Length { constraint, .. }
                        | MediaTypeParserError::Constraint { constraint, .. },
                    ),
                    Err(Err(wanted)),
                ) if constraint == wanted => {}
                (
                    Err(MediaTypeParserError::Syntax { reason, index, .. }),
                    Err(Ok((wanted, at))),
                ) if reason == wanted && index == at => {}
                _ => panic!(
                    "{:?} under {format:?}: {answer:?}, expected {wanted:?}",
                    String::from_utf8_lossy(text)
                ),
            }
            assert_eq!(format.is_valid(text), wanted.is_ok());
            if let Ok(media_type) = MediaTypeFormat::builder().build().unwrap().read(text) {
                // A write judges the canonical text it would append, by its length, a parameter
                // and then the options on the media type, as a read of that text would, but that
                // a parameter is refused with no index.
                let canonical = media_type.to_string();
                let by_value = match judged(
                    canonical.as_bytes(),
                    min,
                    max,
                    refuse,
                    types.as_deref(),
                    suffixes.as_deref(),
                ) {
                    Err(Err(constraint)) => Some(Err(constraint)),
                    Err(Ok((Reason::Parameter, Some(_)))) => Some(Ok(Reason::Parameter)),
                    Err(Ok(refusal)) => panic!("the canonical text {canonical} is {refusal:?}"),
                    Ok(()) => None,
                };
                let mut sink = String::new();
                let written = match format.write(&mut sink, &media_type) {
                    Ok(()) => None,
                    Err(
                        MediaTypeParserError::Length { constraint, .. }
                        | MediaTypeParserError::Constraint { constraint, .. },
                    ) => Some(Err(constraint)),
                    Err(MediaTypeParserError::Syntax {
                        reason,
                        index: None,
                        ..
                    }) => Some(Ok(reason)),
                    Err(other) => panic!("a write of a media type is {other:?}"),
                };
                assert_eq!(
                    written,
                    by_value,
                    "{:?} under {format:?}",
                    String::from_utf8_lossy(text)
                );
                assert_eq!(format.is_writable(&media_type), by_value.is_none());
            }
        }
    }
    assert!(asked > 10_000);
}

type Judged = Result<(), Result<Refusal, Constraint>>;

/// Where the first parameter begins: after the subtype, which ends at the first `;`, space or tab,
/// the first octet that is no space, no tab and no `;`, once a `;` has been passed. Before a `;`,
/// such an octet is no parameter's, and the text is refused at it whatever the options.
fn first_parameter(text: &[u8]) -> Option<usize> {
    let slash = text.iter().position(|&octet| octet == b'/')?;
    let end = (slash + 1..text.len()).find(|&at| b"; \t".contains(&text[at]))?;
    let mut passed = false;
    for (at, &octet) in text.iter().enumerate().skip(end) {
        match octet {
            b';' => passed = true,
            b' ' | b'\t' => {}
            _ => return passed.then_some(at),
        }
    }
    None
}

fn judged(
    text: &[u8],
    min: Option<usize>,
    max: Option<usize>,
    refuse: Option<bool>,
    types: Option<&[&str]>,
    suffixes: Option<&[&str]>,
) -> Judged {
    if min.is_some_and(|min| characters(text) < min) {
        return Err(Err(Constraint::MinLength));
    }
    if characters(text) > max.unwrap_or(1024) {
        return Err(Err(Constraint::MaxLength));
    }
    let read = second_read(text);
    if refuse == Some(true) {
        if let Some(start) = first_parameter(text) {
            match read {
                Err((_, Some(at))) if at < start => {}
                _ => return Err(Ok((Reason::Parameter, Some(start)))),
            }
        }
    }
    let value = read.map_err(Ok)?;
    if let Some(types) = types {
        if !types.iter().any(|name| name.to_lowercase() == value.type_) {
            return Err(Err(Constraint::Types));
        }
    }
    if let Some(suffixes) = suffixes {
        let admitted = suffixes.iter().any(|name| {
            let name = name.to_lowercase();
            value.subtype == name || value.subtype.ends_with(&format!("+{name}"))
        });
        if !admitted {
            return Err(Err(Constraint::Suffixes));
        }
    }
    Ok(())
}
