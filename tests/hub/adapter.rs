//! What ltr8-http states to the shared reader of case format version 3: its eighteen formats, how
//! each is made from a case's options, every entry point of each, its values both ways, its
//! refusals, and the figures of a run of the hub's suite. This is the one file of the suite's
//! reader that names the library.

use std::any::type_name;
use std::borrow::Cow;
use std::str::FromStr;

use ltr8_http::{
    Accept, AcceptFormat, AcceptParserError, AcceptReason, BuildError, Constraint, FieldReason,
    FieldSyntaxError, MediaRange, MediaType, MediaTypeFormat, MediaTypeParserError, Reason, field,
    is_media_type_name,
};
use serde_json::{Map, Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Member, Options, Pin, PortError, Refusal,
    Said, Section, Shape, Sure, Unstated, WriteEntry, WriteText, boolean_shape, handing,
    integer_shape, text_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};

// Each format's `STANDARD` is a `const` item, which these compile only where it is.
const _: MediaTypeFormat<'static> = MediaTypeFormat::STANDARD;
const _: AcceptFormat = AcceptFormat::STANDARD;

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-http",
        source: &["src"],
        crate_name: "ltr8_http",
        variable: "LTR8_HUB_HTTP",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![
            media_type(),
            restricted_name(),
            tchar(),
            ows_char(),
            token(),
            field_name(),
            token_end(),
            token_start(),
            ows_end(),
            ows_start(),
            quoted_string(),
            token_or_quoted_string(),
            field_value(),
            list_elements(),
            media_range(),
            accept(),
            accept_text(),
            accept_weight(),
        ],
        declared: vec![(
            "lone_surrogates",
            "a Rust string is UTF-8, and a read of octets takes bytes, and neither holds a lone \
             surrogate",
        )],
        own: vec![],
        sections: vec![
            (
                "The formats",
                Section::Nothing(
                    "its tables name the eighteen formats, what each reads and the keys of \
                     `accepted`, which the reader holds through the listing and each value it \
                     compares",
                ),
            ),
            (
                "The reasons",
                Section::Nothing(
                    "its tables are read as tables of names and held to the listing both ways; \
                     its order of judgement and its indexes are the cases' answers",
                ),
            ),
            (
                "The options",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its tables name the cases that rest on a choice, each judged by its stated \
                     answer as every case is",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![(
            "field",
            "the module of the field grammar, whose functions the formats from tchar to \
             list-elements ask",
        )],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![
            (
                "the Display of a media type, the value's own writer, of the value cases the run \
                 declines it of",
                "the_canonical_text_quotes_what_is_no_token, in tests/value.rs",
            ),
            (
                "the Display of a range and of a field, the value's own writer, of the value cases \
                 the run declines it of",
                "a_field_is_written_in_its_canonical_text, in tests/accept.rs",
            ),
            (
                "write_parts of a text as a read hands it, its whitespace and quoting kept, where \
                 the run asks it of the canonical text alone",
                "a_text_is_written_by_its_parts_where_a_read_hands_them, in tests/format.rs",
            ),
        ],
        value_members: vec![
            (
                "MediaType",
                &[
                    ("type_", Member::Asked),
                    ("subtype", Member::Asked),
                    ("suffix", Member::Asked),
                    ("parameters", Member::Asked),
                    (
                        "parameter",
                        Member::Unasked(
                            "a parameter found by its name, which no case states; tests/value.rs \
                             holds it",
                        ),
                    ),
                ],
            ),
            (
                "MediaRange",
                &[
                    ("type_", Member::Asked),
                    ("subtype", Member::Asked),
                    ("parameters", Member::Asked),
                    ("weight", Member::Asked),
                    (
                        "parameter",
                        Member::Unasked(
                            "a parameter found by its name, which no case states; tests/accept.rs \
                             holds it",
                        ),
                    ),
                    (
                        "matches",
                        Member::Unasked(
                            "whether a range matches a media type, which no case states alone; \
                             tests/accept.rs holds it",
                        ),
                    ),
                ],
            ),
        ],
    }
}

fn reason_name(reason: Reason) -> &'static str {
    match reason {
        Reason::NoSlash => "NO_SLASH",
        Reason::MediaRange => "MEDIA_RANGE",
        Reason::TypeLength => "TYPE_LENGTH",
        Reason::TypeCharacter => "TYPE_CHARACTER",
        Reason::SubtypeLength => "SUBTYPE_LENGTH",
        Reason::SubtypeCharacter => "SUBTYPE_CHARACTER",
        Reason::TrailingWhitespace => "TRAILING_WHITESPACE",
        Reason::Separator => "SEPARATOR",
        Reason::ParameterName => "PARAMETER_NAME",
        Reason::UnclosedQuote => "UNCLOSED_QUOTE",
        Reason::QuotedPair => "QUOTED_PAIR",
        Reason::QuotedCharacter => "QUOTED_CHARACTER",
        Reason::NoValue => "NO_VALUE",
        Reason::DuplicateParameter => "DUPLICATE_PARAMETER",
        _ => "a reason this adapter does not know",
    }
}

fn accept_reason_name(reason: AcceptReason) -> &'static str {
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
        _ => "a reason this adapter does not know",
    }
}

fn field_reason_name(reason: FieldReason) -> &'static str {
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
        _ => "a reason this adapter does not know",
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::AllowParameters => "allow_parameters",
        Constraint::Types => "types",
        Constraint::Suffixes => "suffixes",
        _ => "a constraint this adapter does not know",
    }
}

impl PortError for MediaTypeParserError {
    fn said(&self) -> Said {
        match *self {
            MediaTypeParserError::Syntax { reason, index, .. } => {
                let said = Said::new(Kind::Syntax, reason_name(reason));
                match index {
                    Some(index) => said.index(index),
                    None => said,
                }
            }
            MediaTypeParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            MediaTypeParserError::Constraint { constraint, .. } => {
                Said::new(Kind::Constraint, constraint_name(constraint))
            }
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

impl PortError for AcceptParserError {
    fn said(&self) -> Said {
        match *self {
            AcceptParserError::Syntax { reason, index, .. } => {
                Said::new(Kind::Syntax, accept_reason_name(reason)).index(index)
            }
            AcceptParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

impl PortError for FieldSyntaxError {
    fn said(&self) -> Said {
        Said::new(Kind::Syntax, field_reason_name(self.reason)).index(self.index)
    }
}

/// The rows of an error type's variants, each with its kind.
fn refusals(type_name: &'static str, rows: &[(Kind, &'static str)]) -> Vec<Refusal> {
    rows.iter()
        .map(|(kind, variant)| Refusal {
            kind: *kind,
            type_name,
            variant,
            names: &[],
            stands: false,
        })
        .collect()
}

fn made<F>(built: Result<F, BuildError>) -> Made<F> {
    match built {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of(&error)),
    }
}

/// The options of a case as the library's two formats take them.
#[derive(Debug, Default, Clone)]
struct Opts {
    min_length: Option<u64>,
    max_length: Option<u64>,
    allow_parameters: Option<bool>,
    types: Option<Vec<String>>,
    suffixes: Option<Vec<String>>,
}

const UNSTATED: Unstated = Unstated::BelowZero { ty: "u64" };

/// The options read, or none where a length is below 0, which no `u64` of the library's holds.
fn opts(options: Option<&Options>) -> Option<Opts> {
    let mut out = Opts::default();
    for (name, value) in options.into_iter().flatten() {
        let count = || -> Option<Option<u64>> {
            let n = value
                .as_i64()
                .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
            u64::try_from(n).ok().map(Some)
        };
        let names = || -> Option<Vec<String>> {
            let list = value
                .as_array()
                .unwrap_or_else(|| panic!("{name} is {value}, no array"));
            Some(
                list.iter()
                    .map(|n| {
                        n.as_str()
                            .unwrap_or_else(|| panic!("{name} holds {n}, no text"))
                            .to_string()
                    })
                    .collect(),
            )
        };
        match name.as_str() {
            "min_length" => out.min_length = count()?,
            "max_length" => out.max_length = count()?,
            "allow_parameters" => {
                out.allow_parameters = Some(
                    value
                        .as_bool()
                        .unwrap_or_else(|| panic!("{name} is {value}, no boolean")),
                )
            }
            "types" => out.types = names(),
            "suffixes" => out.suffixes = names(),
            other => panic!("the option {other} is none this adapter knows"),
        }
    }
    Some(out)
}

/// A list of names, leaked so that the format is of `'static` lifetime: a run of the suite is
/// short.
fn leaked(names: &[String]) -> &'static [&'static str] {
    let names: Vec<&'static str> = names
        .iter()
        .map(|n| &*Box::leak(n.clone().into_boxed_str()))
        .collect();
    Vec::leak(names)
}

fn make_media_type(options: Option<&Options>) -> Made<MediaTypeFormat<'static>> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let mut b = MediaTypeFormat::builder();
    if let Some(n) = o.min_length {
        b = b.min_length(n);
    }
    if let Some(n) = o.max_length {
        b = b.max_length(n);
    }
    if let Some(allow) = o.allow_parameters {
        b = b.allow_parameters(allow);
    }
    if let Some(names) = &o.types {
        b = b.types(leaked(names));
    }
    if let Some(names) = &o.suffixes {
        b = b.suffixes(leaked(names));
    }
    made(b.build())
}

fn make_accept(options: Option<&Options>) -> Made<AcceptFormat> {
    let Some(o) = opts(options) else {
        return Made::Unstated(UNSTATED);
    };
    let mut b = AcceptFormat::builder();
    if let Some(n) = o.min_length {
        b = b.min_length(n);
    }
    if let Some(n) = o.max_length {
        b = b.max_length(n);
    }
    made(b.build())
}

/// The formats of the widest length and no other option, which read a value's canonical text.
fn widest_media_type() -> MediaTypeFormat<'static> {
    MediaTypeFormat::builder()
        .max_length(8192)
        .build()
        .expect("a format of one option")
}

fn widest_accept() -> AcceptFormat {
    AcceptFormat::builder()
        .max_length(8192)
        .build()
        .expect("a format of one option")
}

/// A text of the value, of a field the hub states.
fn text_of(value: &Json, name: &str) -> Result<String, &'static str> {
    value
        .get(name)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or("a field of the value is missing or no text")
}

/// The canonical text of a media type's parts as the hub states them, its parameters in the order
/// of their names, each value written as the library writes a parameter's.
fn canonical(value: &Json, weight: Option<u64>) -> Result<String, &'static str> {
    let mut text = format!("{}/{}", text_of(value, "type")?, text_of(value, "subtype")?);
    let parameters = value
        .get("parameters")
        .and_then(Json::as_object)
        .ok_or("the parameters are missing or no object")?;
    let mut names: Vec<&String> = parameters.keys().collect();
    names.sort();
    for name in names {
        let v = parameters[name]
            .as_str()
            .ok_or("a parameter's value is no text")?;
        text.push(';');
        text.push_str(name);
        text.push('=');
        field::write_token_or_quoted_string(&mut text, v)
            .map_err(|_| "a parameter's value that no quoted string holds")?;
    }
    if let Some(w) = weight.filter(|w| *w != 1000) {
        let digits = format!("{:03}", w);
        let digits = digits.trim_end_matches('0');
        text.push_str(";q=0.");
        text.push_str(digits);
        if digits.is_empty() {
            text.pop();
        }
    }
    Ok(text)
}

const BEYOND: &str = "a value whose canonical text is longer than 8,192 code points, the upper \
                      bound of max_length: the port's value is made only by a read, which no \
                      format reads";

fn media_type_of(value: &Json) -> Result<MediaType, &'static str> {
    let text = canonical(value, None)?;
    widest_media_type().read(&text).map_err(|e| match e {
        MediaTypeParserError::Length { .. } => BEYOND,
        _ => "a value the format of the widest length reads not",
    })
}

fn range_text(value: &Json) -> Result<String, &'static str> {
    let weight = value
        .get("weight")
        .and_then(Json::as_u64)
        .ok_or("the weight is missing or no integer")?;
    canonical(value, Some(weight))
}

fn accept_failed(e: AcceptParserError) -> &'static str {
    match e {
        AcceptParserError::Length { .. } => BEYOND,
        _ => "a value the format of the widest length reads not",
    }
}

fn media_range_of(value: &Json) -> Result<MediaRange, &'static str> {
    let text = range_text(value)?;
    widest_accept()
        .read_media_range(&text)
        .map_err(accept_failed)
}

fn accept_of(value: &Json) -> Result<Accept, &'static str> {
    let ranges = value.as_array().ok_or("an Accept that is no array")?;
    let texts: Vec<String> = ranges.iter().map(range_text).collect::<Result<_, _>>()?;
    widest_accept()
        .read(&texts.join(", "))
        .map_err(accept_failed)
}

fn parameters_json<'a>(parameters: impl Iterator<Item = (&'a str, &'a str)>) -> Json {
    let mut map = Map::new();
    for (name, value) in parameters {
        map.insert(name.to_string(), Value::String(value.to_string()));
    }
    Value::Object(map)
}

fn media_type_fields(v: &MediaType) -> Json {
    let mut fields = json!({
        "type": v.type_(),
        "subtype": v.subtype(),
        "parameters": parameters_json(v.parameters()),
    });
    if let Some(suffix) = v.suffix() {
        fields["suffix"] = Value::String(suffix.to_string());
    }
    fields
}

fn range_fields(v: &MediaRange) -> Json {
    json!({
        "type": v.type_(),
        "subtype": v.subtype(),
        "parameters": parameters_json(v.parameters()),
        "weight": v.weight(),
    })
}

fn accept_fields(v: &Accept) -> Json {
    Value::Array(v.ranges().iter().map(range_fields).collect())
}

/// The canonical text of a field read, as the format of the widest length writes it.
fn accept_text_fields(v: &Accept) -> Json {
    let mut text = String::new();
    match widest_accept().write(&mut text, v) {
        Ok(()) => Value::String(text),
        Err(_) => json!("a field the format of the widest length writes not"),
    }
}

/// The parts a media type's value function is handed, as the hub states the value: its type and
/// subtype cut from the text at the two indexes it is handed, and its parameters and suffix as
/// the format of the widest length reads the text.
fn media_type_parts(text: &str, slash: usize, subtype_end: usize) -> Json {
    let (Some(type_), Some(subtype)) = (text.get(..slash), text.get(slash + 1..subtype_end)) else {
        return json!("the value function was handed indexes outside its text");
    };
    match widest_media_type().read(text) {
        Ok(read) => {
            let mut fields = media_type_fields(&read);
            fields["type"] = Value::String(type_.to_ascii_lowercase());
            fields["subtype"] = Value::String(subtype.to_ascii_lowercase());
            fields
        }
        Err(_) => json!("the value function was handed a text that is no media type"),
    }
}

/// A byte index of a text as the hub counts it, in code points; past every index where the byte
/// is inside a character.
fn points(text: &[u8], at: usize) -> usize {
    text.get(..at)
        .and_then(|head| std::str::from_utf8(head).ok())
        .map_or(usize::MAX, |head| head.chars().count())
}

fn whether_of(value: &Json) -> Result<bool, &'static str> {
    value.as_bool().ok_or("no boolean")
}

fn whether_fields(v: &bool) -> Json {
    json!(v)
}

fn index_of(value: &Json) -> Result<usize, &'static str> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("no index")
}

fn index_fields(v: &usize) -> Json {
    json!(v)
}

fn string_of(value: &Json) -> Result<String, &'static str> {
    value.as_str().map(str::to_string).ok_or("no text")
}

// A `String` is the value the hub states, and these take it as the reader hands it.
#[allow(clippy::ptr_arg)]
fn string_fields(v: &String) -> Json {
    json!(v)
}

fn elements_of(value: &Json) -> Result<Vec<(usize, usize)>, &'static str> {
    let list = value.as_array().ok_or("no array")?;
    list.iter()
        .map(|e| {
            let at = |k: &str| e.get(k).and_then(Json::as_u64).map(|n| n as usize);
            Ok((at("from").ok_or("no from")?, at("to").ok_or("no to")?))
        })
        .collect()
}

// A `Vec` is the value of the list, and this takes it as the reader hands it.
#[allow(clippy::ptr_arg)]
fn elements_fields(v: &Vec<(usize, usize)>) -> Json {
    Value::Array(
        v.iter()
            .map(|(from, to)| json!({"from": from, "to": to}))
            .collect(),
    )
}

/// The elements of a list, each range in code points.
fn elements_in(
    text: &[u8],
    ranges: impl Iterator<Item = std::ops::Range<usize>>,
) -> Vec<(usize, usize)> {
    ranges
        .map(|r| (points(text, r.start), points(text, r.end)))
        .collect()
}

fn one(text: &str) -> char {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c,
        _ => panic!(
            "a case of one code point holds {} of them",
            text.chars().count()
        ),
    }
}

fn plain(options: Option<&Options>) -> Made<()> {
    if let Some(name) = options.into_iter().flatten().map(|(n, _)| n).next() {
        panic!("the option {name} is none a function of the field grammar takes");
    }
    Made::Format(())
}

fn text_listing(
    options: &[(&'static str, Shape)],
    reasons: &[(&'static str, bool)],
    constraints: &[&'static str],
) -> Listing {
    Listing {
        options: options.to_vec(),
        reasons: reasons.to_vec(),
        constraints: constraints.to_vec(),
        reads_text: true,
        ..Listing::default()
    }
}

fn names_shape(value: &Json) -> bool {
    value
        .as_array()
        .is_some_and(|names| names.iter().all(Json::is_string))
}

fn object_shape(value: &Json) -> bool {
    value.is_object()
}

fn array_shape(value: &Json) -> bool {
    value.is_array()
}

const LENGTHS: [(&str, Shape); 2] = [("min_length", integer_shape), ("max_length", integer_shape)];

const MEDIA_TYPE_REASONS: [(&str, bool); 14] = [
    ("NO_SLASH", false),
    ("MEDIA_RANGE", true),
    ("TYPE_LENGTH", true),
    ("TYPE_CHARACTER", true),
    ("SUBTYPE_LENGTH", true),
    ("SUBTYPE_CHARACTER", true),
    ("TRAILING_WHITESPACE", true),
    ("SEPARATOR", true),
    ("PARAMETER_NAME", true),
    ("UNCLOSED_QUOTE", true),
    ("QUOTED_PAIR", true),
    ("QUOTED_CHARACTER", true),
    ("NO_VALUE", true),
    ("DUPLICATE_PARAMETER", true),
];

const ACCEPT_REASONS: [(&str, bool); 14] = [
    ("NO_SLASH", true),
    ("TYPE_LENGTH", true),
    ("TYPE_CHARACTER", true),
    ("SUBTYPE_LENGTH", true),
    ("SUBTYPE_CHARACTER", true),
    ("TRAILING_WHITESPACE", true),
    ("SEPARATOR", true),
    ("PARAMETER_NAME", true),
    ("UNCLOSED_QUOTE", true),
    ("QUOTED_PAIR", true),
    ("QUOTED_CHARACTER", true),
    ("NO_VALUE", true),
    ("DUPLICATE_PARAMETER", true),
    ("WEIGHT", true),
];

// What the README's sections on a read of a range set on each side of a text, so that a read past
// either end changes the answer: a character beyond U+FFFF before, and then a `tchar` about a run
// of them, a space about whitespace and a field value, a `"` about a quoted string, a range's
// character about a range and a field, and a `,` and a letter about a list.
const TCHARS: [(&str, &str); 1] = [("\u{10000}a", "a")];
const SPACES: [(&str, &str); 1] = [("\u{10000} ", " ")];
const QUOTES: [(&str, &str); 1] = [("\u{10000}\"", "\"")];
const RANGED: [(&str, &str); 1] = [("\u{10000}z", "z")];
const LISTED: [(&str, &str); 1] = [("\u{10000}a,", ",a")];

/// The accessors and the builder of a format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

fn made_members(names: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    names.iter().map(|m| (*m, MADE_BY)).collect()
}

/// The reads of a format whose reads are `read`, `try_read`, `read_str`, `try_read_str` and
/// `is_valid`, of a text and of octets.
macro_rules! reads {
    ($fields:expr) => {
        vec![
            asks!(read_str, $fields => |f, t| f.read(t)),
            asks!(read_octets, $fields => |f, t| f.read(t)),
            asks!(quiet_str, $fields => |f, t| f.try_read(t)),
            asks!(quiet_octets, $fields => |f, t| f.try_read(t)),
            asks!(check_str => |f, t| f.is_valid(t)),
            asks!(check_octets => |f, t| f.is_valid(t)),
            asks!(borrowed_str => |f, t| f.read_str(t)),
            asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
            asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
            asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
        ]
    };
}

fn media_type() -> Box<dyn Asks> {
    let options = [
        ("min_length", integer_shape as Shape),
        ("max_length", integer_shape),
        ("allow_parameters", boolean_shape),
        ("types", names_shape),
        ("suffixes", names_shape),
    ];
    let mut l = text_listing(
        &options,
        &MEDIA_TYPE_REASONS,
        &[
            "min_length",
            "max_length",
            "allow_parameters",
            "types",
            "suffixes",
        ],
    );
    l.value = Some(object_shape);
    l.writes = true;
    l.writes_value = true;
    let mut f = Format::new(
        "media-type",
        l,
        make_media_type,
        media_type_of,
        media_type_fields,
    );
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", MediaTypeFormat::STANDARD));
    f.rebuilt = Some(|f| {
        let mut b = MediaTypeFormat::builder()
            .min_length(f.min_length())
            .max_length(f.max_length())
            .allow_parameters(f.allow_parameters());
        if let Some(names) = f.types() {
            b = b.types(names);
        }
        if let Some(names) = f.suffixes() {
            b = b.suffixes(names);
        }
        b.build().expect("the options of a format make it again")
    });
    f.reads = reads!(media_type_fields);
    f.reads.push(
        asks!(by_value_str(Handed::Text) => |f, t, k| f.read_value(t, |text, slash, end| {
            k(handing(media_type_parts(text, slash, end), text.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(by_value_octets(Handed::Text) => |f, t, k| f.read_value(t, |text, slash, end| {
            k(handing(media_type_parts(text, slash, end), text.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_str(Handed::Text) => |f, t, k| f.try_read_value(t, |text, slash, end| {
            k(handing(media_type_parts(text, slash, end), text.as_bytes()))
        })),
    );
    f.reads.push(
        asks!(quiet_by_value_octets(Handed::Text) => |f, t, k| f.try_read_value(t, |text, slash, end| {
            k(handing(media_type_parts(text, slash, end), text.as_bytes()))
        })),
    );
    f.reads
        .push(asks!(read_str, media_type_fields => |f, t| MediaType::from_str(t)).standard_only());
    let write: WriteEntry<MediaTypeFormat<'static>, MediaType> =
        asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    // The parts are those of the canonical text, since a value case states a value and no text a
    // read would hand: a write of a text as given, its whitespace and quoting kept, is held by
    // `a_text_is_written_by_its_parts_where_a_read_hands_them` (`port_tests`).
    type Parts = (String, usize, usize);
    let parts: fn(&MediaType) -> Option<Parts> = |v| {
        let slash = v.type_().len();
        Some((v.to_string(), slash, slash + 1 + v.subtype().len()))
    };
    let write: WriteEntry<MediaTypeFormat<'static>, MediaType> =
        asks!(parts parts => |f, p, s| f.write_parts(s, &p.0, p.1, p.2));
    f.writes
        .push(asks!(check write, parts parts => |f, p| f.is_writable_parts(&p.0, p.1, p.2)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<MediaTypeFormat<'static>> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals(
        "MediaTypeParserError",
        &[
            (Kind::Syntax, "Syntax"),
            (Kind::Constraint, "Length"),
            (Kind::Constraint, "Constraint"),
        ],
    );
    f.unasked = made_members(&[
        "builder",
        "min_length",
        "max_length",
        "allow_parameters",
        "types",
        "suffixes",
    ]);
    f.reaches = vec![
        "MediaTypeFormatBuilder",
        "MediaType",
        "Parameters",
        "BuildError",
        "Sink",
        "Reason",
        "Constraint",
    ];
    Box::new(f)
}

fn restricted_name() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(boolean_shape);
    l.answers_whether = true;
    let mut f = Format::new("restricted-name", l, plain, whether_of, whether_fields);
    f.reads
        .push(asks!(check_str => |f, t| is_media_type_name(t)));
    f.reads
        .push(asks!(check_octets => |f, t| is_media_type_name(t)));
    Box::new(f)
}

fn tchar() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(boolean_shape);
    l.answers_whether = true;
    let mut f = Format::new("tchar", l, plain, whether_of, whether_fields);
    f.reads
        .push(asks!(check_str => |f, t| field::is_tchar(one(t))));
    Box::new(f)
}

fn ows_char() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(boolean_shape);
    l.answers_whether = true;
    let mut f = Format::new("ows-char", l, plain, whether_of, whether_fields);
    f.reads
        .push(asks!(check_str => |f, t| field::is_ows_char(one(t))));
    Box::new(f)
}

fn token() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(boolean_shape);
    l.answers_whether = true;
    let mut f = Format::new("token", l, plain, whether_of, whether_fields);
    f.reads.push(asks!(check_str => |f, t| field::is_token(t)));
    f.reads
        .push(asks!(check_octets => |f, t| field::is_token(t)));
    f.around = TCHARS.to_vec();
    Box::new(f)
}

fn field_name() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(boolean_shape);
    l.answers_whether = true;
    let mut f = Format::new("field-name", l, plain, whether_of, whether_fields);
    f.reads
        .push(asks!(check_str => |f, t| field::is_field_name(t)));
    f.reads
        .push(asks!(check_octets => |f, t| field::is_field_name(t)));
    f.around = TCHARS.to_vec();
    Box::new(f)
}

fn run_listing() -> Listing {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(integer_shape);
    l
}

fn token_end() -> Box<dyn Asks> {
    let mut f = Format::new("token-end", run_listing(), plain, index_of, index_fields);
    f.reads
        .push(asks!(read_str, index_fields => |f, t| field::token_end(t)
        .sure()
        .map(|at| points(t.as_bytes(), at))));
    f.reads.push(
        asks!(read_octets, index_fields => |f, t| field::token_end(t)
        .sure()
        .map(|at| points(t, at))),
    );
    f.around = TCHARS.to_vec();
    Box::new(f)
}

fn token_start() -> Box<dyn Asks> {
    let mut f = Format::new("token-start", run_listing(), plain, index_of, index_fields);
    f.reads
        .push(asks!(read_str, index_fields => |f, t| field::token_start(t)
        .sure()
        .map(|at| points(t.as_bytes(), at))));
    f.reads.push(
        asks!(read_octets, index_fields => |f, t| field::token_start(t)
        .sure()
        .map(|at| points(t, at))),
    );
    f.around = TCHARS.to_vec();
    Box::new(f)
}

fn ows_end() -> Box<dyn Asks> {
    let mut f = Format::new("ows-end", run_listing(), plain, index_of, index_fields);
    f.reads
        .push(asks!(read_str, index_fields => |f, t| field::ows_end(t)
        .sure()
        .map(|at| points(t.as_bytes(), at))));
    f.reads
        .push(asks!(read_octets, index_fields => |f, t| field::ows_end(t)
        .sure()
        .map(|at| points(t, at))));
    f.around = SPACES.to_vec();
    Box::new(f)
}

fn ows_start() -> Box<dyn Asks> {
    let mut f = Format::new("ows-start", run_listing(), plain, index_of, index_fields);
    f.reads
        .push(asks!(read_str, index_fields => |f, t| field::ows_start(t)
        .sure()
        .map(|at| points(t.as_bytes(), at))));
    f.reads.push(
        asks!(read_octets, index_fields => |f, t| field::ows_start(t)
        .sure()
        .map(|at| points(t, at))),
    );
    f.around = SPACES.to_vec();
    Box::new(f)
}

const FIELD_ERROR: [(Kind, &str); 1] = [(Kind::Syntax, "FieldSyntaxError")];

fn quoted_string() -> Box<dyn Asks> {
    let mut l = text_listing(
        &[],
        &[
            ("NO_OPENING_QUOTE", true),
            ("UNCLOSED_QUOTE", true),
            ("QUOTED_PAIR", true),
            ("QUOTED_CHARACTER", true),
            ("AFTER_CLOSING_QUOTE", true),
        ],
        &[],
    );
    l.value = Some(text_shape);
    let mut f = Format::new("quoted-string", l, plain, string_of, string_fields);
    f.reads.push(
        asks!(read_str, string_fields => |f, t| field::read_quoted_string(t).map(Cow::into_owned)),
    );
    f.reads.push(
        asks!(read_octets, string_fields => |f, t| field::read_quoted_string(t).map(Cow::into_owned)),
    );
    f.reads.push(
        asks!(quiet_str, string_fields => |f, t| field::try_read_quoted_string(t).map(Cow::into_owned)),
    );
    f.reads.push(
        asks!(quiet_octets, string_fields => |f, t| field::try_read_quoted_string(t).map(Cow::into_owned)),
    );
    f.reads
        .push(asks!(check_str => |f, t| field::is_quoted_string(t)));
    f.reads
        .push(asks!(check_octets => |f, t| field::is_quoted_string(t)));
    f.refusals = refusals("FieldSyntaxError", &FIELD_ERROR);
    f.reaches = vec!["FieldReason"];
    f.around = QUOTES.to_vec();
    Box::new(f)
}

fn token_or_quoted_string() -> Box<dyn Asks> {
    let mut l = Listing {
        value: Some(text_shape),
        writes_value: true,
        ..Listing::default()
    };
    l.writer_reasons = vec!["QUOTED_CHARACTER"];
    let mut f = Format::new("token-or-quoted-string", l, plain, string_of, string_fields);
    let write: WriteEntry<(), String> =
        asks!(write | f, v, s | field::write_token_or_quoted_string(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| field::is_writable_token_or_quoted_string(v)));
    f.writer_syntax = vec!["QUOTED_CHARACTER"];
    f.refusals = refusals("FieldSyntaxError", &FIELD_ERROR);
    f.reaches = vec!["FieldReason", "Sink"];
    Box::new(f)
}

fn field_value() -> Box<dyn Asks> {
    let mut l = text_listing(
        &[],
        &[
            ("LEADING_WHITESPACE", true),
            ("CR_LF_OR_NUL", true),
            ("CONTROL", true),
            ("BEYOND_ASCII", true),
            ("TRAILING_WHITESPACE", true),
        ],
        &[],
    );
    l.value = Some(text_shape);
    let mut f = Format::new("field-value", l, plain, string_of, string_fields);
    f.reads
        .push(asks!(borrowed_str => |f, t| field::read_field_value(t)));
    f.reads
        .push(asks!(borrowed_octets => |f, t| field::read_field_value(t).map(str::as_bytes)));
    f.reads
        .push(asks!(quiet_borrowed_str => |f, t| field::try_read_field_value(t)));
    f.reads.push(
        asks!(quiet_borrowed_octets => |f, t| field::try_read_field_value(t).map(str::as_bytes)),
    );
    f.reads
        .push(asks!(check_str => |f, t| field::is_field_value(t)));
    f.reads
        .push(asks!(check_octets => |f, t| field::is_field_value(t)));
    f.refusals = refusals("FieldSyntaxError", &FIELD_ERROR);
    f.reaches = vec!["FieldReason"];
    f.around = SPACES.to_vec();
    Box::new(f)
}

fn list_elements() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(array_shape);
    let mut f = Format::new("list-elements", l, plain, elements_of, elements_fields);
    f.reads.push(
        asks!(read_str, elements_fields => |f, t| field::list_elements(t)
        .sure()
        .map(|ranges| elements_in(t.as_bytes(), ranges))),
    );
    f.reads.push(
        asks!(read_octets, elements_fields => |f, t| field::list_elements(t)
        .sure()
        .map(|ranges| elements_in(t, ranges))),
    );
    f.reaches = vec!["ListElements"];
    f.around = LISTED.to_vec();
    Box::new(f)
}

fn accept_rebuilt(f: &AcceptFormat) -> AcceptFormat {
    AcceptFormat::builder()
        .min_length(f.min_length())
        .max_length(f.max_length())
        .build()
        .expect("the options of a format make it again")
}

const ACCEPT_ERROR: [(Kind, &str); 2] = [(Kind::Syntax, "Syntax"), (Kind::Constraint, "Length")];

const ACCEPT_REACHES: [&str; 5] = [
    "AcceptFormatBuilder",
    "BuildError",
    "Sink",
    "AcceptReason",
    "Constraint",
];

fn media_range() -> Box<dyn Asks> {
    let mut l = text_listing(&LENGTHS, &ACCEPT_REASONS, &["min_length", "max_length"]);
    l.value = Some(object_shape);
    l.writes = true;
    l.writes_value = true;
    let mut f = Format::new("media-range", l, make_accept, media_range_of, range_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", AcceptFormat::STANDARD));
    f.rebuilt = Some(accept_rebuilt);
    f.reads = vec![
        asks!(read_str, range_fields => |f, t| f.read_media_range(t)),
        asks!(read_octets, range_fields => |f, t| f.read_media_range(t)),
        asks!(quiet_str, range_fields => |f, t| f.try_read_media_range(t)),
        asks!(quiet_octets, range_fields => |f, t| f.try_read_media_range(t)),
        asks!(check_str => |f, t| f.is_valid_media_range(t)),
        asks!(check_octets => |f, t| f.is_valid_media_range(t)),
    ];
    f.reads
        .push(asks!(read_str, range_fields => |f, t| MediaRange::from_str(t)).standard_only());
    let write: WriteEntry<AcceptFormat, MediaRange> =
        asks!(write | f, v, s | f.write_media_range(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable_media_range(v)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    f.refusals = refusals("AcceptParserError", &ACCEPT_ERROR);
    f.unasked = made_members(&["builder", "min_length", "max_length"]);
    let mut reaches = ACCEPT_REACHES.to_vec();
    reaches.push("MediaRange");
    f.reaches = reaches;
    f.around = RANGED.to_vec();
    Box::new(f)
}

fn accept() -> Box<dyn Asks> {
    let mut l = text_listing(&LENGTHS, &ACCEPT_REASONS, &["min_length", "max_length"]);
    l.value = Some(array_shape);
    l.writes = true;
    l.writes_value = true;
    let mut f = Format::new("accept", l, make_accept, accept_of, accept_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", AcceptFormat::STANDARD));
    f.rebuilt = Some(accept_rebuilt);
    f.reads = reads!(accept_fields);
    f.reads
        .push(asks!(read_str, accept_fields => |f, t| Accept::from_str(t)).standard_only());
    let write: WriteEntry<AcceptFormat, Accept> = asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    f.writes.push(asks!(shown => |v| v.to_string()));
    let text: WriteText<AcceptFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("AcceptParserError", &ACCEPT_ERROR);
    f.unasked = made_members(&["builder", "min_length", "max_length"]);
    let mut reaches = ACCEPT_REACHES.to_vec();
    reaches.extend(["Accept", "MediaRange"]);
    f.reaches = reaches;
    f.around = RANGED.to_vec();
    Box::new(f)
}

fn accept_text() -> Box<dyn Asks> {
    let mut l = text_listing(&[], &[], &[]);
    l.value = Some(text_shape);
    let mut f = Format::new("accept-text", l, make_accept, accept_of, accept_text_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", AcceptFormat::STANDARD));
    f.rebuilt = Some(accept_rebuilt);
    f.reads = reads!(accept_text_fields);
    f.reads
        .push(asks!(read_str, accept_text_fields => |f, t| Accept::from_str(t)).standard_only());
    let text: WriteText<AcceptFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
    f.refusals = refusals("AcceptParserError", &ACCEPT_ERROR);
    f.unasked = made_members(&["builder", "min_length", "max_length"]);
    let mut reaches = ACCEPT_REACHES.to_vec();
    reaches.extend(["Accept", "MediaRange"]);
    f.reaches = reaches;
    f.around = RANGED.to_vec();
    Box::new(f)
}

type Weighed = (Accept, MediaType);

fn weighed_of(value: &Json) -> Result<Weighed, &'static str> {
    let accept = text_of(value, "accept")?;
    let media_type = text_of(value, "media_type")?;
    let accept = widest_accept().read(&accept).map_err(accept_failed)?;
    let media_type = widest_media_type()
        .read(&media_type)
        .map_err(|_| "a media type the format of the widest length reads not")?;
    Ok((accept, media_type))
}

fn weighed_fields(v: &Weighed) -> Json {
    json!({"accept": v.0.to_string(), "media_type": v.1.to_string()})
}

fn accept_weight() -> Box<dyn Asks> {
    let l = Listing {
        value: Some(object_shape),
        writes_value: true,
        ..Listing::default()
    };
    let mut f = Format::new("accept-weight", l, plain, weighed_of, weighed_fields);
    f.receiver = Some(type_name::<Accept>());
    let write: WriteEntry<(), Weighed> = asks!(
        answers | f,
        v | Accept::weight(&v.0, &v.1).sure().map(|w| w.to_string())
    );
    f.writes.push(write);
    f.unasked = vec![(
        "ranges",
        "the ranges of a field, which no entry of this format calls; the fields of accept read \
         them of every Accept that format reads",
    )];
    f.reaches = vec!["MediaType", "MediaRange"];
    Box::new(f)
}
