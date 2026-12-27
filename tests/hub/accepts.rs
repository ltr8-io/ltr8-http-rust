//! Asks the cases of `Accept` and of the list rule of the library: `list-elements`, `media-range`,
//! `accept`, `accept-text` and `accept-weight`. Each text is asked whole and as a slice of a larger
//! text chosen so that a read past either end would change the answer, with a character beyond
//! U+FFFF before it; and through every read of a format of the case's options, which agree.

use ltr8_http::{
    Accept, AcceptFormat, AcceptParserError, AcceptReason, Constraint, MediaRange, MediaTypeFormat,
    field,
};
use serde_json::{Map, Value};

use crate::fields::larger;
use crate::suite::{Answer, Asked, Case};
use crate::{Asking, byte_index};

/// The widest format, which writes every value a format of any options reads.
const WIDEST: AcceptFormat = match AcceptFormat::builder().max_length(8192).build() {
    Ok(format) => format,
    Err(_) => panic!("the widest format"),
};

pub fn judge(case: &Case) -> Result<Asking, String> {
    match case.format.as_str() {
        "list-elements" => list(case),
        "media-range" => read(case, false),
        "accept" => read(case, true),
        "accept-text" => text(case),
        "accept-weight" => weight(case),
        other => Err(format!("{other} is no format of Accept")),
    }
}

fn input(case: &Case) -> Result<&str, String> {
    match &case.asked {
        Asked::Text(text) => Ok(text),
        _ => Err("asks no text".into()),
    }
}

fn no_option(case: &Case) -> Result<(), String> {
    if case.options.is_empty() {
        Ok(())
    } else {
        Err(format!("is of {}, which has no option", case.format))
    }
}

/// The elements a walk of the list answers, as ranges of bytes.
fn elements(text: &[u8]) -> Vec<(usize, usize)> {
    field::list_elements(text)
        .map(|range| (range.start, range.end))
        .collect()
}

fn list(case: &Case) -> Result<Asking, String> {
    no_option(case)?;
    let text = input(case)?;
    let Answer::Accepted(Value::Array(stated), None) = &case.answer else {
        return Err("states no list of elements".into());
    };
    let mut expected = Vec::new();
    for element in stated {
        let Value::Object(members) = element else {
            return Err(format!("{element} is no element"));
        };
        if members.len() != 2 {
            return Err(format!(
                "{element} holds a member the contract does not name"
            ));
        }
        let at = |name: &str| -> Result<usize, String> {
            let index = members
                .get(name)
                .and_then(Value::as_u64)
                .ok_or(format!("{element} has no {name}"))?;
            byte_index(Some(text), text.as_bytes(), index as usize)
        };
        expected.push((at("from")?, at("to")?));
    }
    // A walk begun before the slice, or run past it, would find another element.
    let around = larger(text.as_bytes(), "a,", ",a");
    for (entry, said) in [
        ("a str", elements(text.as_bytes())),
        ("an owned text", elements(&text.to_owned().into_bytes())),
        (
            "a slice",
            elements(&around.0[around.1..around.1 + text.len()]),
        ),
    ] {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    Ok(Asking::Asked)
}

/// A media range as the suite states it.
#[derive(Debug, PartialEq, Clone)]
struct Shape {
    type_: String,
    subtype: String,
    parameters: Vec<(String, String)>,
    weight: u16,
}

/// What a read answers, in the suite's terms.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(Vec<Shape>),
    Reason(&'static str, usize),
    Constraint(&'static str),
}

fn shape_of(range: &MediaRange) -> Shape {
    Shape {
        type_: range.type_().to_owned(),
        subtype: range.subtype().to_owned(),
        parameters: range
            .parameters()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        weight: range.weight(),
    }
}

fn said_of(read: Result<Vec<MediaRange>, AcceptParserError>) -> Said {
    match read {
        Ok(ranges) => Said::Accepted(ranges.iter().map(shape_of).collect()),
        Err(AcceptParserError::Syntax { reason, index, .. }) => {
            Said::Reason(reason_name(reason), index)
        }
        Err(AcceptParserError::Length { constraint, .. }) => Said::Constraint(match constraint {
            Constraint::MinLength => "min_length",
            Constraint::MaxLength => "max_length",
            other => panic!("{other:?} is no constraint of Accept"),
        }),
        Err(other) => panic!("{other:?} is no refusal of the suite"),
    }
}

fn reason_name(reason: AcceptReason) -> &'static str {
    match reason {
        AcceptReason::NoSlash => "NO_SLASH",
        AcceptReason::TypeLength => "TYPE_LENGTH",
        AcceptReason::TypeCharacter => "TYPE_CHARACTER",
        AcceptReason::SubtypeLength => "SUBTYPE_LENGTH",
        AcceptReason::SubtypeCharacter => "SUBTYPE_CHARACTER",
        AcceptReason::TrailingWhitespace => "TRAILING_WHITESPACE",
        AcceptReason::Separator => "SEPARATOR",
        AcceptReason::ParameterName => "PARAMETER_NAME",
        AcceptReason::UnclosedQuote => "UNCLOSED_QUOTE",
        AcceptReason::QuotedPair => "QUOTED_PAIR",
        AcceptReason::QuotedCharacter => "QUOTED_CHARACTER",
        AcceptReason::NoValue => "NO_VALUE",
        AcceptReason::DuplicateParameter => "DUPLICATE_PARAMETER",
        AcceptReason::Weight => "WEIGHT",
        other => panic!("{other:?} is no reason of the suite"),
    }
}

/// The reasons of `accept` and `media-range`, as the hub's README lists them.
const REASONS: [&str; 14] = [
    "NO_SLASH",
    "TYPE_LENGTH",
    "TYPE_CHARACTER",
    "SUBTYPE_LENGTH",
    "SUBTYPE_CHARACTER",
    "TRAILING_WHITESPACE",
    "SEPARATOR",
    "PARAMETER_NAME",
    "UNCLOSED_QUOTE",
    "QUOTED_PAIR",
    "QUOTED_CHARACTER",
    "NO_VALUE",
    "DUPLICATE_PARAMETER",
    "WEIGHT",
];

/// A media range as the suite's `accepted` states it.
fn shape(value: &Value) -> Result<Shape, String> {
    let Value::Object(members) = value else {
        return Err(format!("{value} is no media range"));
    };
    if let Some(unknown) = members
        .keys()
        .find(|key| !matches!(key.as_str(), "type" | "subtype" | "parameters" | "weight"))
    {
        return Err(format!(
            "states the member {unknown}, which the contract does not name"
        ));
    }
    let text = |name: &str| -> Result<String, String> {
        match members.get(name) {
            Some(Value::String(text)) => Ok(text.clone()),
            Some(other) => Err(format!("{name} is {other}, no string")),
            None => Err(format!("states no {name}")),
        }
    };
    let Some(Value::Object(parameters)) = members.get("parameters") else {
        return Err("states no parameters, or they are no object".into());
    };
    let mut named = Vec::new();
    for (name, value) in parameters {
        match value {
            Value::String(value) => named.push((name.clone(), value.clone())),
            other => return Err(format!("the parameter {name} is {other}, no string")),
        }
    }
    let weight = members
        .get("weight")
        .and_then(Value::as_u64)
        .filter(|weight| *weight <= 1000)
        .ok_or("states no weight from 0 to 1000")?;
    Ok(Shape {
        type_: text("type")?,
        subtype: text("subtype")?,
        parameters: named,
        weight: weight as u16,
    })
}

/// How a case's options come out.
enum Made {
    Format(AcceptFormat),
    Refused,
    /// An option that a `u64` holds no value for, so that no program can give it.
    Unspeakable,
}

fn make(options: &Map<String, Value>) -> Result<Made, String> {
    let mut builder = AcceptFormat::builder();
    for (name, value) in options {
        if !matches!(name.as_str(), "min_length" | "max_length") {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
        let Ok(number) = u64::try_from(number) else {
            return Ok(Made::Unspeakable);
        };
        builder = if name == "min_length" {
            builder.min_length(number)
        } else {
            builder.max_length(number)
        };
    }
    Ok(builder.build().map_or(Made::Refused, Made::Format))
}

/// Every read of the format of a field or of a range, which agree; what `read` says is the answer.
fn ask(format: &AcceptFormat, text: &[u8], field: bool) -> Said {
    if !field {
        let read = format.read_media_range(text);
        let quiet = format.try_read_media_range(text);
        let valid = format.is_valid_media_range(text);
        let agreed = match &read {
            Ok(range) => quiet.as_ref() == Some(range) && valid,
            Err(_) => quiet.is_none() && !valid,
        };
        assert!(agreed, "the reads of the range {text:?} part");
        return said_of(read.map(|range| vec![range]));
    }
    let read = format.read(text);
    let quiet = format.try_read(text);
    let as_given = format.read_str(text);
    let quiet_given = format.try_read_str(text);
    let valid = format.is_valid(text);
    let agreed = match &read {
        Ok(accept) => {
            quiet.as_ref() == Some(accept)
                && as_given.is_ok_and(|given| given.as_bytes() == text)
                && quiet_given.is_some_and(|given| given.as_bytes() == text)
                && valid
        }
        Err(error) => {
            quiet.is_none() && as_given.err() == Some(*error) && quiet_given.is_none() && !valid
        }
    };
    assert!(agreed, "the reads of the field {text:?} part");
    said_of(read.map(|accept| accept.ranges().to_vec()))
}

fn read(case: &Case, field: bool) -> Result<Asking, String> {
    let format = match (make(&case.options)?, &case.answer) {
        (Made::Format(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Format(format), _) => format,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    let text = input(case)?;
    let expected = match &case.answer {
        Answer::Accepted(value, None) => Said::Accepted(if field {
            let Value::Array(ranges) = value else {
                return Err(format!("{value} is no list of ranges"));
            };
            ranges.iter().map(shape).collect::<Result<_, _>>()?
        } else {
            vec![shape(value)?]
        }),
        Answer::Accepted(_, Some(_)) => {
            return Err("states a written text of a format that writes nothing".into());
        }
        Answer::Reason(reason, Some(index)) => Said::Reason(
            REASONS
                .into_iter()
                .find(|known| known == reason)
                .ok_or(format!(
                    "has the reason {reason}, which this reader does not know"
                ))?,
            byte_index(Some(text), text.as_bytes(), *index)?,
        ),
        Answer::Reason(reason, None) => return Err(format!("states {reason} with no index")),
        Answer::Constraint(name) if name == "min_length" || name == "max_length" => {
            Said::Constraint(if name == "min_length" {
                "min_length"
            } else {
                "max_length"
            })
        }
        Answer::Constraint(name) => {
            return Err(format!(
                "has the constraint {name}, which this reader does not know"
            ));
        }
        _ => return Err("states no answer to a read".into()),
    };
    let around = larger(text.as_bytes(), "z", "z");
    let mut said = vec![
        ("bytes", ask(&format, text.as_bytes(), field)),
        (
            "an owned text",
            ask(&format, &text.to_owned().into_bytes(), field),
        ),
        (
            "a slice",
            ask(&format, &around.0[around.1..around.1 + text.len()], field),
        ),
    ];
    if case.options.is_empty() {
        let standard = AcceptFormat::STANDARD;
        if AcceptFormat::builder().build() != Ok(standard) || AcceptFormat::default() != standard {
            return Err("a format of no option is not the format of the plain reads".into());
        }
        said.push((
            "the standard format",
            ask(&standard, text.as_bytes(), field),
        ));
        said.push((
            "from_str",
            if field {
                said_of(
                    text.parse::<Accept>()
                        .map(|accept| accept.ranges().to_vec()),
                )
            } else {
                said_of(text.parse::<MediaRange>().map(|range| vec![range]))
            },
        ));
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if let Said::Accepted(_) = expected {
        written(&format, text, field)?;
    }
    Ok(Asking::Asked)
}

/// The write rule: what the format reads it writes, to a text it reads back to an equal value,
/// but where a length judges the canonical spelling; a refused write writes nothing. The text as
/// given goes both ways.
fn written(format: &AcceptFormat, text: &str, field: bool) -> Result<(), String> {
    let mut sink = String::from("before");
    let mut octets = b"before".to_vec();
    let (answer, into_octets, writable, canonical) = if field {
        let accept = format.read(text).map_err(|e| e.to_string())?;
        let answer = format.write(&mut sink, &accept);
        (
            answer,
            format.write(&mut octets, &accept),
            format.is_writable(&accept),
            accept.to_string(),
        )
    } else {
        let range = format.read_media_range(text).map_err(|e| e.to_string())?;
        let answer = format.write_media_range(&mut sink, &range);
        (
            answer,
            format.write_media_range(&mut octets, &range),
            format.is_writable_media_range(&range),
            range.to_string(),
        )
    };
    if answer != into_octets || writable != answer.is_ok() {
        return Err(format!("the writes part: {answer:?} {into_octets:?}"));
    }
    let count = canonical.len() as u64;
    match answer {
        Ok(()) => {
            if sink != format!("before{canonical}") || octets != sink.as_bytes() {
                return Err(format!("the format wrote {sink}, not {canonical}"));
            }
        }
        Err(AcceptParserError::Length {
            constraint,
            count: counted,
            bound,
            ..
        }) => {
            let outside = match constraint {
                Constraint::MinLength => count < bound,
                Constraint::MaxLength => count > bound && field,
                _ => false,
            };
            if !outside || counted != count || sink != "before" || octets != b"before" {
                return Err(format!(
                    "a write was refused for {constraint:?} of {counted}, of {count} code points"
                ));
            }
        }
        Err(other) => return Err(format!("the format refused to write: {other:?}")),
    }
    // The canonical text reads back to the same value, by the widest format.
    let same = if field {
        let accept = format.read(text).map_err(|e| e.to_string())?;
        WIDEST.read(&canonical).as_ref() == Ok(&accept) && accept.to_string() == canonical
    } else {
        let range = format.read_media_range(text).map_err(|e| e.to_string())?;
        canonical.len() <= text.len() && WIDEST.read_media_range(&canonical).as_ref() == Ok(&range)
    };
    if !same {
        return Err(format!(
            "the canonical text {canonical} reads as another value"
        ));
    }
    if field {
        let mut again = String::new();
        format
            .write_str(&mut again, text)
            .map_err(|e| format!("write_str: {e:?}"))?;
        if again != text || !format.is_writable_str(text) {
            return Err("write_str wrote another text".into());
        }
    }
    Ok(())
}

fn text(case: &Case) -> Result<Asking, String> {
    no_option(case)?;
    let text = input(case)?;
    let Answer::Accepted(Value::String(expected), None) = &case.answer else {
        return Err("states no canonical text".into());
    };
    let accept = AcceptFormat::STANDARD
        .read(text)
        .map_err(|e| format!("the field is refused: {e:?}"))?;
    let around = larger(text.as_bytes(), "z", "z");
    let ranged = AcceptFormat::STANDARD
        .read(&around.0[around.1..around.1 + text.len()])
        .map_err(|e| format!("the field of a slice is refused: {e:?}"))?;
    let mut written = String::new();
    WIDEST
        .write(&mut written, &accept)
        .map_err(|e| format!("the write is refused: {e:?}"))?;
    for (entry, said) in [
        ("Display", accept.to_string()),
        ("Display of a slice", ranged.to_string()),
        ("write", written),
    ] {
        if said != *expected {
            return Err(format!("{entry}: expected {expected}, wrote {said}"));
        }
    }
    if WIDEST.read(expected).as_ref() != Ok(&accept) {
        return Err("the canonical text reads as another field".into());
    }
    Ok(Asking::Asked)
}

fn weight(case: &Case) -> Result<Asking, String> {
    no_option(case)?;
    let Asked::Value(Value::Object(value)) = &case.asked else {
        return Err("asks no value of a field and a media type".into());
    };
    if value.len() != 2 {
        return Err("the value holds a member the contract does not name".into());
    }
    let member = |name: &str| -> Result<&str, String> {
        value
            .get(name)
            .and_then(Value::as_str)
            .ok_or(format!("the value has no text {name}"))
    };
    let (field, media_type) = (member("accept")?, member("media_type")?);
    let Answer::Written(expected) = &case.answer else {
        return Err("states no weight written".into());
    };
    let media_type = MediaTypeFormat::STANDARD
        .read(media_type)
        .map_err(|e| format!("the media type is refused: {e:?}"))?;
    let around = larger(field.as_bytes(), "z", "z");
    for (entry, read) in [
        ("a field", AcceptFormat::STANDARD.read(field)),
        (
            "a slice",
            AcceptFormat::STANDARD.read(&around.0[around.1..around.1 + field.len()]),
        ),
    ] {
        let accept = read.map_err(|e| format!("{entry}: the field is refused: {e:?}"))?;
        let weight = accept.weight(&media_type).to_string();
        if weight != *expected {
            return Err(format!("{entry}: expected {expected}, weighed {weight}"));
        }
    }
    Ok(Asking::Asked)
}
