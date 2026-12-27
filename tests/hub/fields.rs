//! Asks the field grammar's cases of the library: `tchar` to `field-value`, and the writer
//! `token-or-quoted-string`. Each text is asked whole, as a `str` and as octets, and as a slice of
//! a larger text chosen so that a read past either end would change the answer, with a character
//! beyond U+FFFF before it.

use ltr8_http::{FieldReason, FieldSyntaxError, field};
use serde_json::Value;

use crate::suite::{Answer, Asked, Case};
use crate::{Asking, byte_index};

/// What stands first before a slice: a character beyond U+FFFF, which is four bytes and one code
/// point, so that an index not counted from the slice's start is seen.
pub const PAIR: &str = "\u{1F600}";

pub fn judge(case: &Case) -> Result<Asking, String> {
    if !case.options.is_empty() {
        return Err("is a question of the field grammar, which has no option".into());
    }
    match case.format.as_str() {
        "tchar" | "ows-char" => character(case),
        "token" | "field-name" => whether(case),
        "token-end" | "token-start" | "ows-end" | "ows-start" => index(case),
        "quoted-string" | "field-value" => read(case),
        "token-or-quoted-string" => write(case),
        other => Err(format!("{other} is no format of the field grammar")),
    }
}

/// The case's text, its bytes and the text where it is one.
pub fn text_of(case: &Case) -> Result<(Vec<u8>, Option<&str>), String> {
    match &case.asked {
        Asked::Text(text) => Ok((text.as_bytes().to_vec(), Some(text))),
        Asked::Octets(octets) => Ok((octets.clone(), None)),
        _ => Err("asks no text".into()),
    }
}

/// The text inside a larger one: `PAIR`, `before`, the text and `after`, and where the text
/// begins in it.
pub fn larger(text: &[u8], before: &str, after: &str) -> (Vec<u8>, usize) {
    let mut larger = PAIR.as_bytes().to_vec();
    larger.extend(before.as_bytes());
    let from = larger.len();
    larger.extend(text);
    larger.extend(after.as_bytes());
    (larger, from)
}

/// Each way the text is handed over: its bytes, its `str` where it is one, an owned `String`,
/// and a slice of a larger text, each named.
fn handed<'a>(
    text: &'a [u8],
    units: Option<&'a str>,
    larger: &'a (Vec<u8>, usize),
) -> Vec<(&'static str, &'a [u8])> {
    let mut handed = vec![
        ("bytes", text),
        ("a slice", &larger.0[larger.1..larger.1 + text.len()]),
    ];
    if let Some(units) = units {
        handed.push(("a str", units.as_bytes()));
    }
    handed
}

fn boolean(case: &Case) -> Result<bool, String> {
    match &case.answer {
        Answer::Accepted(Value::Bool(answer), None) => Ok(*answer),
        Answer::Accepted(Value::Bool(_), Some(_)) => {
            Err("states a written text of a format that writes nothing".into())
        }
        Answer::Accepted(other, _) => Err(format!("states {other}, which is no boolean")),
        _ => Err("states a refusal of a format that answers whether".into()),
    }
}

fn character(case: &Case) -> Result<Asking, String> {
    let expected = boolean(case)?;
    let Asked::Text(text) = &case.asked else {
        return Err("asks no code point".into());
    };
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return Err(format!(
            "asks {} code points, not one",
            text.chars().count()
        ));
    };
    let answer = if case.format == "tchar" {
        field::is_tchar(c)
    } else {
        field::is_ows_char(c)
    };
    if answer != expected {
        return Err(format!("answered {answer}"));
    }
    Ok(Asking::Asked)
}

fn whether(case: &Case) -> Result<Asking, String> {
    let expected = boolean(case)?;
    let (text, units) = text_of(case)?;
    let around = larger(&text, "a", "a");
    for (entry, given) in handed(&text, units, &around) {
        let answer = if case.format == "token" {
            field::is_token(given)
        } else {
            field::is_field_name(given)
        };
        if answer != expected {
            return Err(format!("{entry}: answered {answer}"));
        }
    }
    if let Some(units) = units {
        let answer = if case.format == "token" {
            field::is_token(&units.to_owned())
        } else {
            field::is_field_name(&units.to_owned())
        };
        if answer != expected {
            return Err(format!("an owned text: answered {answer}"));
        }
    }
    Ok(Asking::Asked)
}

fn index(case: &Case) -> Result<Asking, String> {
    let Answer::Accepted(Value::Number(number), None) = &case.answer else {
        return Err("states no index".into());
    };
    let stated = number
        .as_u64()
        .ok_or("states an index that is no whole number")?;
    let (text, units) = text_of(case)?;
    let expected = byte_index(
        units,
        &text,
        usize::try_from(stated).map_err(|e| e.to_string())?,
    )?;
    let ask = |given: &[u8]| match case.format.as_str() {
        "token-end" => field::token_end(given),
        "token-start" => field::token_start(given),
        "ows-end" => field::ows_end(given),
        _ => field::ows_start(given),
    };
    let beside = if case.format.starts_with("ows") {
        " "
    } else {
        "a"
    };
    let around = larger(&text, beside, beside);
    for (entry, given) in handed(&text, units, &around) {
        let answer = ask(given);
        if answer != expected {
            return Err(format!("{entry}: answered {answer}, expected {expected}"));
        }
    }
    Ok(Asking::Asked)
}

/// What a read of `quoted-string` or `field-value` answers, in the suite's terms.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(String),
    Reason(&'static str, usize),
}

fn read(case: &Case) -> Result<Asking, String> {
    let quoted = case.format == "quoted-string";
    let (text, units) = text_of(case)?;
    let expected = match &case.answer {
        Answer::Accepted(Value::String(value), None) => Said::Accepted(value.clone()),
        Answer::Accepted(_, Some(_)) => {
            return Err("states a written text of a format that writes nothing".into());
        }
        Answer::Accepted(other, None) => return Err(format!("states {other}, which is no text")),
        Answer::Reason(reason, Some(index)) => {
            let reason = reason_named(reason, quoted)?;
            Said::Reason(reason, byte_index(units, &text, *index)?)
        }
        Answer::Reason(reason, None) => return Err(format!("states {reason} with no index")),
        _ => return Err("states no answer of a read".into()),
    };
    if let (false, Said::Accepted(value)) = (quoted, &expected) {
        if value.as_bytes() != text {
            return Err("states a field value that is not the text itself".into());
        }
    }
    let beside = if quoted { "\"" } else { " " };
    let around = larger(&text, beside, beside);
    for (entry, given) in handed(&text, units, &around) {
        let said = if quoted {
            let read = field::read_quoted_string(given);
            let agreed = match &read {
                Ok(value) => {
                    field::try_read_quoted_string(given).as_ref() == Some(value)
                        && field::is_quoted_string(given)
                }
                Err(_) => {
                    field::try_read_quoted_string(given).is_none()
                        && !field::is_quoted_string(given)
                }
            };
            if !agreed {
                return Err(format!("{entry}: the reads of a quoted string part"));
            }
            said_of(read.map(|value| value.into_owned()))
        } else {
            let read = field::read_field_value(given);
            let agreed = match &read {
                Ok(value) => {
                    field::try_read_field_value(given) == Some(*value)
                        && field::is_field_value(given)
                        && value.as_bytes() == given
                }
                Err(_) => {
                    field::try_read_field_value(given).is_none() && !field::is_field_value(given)
                }
            };
            if !agreed {
                return Err(format!("{entry}: the reads of a field value part"));
            }
            said_of(read.map(str::to_owned))
        };
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    Ok(Asking::Asked)
}

fn said_of(read: Result<String, FieldSyntaxError>) -> Said {
    match read {
        Ok(value) => Said::Accepted(value),
        Err(FieldSyntaxError { reason, index, .. }) => Said::Reason(reason_name(reason), index),
    }
}

fn reason_name(reason: FieldReason) -> &'static str {
    match reason {
        FieldReason::NoOpeningQuote => "NO_OPENING_QUOTE",
        FieldReason::UnclosedQuote => "UNCLOSED_QUOTE",
        FieldReason::QuotedPair => "QUOTED_PAIR",
        FieldReason::QuotedCharacter => "QUOTED_CHARACTER",
        FieldReason::AfterClosingQuote => "AFTER_CLOSING_QUOTE",
        FieldReason::LeadingWhitespace => "LEADING_WHITESPACE",
        FieldReason::TrailingWhitespace => "TRAILING_WHITESPACE",
        FieldReason::CrLfOrNul => "CR_LF_OR_NUL",
        FieldReason::Control => "CONTROL",
        FieldReason::BeyondAscii => "BEYOND_ASCII",
        other => panic!("{other:?} is no reason of the suite"),
    }
}

/// The reasons of `quoted-string`, or of `field-value`, as the hub's README lists them.
fn reason_named(name: &str, quoted: bool) -> Result<&'static str, String> {
    let known: &[&'static str] = if quoted {
        &[
            "NO_OPENING_QUOTE",
            "UNCLOSED_QUOTE",
            "QUOTED_PAIR",
            "QUOTED_CHARACTER",
            "AFTER_CLOSING_QUOTE",
        ]
    } else {
        &[
            "LEADING_WHITESPACE",
            "CR_LF_OR_NUL",
            "CONTROL",
            "BEYOND_ASCII",
            "TRAILING_WHITESPACE",
        ]
    };
    known
        .iter()
        .copied()
        .find(|known| *known == name)
        .ok_or(format!(
            "has the reason {name}, which this reader does not know of the format"
        ))
}

/// The writer: the value written into a text and into octets, which agree, and the check; a value
/// written quoted reads back to itself, and a refused one writes nothing and is refused at its
/// first character that no quoted string holds.
fn write(case: &Case) -> Result<Asking, String> {
    let Asked::Value(Value::String(value)) = &case.asked else {
        return Err("asks no value that is a text".into());
    };
    let mut text = String::from("before");
    let mut octets = b"before".to_vec();
    let into_text = field::write_token_or_quoted_string(&mut text, value);
    let into_octets = field::write_token_or_quoted_string(&mut octets, value);
    if into_text != into_octets
        || field::is_writable_token_or_quoted_string(value) != into_text.is_ok()
    {
        return Err(format!("the writes part: {into_text:?} {into_octets:?}"));
    }
    match (&case.answer, into_text) {
        (Answer::Written(written), Ok(())) => {
            if text != format!("before{written}") || octets != text.as_bytes() {
                return Err(format!("expected {written}, wrote {text}"));
            }
            if written.starts_with('"')
                && field::read_quoted_string(written).as_deref() != Ok(value)
            {
                return Err("the value written quoted does not read back to itself".into());
            }
            Ok(Asking::Asked)
        }
        (Answer::Reason(reason, None), Err(error)) if reason == "QUOTED_CHARACTER" => {
            let first = value
                .char_indices()
                .find(|&(_, c)| !matches!(c, '\t' | ' '..='~'))
                .map(|(at, _)| at);
            if error.reason != FieldReason::QuotedCharacter || Some(error.index) != first {
                return Err(format!("refused with {error:?}"));
            }
            if text != "before" || octets != b"before" {
                return Err("a refused write wrote".into());
            }
            Ok(Asking::Asked)
        }
        (Answer::Reason(reason, Some(_)), _) => Err(format!("states {reason} with an index")),
        (Answer::Reason(reason, None), _) if reason != "QUOTED_CHARACTER" => Err(format!(
            "has the reason {reason}, which this reader does not know of the writer"
        )),
        (Answer::Written(written), Err(error)) => {
            Err(format!("expected {written}, refused with {error:?}"))
        }
        (Answer::Reason(_, _), Ok(())) => Err(format!("expected a refusal, wrote {text}")),
        _ => Err("states no answer of a write".into()),
    }
}
