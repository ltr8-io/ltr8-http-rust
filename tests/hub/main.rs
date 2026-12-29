//! Asks the library every case of the hub's conformance suite.

mod accepts;
mod fields;
mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use ltr8_http::{
    Constraint, MediaType, MediaTypeFormat, MediaTypeParserError, Reason, is_media_type_name,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// What a read answers, in the suite's terms. An accepted text gives its media type.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(Shape),
    Reason(&'static str, Option<usize>),
    Constraint(&'static str),
}

/// A media type as the suite states it.
#[derive(Debug, PartialEq, Clone)]
struct Shape {
    type_: String,
    subtype: String,
    parameters: Vec<(String, String)>,
    suffix: Option<String>,
}

/// The options of a case, as a program writes them.
#[derive(Debug, Default, Clone)]
struct Options {
    min_length: Option<u64>,
    max_length: Option<u64>,
    allow_parameters: Option<bool>,
    types: Option<Vec<String>>,
    suffixes: Option<Vec<String>>,
}

/// How a case's options come out.
enum Made {
    Format(Options),
    Refused,
    /// An option that a `u64` holds no value for, so that no program can give it.
    Unspeakable,
}

#[derive(Debug)]
enum Asking {
    Asked,
    Unspeakable,
}

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 38] = [
    ("accept-first-fault", 279),
    ("accept-lists", 1447),
    ("accept-names", 1019),
    ("accept-parameters", 1079),
    ("accept-qvalues", 2266),
    ("accept-sampled", 271),
    ("accept-weights", 262),
    ("beyond-ascii", 169),
    ("choice-accept-length", 120),
    ("choice-accept-text", 41),
    ("choice-canonical-text", 32),
    ("choice-field-obs-text", 239),
    ("choice-length-limit", 97),
    ("choice-obs-text", 64),
    ("field-octets", 112),
    ("field-sampled", 305),
    ("field-values", 803),
    ("first-fault", 39),
    ("host-patterns", 75),
    ("list-elements", 1231),
    ("media-ranges", 24),
    ("module-tables", 49),
    ("names", 543),
    ("no-utf8", 274),
    ("options", 187),
    ("ows-chars", 382),
    ("ows-runs", 542),
    ("parameters", 636),
    ("quoted", 280),
    ("quoted-strings", 1037),
    ("ranges-alone", 793),
    ("restricted-names", 326),
    ("rfc-examples", 64),
    ("sampled", 300),
    ("tchars", 382),
    ("token-or-quoted-strings", 340),
    ("token-runs", 542),
    ("tokens", 1272),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 18] = [
    ("accept", 6423),
    ("accept-text", 41),
    ("accept-weight", 262),
    ("field-name", 664),
    ("field-value", 1086),
    ("list-elements", 1231),
    ("media-range", 851),
    ("media-type", 2806),
    ("ows-char", 382),
    ("ows-end", 271),
    ("ows-start", 271),
    ("quoted-string", 1309),
    ("restricted-name", 353),
    ("tchar", 382),
    ("token", 664),
    ("token-end", 271),
    ("token-or-quoted-string", 385),
    ("token-start", 271),
];

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory("ltr8-http", "LTR8_HUB_HTTP"));
    let mut failures = Vec::new();
    let (mut skipped, mut octets, mut unspeakable) = (0, 0, 0);
    // The cases a writer's reason marks, all of them and those run.
    let (mut quoted_character, mut quoted_character_run) = (0, 0);
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        let marks_quoted_character = case.writes
            && matches!(&case.answer, Answer::Reason(reason, _) if reason == "QUOTED_CHARACTER");
        if marks_quoted_character {
            quoted_character += 1;
        }
        // The port declares that it lacks `lone_surrogates` and skips what that marks.
        if matches!(case.asked, Asked::LoneSurrogates) {
            skipped += 1;
            continue;
        }
        if matches!(case.asked, Asked::Octets(_)) {
            octets += 1;
        }
        if marks_quoted_character {
            quoted_character_run += 1;
        }
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let ran = suite.cases.len() - skipped;
    println!(
        "{} files, {ran} cases run, {} passed, {skipped} skipped for the capability \
         lone_surrogates, {} faults; {unspeakable} of those run state an option that a u64 \
         cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    assert_eq!(families, BTreeMap::from(FAMILIES));
    assert_eq!(formats, BTreeMap::from(FORMATS));
    assert_eq!(
        (suite.files, suite.cases.len(), ran, skipped),
        (38, 17_923, 17_538, 385)
    );
    // The README's table of capabilities is held to the cases that mark each, and a declaration
    // that marks no case, or a skip that none marks, is a failure.
    assert_eq!(
        suite.capabilities,
        BTreeMap::from([
            ("QUOTED_CHARACTER".to_owned(), 164),
            ("lone_surrogates".to_owned(), 385),
            ("octets".to_owned(), 471)
        ])
    );
    assert_eq!(skipped, 385, "the declaration marks the cases it skips");
    assert_eq!(
        octets, 471,
        "the cases of octets are run, and none is skipped"
    );
    // The port's writer refuses a value for `QUOTED_CHARACTER`, so it declares no lack of it, and
    // runs every case the reason marks but the 20 that hold a lone surrogate too.
    assert_eq!(
        (quoted_character, quoted_character_run),
        (164, 144),
        "the cases of a writer's reason are run, but where lone_surrogates marks them"
    );
    // Two of a media type, `choice-length-limit.refused.1` and `.2`, and four of `Accept` and a
    // media range, `choice-accept-length.refused.1`, `.2`, `.9` and `.10`.
    assert_eq!(
        unspeakable, 6,
        "the cases of an option below 0 are run, as refusals of the options"
    );
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Err("the suite is of version 3 of the case format, and this reader reads 2".into())
    );
    assert_eq!(
        suite::check_version("# The suite\n"),
        Err("the suite's README states no version of the case format".into())
    );
}

/// A suite that is not fetched fails the tests, and is never skipped.
#[test]
#[should_panic(expected = "run scripts/fetch-references.sh")]
fn a_suite_that_is_not_fetched_fails() {
    suite::cases_in(Path::new("/nonexistent/hub"));
}

fn text_case(format: &str, input: &str, answer: Answer, options: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
        writes: false,
    }
}

fn accepted(value: Value, written: Option<&str>) -> Answer {
    Answer::Accepted(value, written.map(str::to_owned))
}

fn reason(reason: &str, index: Option<usize>) -> Answer {
    Answer::Reason(reason.into(), index)
}

/// An option the reader passed over would leave a case that passes for another reason.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |options: Value| {
        judge(&Case {
            id: "a-case".into(),
            format: "media-type".into(),
            options: options.as_object().expect("an object").clone(),
            asked: Asked::Options,
            answer: Answer::Options,
            writes: false,
        })
        .map(|_| ())
    };
    assert_eq!(judged(json!({ "max_length": 5, "min_length": 6 })), Ok(()));
    assert_eq!(judged(json!({ "types": [] })), Ok(()));
    let refusal = judged(json!({ "max_length": 5, "allow_space": true })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
    let refusal = judged(json!({ "max_length": "5" })).expect_err("a fault");
    assert!(refusal.contains("no whole number"), "{refusal}");
    let refusal = judged(json!({ "allow_parameters": 1 })).expect_err("a fault");
    assert!(refusal.contains("no boolean"), "{refusal}");
    let refusal = judged(json!({ "types": "text" })).expect_err("a fault");
    assert!(refusal.contains("no list of names"), "{refusal}");
    let refusal = judged(json!({ "types": [1] })).expect_err("a fault");
    assert!(refusal.contains("no list of names"), "{refusal}");
}

/// A restricted name has no option and no refusal, and a case that states one is a fault of the
/// suite, which the reader says and does not pass over.
#[test]
fn a_case_of_a_name_with_an_option_or_a_reason_fails() {
    let name =
        |options: Value, answer: Answer| text_case("restricted-name", "text", answer, options);
    assert!(judge(&name(json!({}), accepted(json!(true), None))).is_ok());
    let fault = judge(&name(
        json!({ "max_length": 5 }),
        accepted(json!(true), None),
    ))
    .expect_err("a fault");
    assert!(fault.contains("no option"), "{fault}");
    let fault = judge(&name(json!({}), reason("TYPE_LENGTH", Some(0)))).expect_err("a fault");
    assert!(fault.contains("answers whether"), "{fault}");
    let fault = judge(&name(json!({}), accepted(json!("true"), None))).expect_err("a fault");
    assert!(fault.contains("no boolean"), "{fault}");
    let fault = judge(&name(json!({}), accepted(json!(true), Some("text")))).expect_err("a fault");
    assert!(fault.contains("a written text of a name"), "{fault}");
}

/// A member of an answer that the contract does not name is a fault, and not left unread.
#[test]
fn an_unknown_member_of_an_answer_fails() {
    let case = |answer: Value| {
        text_case(
            "media-type",
            "text/plain",
            accepted(answer, Some("text/plain")),
            json!({}),
        )
    };
    let known = json!({ "parameters": {}, "subtype": "plain", "type": "text" });
    assert!(judge(&case(known)).is_ok());
    let extra = json!({ "extra": 1, "parameters": {}, "subtype": "plain", "type": "text" });
    let fault = judge(&case(extra)).expect_err("a fault");
    assert!(
        fault.contains("extra") && fault.contains("does not name"),
        "{fault}"
    );
    let numbered = json!({ "parameters": { "a": 1 }, "subtype": "plain", "type": "text" });
    let fault = judge(&case(numbered)).expect_err("a fault");
    assert!(fault.contains("no string"), "{fault}");
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| {
        text_case(
            "media-type",
            "a",
            reason("NO_SLASH", Some(index)),
            json!({}),
        )
    };
    let fault = judge(&case(2)).expect_err("a fault");
    assert!(
        fault.contains("past the end") || fault.contains("no index"),
        "{fault}"
    );
    // `a/` is refused for its subtype's length at 2, the end of the text, and 3 is past it.
    let case = |index| {
        text_case(
            "media-type",
            "a/",
            reason("SUBTYPE_LENGTH", Some(index)),
            json!({}),
        )
    };
    assert!(judge(&case(2)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` does the
/// same to a copy of the whole suite, which `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let media = |input: &str, answer: Answer, options: Value| {
        text_case("media-type", input, answer, options)
    };
    let constraint = |name: &str| Answer::Constraint(name.into());
    let plain = || json!({ "parameters": {}, "subtype": "plain", "type": "text" });
    let with_charset = |value: &str| json!({ "parameters": { "charset": value }, "subtype": "plain", "type": "text" });
    let none = || json!({});

    // The right answers, so that each wrong one below fails for what it plants.
    for right in [
        media("text", reason("NO_SLASH", None), none()),
        media("text/a b", reason("SEPARATOR", Some(7)), none()),
        media("a/b;c", reason("PARAMETER_NAME", Some(5)), none()),
        media("\u{e9}/b", reason("TYPE_CHARACTER", Some(0)), none()),
        media("a/b;c=\u{e9}", reason("NO_VALUE", Some(6)), none()),
        media(
            "text/plain;charset=UTF-8",
            accepted(with_charset("utf-8"), Some("text/plain;charset=utf-8")),
            none(),
        ),
        media("text/plain", accepted(plain(), Some("text/plain")), none()),
        media(
            "text/plain",
            constraint("types"),
            json!({ "types": ["image"] }),
        ),
        media(
            "text/plain",
            constraint("max_length"),
            json!({ "max_length": 5 }),
        ),
        media("text/plain", Answer::Options, json!({ "max_length": 0 })),
        text_case(
            "restricted-name",
            "a*",
            accepted(json!(false), None),
            none(),
        ),
    ] {
        assert_eq!(
            judge(&right).map(|_| ()),
            Ok(()),
            "{:?}",
            right.asked_text()
        );
    }

    // The reason, the index, the constraint, the value, the written text and the verdict.
    let wrong = [
        media("text", reason("SEPARATOR", None), none()),
        media("text", reason("NO_SLASH", Some(0)), none()),
        media("text/a b", reason("SEPARATOR", Some(6)), none()),
        media("text/a b", reason("SEPARATOR", None), none()),
        media("text/a b", reason("TRAILING_WHITESPACE", Some(6)), none()),
        media("\u{e9}/b", reason("TYPE_CHARACTER", Some(1)), none()),
        media(
            "text/plain;charset=UTF-8",
            accepted(with_charset("UTF-8"), Some("text/plain;charset=utf-8")),
            none(),
        ),
        media(
            "text/plain;charset=UTF-8",
            accepted(with_charset("utf-8"), Some("text/plain;charset=UTF-8")),
            none(),
        ),
        media("text/plain", accepted(plain(), Some("text/plain;")), none()),
        media(
            "text/plain",
            accepted(
                json!({ "parameters": {}, "subtype": "plain", "suffix": "", "type": "text" }),
                Some("text/plain"),
            ),
            none(),
        ),
        media("text/plain", accepted(plain(), None), none()),
        media("text/plain", reason("NO_SLASH", None), none()),
        media("text/plain", Answer::Options, none()),
        media(
            "text/plain",
            constraint("suffixes"),
            json!({ "types": ["image"] }),
        ),
        media(
            "text/plain",
            constraint("types"),
            json!({ "types": ["text"] }),
        ),
        media("text/plain", Answer::Options, json!({ "max_length": 5 })),
        text_case("restricted-name", "a*", accepted(json!(true), None), none()),
        text_case(
            "restricted-name",
            "ab",
            accepted(json!(false), None),
            none(),
        ),
    ];
    for case in wrong {
        assert!(judge(&case).is_err(), "{:?}", case.asked_text());
    }
}

impl Case {
    fn asked_text(&self) -> String {
        match &self.asked {
            Asked::Text(text) => text.clone(),
            _ => unreachable!(),
        }
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    match case.format.as_str() {
        "media-type" => {}
        "restricted-name" => return judge_name(case),
        "tchar"
        | "ows-char"
        | "token"
        | "field-name"
        | "token-end"
        | "token-start"
        | "ows-end"
        | "ows-start"
        | "quoted-string"
        | "field-value"
        | "token-or-quoted-string" => {
            return fields::judge(case);
        }
        "list-elements" | "media-range" | "accept" | "accept-text" | "accept-weight" => {
            return accepts::judge(case);
        }
        other => {
            return Err(format!(
                "is of the format {other}, which this reader does not know"
            ));
        }
    }
    if let Asked::Value(_) = &case.asked {
        return Err("is a value to write, which no media type is made from".into());
    }
    let options = match (make(&case.options)?, &case.answer) {
        (Made::Format(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Format(options), _) => options,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(value, _) => Said::Accepted(shape(value)?),
        Answer::Reason(reason, index) => Said::Reason(
            reason_named(reason)?,
            index
                .map(|index| byte_index(units, &text, index))
                .transpose()?,
        ),
        Answer::Constraint(constraint) => Said::Constraint(constraint_named(constraint)?),
        Answer::Options | Answer::Written(_) => {
            return Err("states no answer to a read".into());
        }
    };
    // The reason has an index exactly where the contract says: `NO_SLASH` has none.
    if let Said::Reason(reason, index) = &expected {
        if index.is_none() != (*reason == "NO_SLASH") {
            return Err(format!("states {reason} with {index:?} as its index"));
        }
    }
    let accepted = matches!(expected, Said::Accepted(_));
    let format = format_of(&options).map_err(|error| error.to_string())?;

    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut said = vec![("bytes", ask(&format, &text))];
    for (before, after) in [
        ("", ""),
        ("A", "A"),
        ("/", "/"),
        (";", ";"),
        ("\"", "\""),
        ("\u{e9}", "\u{e9}"),
        ("text/plain;", " "),
    ] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", ask(&format, slice)));
    }
    if let Some(text) = units {
        said.push(("text", ask(&format, text)));
        said.push(("owned text", ask(&format, &text.to_owned())));
    }
    // A plain read of a case with no option.
    if case.options.is_empty() {
        let standard = MediaTypeFormat::STANDARD;
        said.push(("the plain read of bytes", said_of(standard.read(&text))));
        if let Some(text) = units {
            said.push(("the plain read of a text", said_of(standard.read(text))));
            said.push(("from_str", said_of(text.parse::<MediaType>())));
        }
        let built = MediaTypeFormat::builder()
            .build()
            .map_err(|e| e.to_string())?;
        said.push(("a format built with no option", ask(&built, &text)));
        if built != standard || MediaTypeFormat::default() != standard {
            return Err("a format of no option is not the format of the plain reads".into());
        }
        if standard.is_valid(&text) != accepted {
            return Err(format!("the plain is_valid answered {}", !accepted));
        }
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if format.is_valid(&text) != accepted {
        return Err(format!("is_valid answered {}", !accepted));
    }
    match (&case.answer, &expected) {
        (Answer::Accepted(_, written), Said::Accepted(shape)) => {
            let written = written.as_deref().ok_or("states no written text")?;
            let media_type = format
                .read(&text)
                .map_err(|error| format!("the read refuses an accepted text: {error:?}"))?;
            accepted_asks(&format, &media_type, shape, written, &text)?;
        }
        (Answer::Constraint(_), Said::Constraint(name)) => judge_value(&options, &text, name)?,
        _ => {}
    }
    Ok(Asking::Asked)
}

/// The judgement of the value that the text reads to, by the case's options: a write of it names
/// the option that a read of the text names. A constraint on the text, `min_length` or
/// `max_length`, is judged of no value.
fn judge_value(options: &Options, text: &[u8], name: &str) -> Result<(), String> {
    if matches!(name, "min_length" | "max_length") {
        return Ok(());
    }
    // The text read with every option that names a constraint on the value taken away.
    let on_the_text = Options {
        min_length: options.min_length,
        max_length: options.max_length,
        ..Options::default()
    };
    let value = format_of(&on_the_text)
        .map_err(|error| error.to_string())?
        .read(text)
        .map_err(|error| {
            format!("the text does not read without the value's options: {error:?}")
        })?;
    // A write judges the length of the canonical text first, which the case does not ask of the
    // value: it is judged by the options on the media type alone.
    let on_the_value = Options {
        min_length: None,
        max_length: Some(8192),
        ..options.clone()
    };
    let format = format_of(&on_the_value).map_err(|error| error.to_string())?;
    let mut sink = String::from("before");
    let written = format.write(&mut sink, &value);
    if sink != "before" || format.is_writable(&value) {
        return Err("a write of the value refused by the options wrote, or is writable".into());
    }
    let canonical = value.to_string();
    let slash = value.type_().len();
    match written {
        Err(MediaTypeParserError::Constraint {
            constraint,
            slash: at,
            subtype_end,
            ..
        }) if constraint_name(constraint) == name
            && at == slash
            && subtype_end == slash + 1 + value.subtype().len()
            && canonical.as_bytes()[at] == b'/' =>
        {
            Ok(())
        }
        other => Err(format!(
            "a write of the value answered {other:?}, not {name}"
        )),
    }
}

/// The questions that every accepted case asks.
fn accepted_asks(
    format: &MediaTypeFormat<'_>,
    media_type: &MediaType,
    shape: &Shape,
    written: &str,
    text: &[u8],
) -> Result<(), String> {
    if media_type.to_string() != written {
        return Err(format!("expected the text {written}, wrote {media_type}"));
    }
    // The format writes what it read to the text stated, into a text and into octets; or refuses
    // each alike, for a length, where its `min_length` judges the canonical spelling (the write
    // rule's one exception), and writes nothing.
    let mut into = String::from("before");
    let mut octets = b"before".to_vec();
    let by_value = format.write(&mut into, media_type);
    let into_octets = format.write(&mut octets, media_type);
    if by_value != into_octets || format.is_writable(media_type) != by_value.is_ok() {
        return Err(format!("the writes part: {by_value:?} {into_octets:?}"));
    }
    match by_value {
        Ok(()) => {
            if into != format!("before{written}") || octets != format!("before{written}").as_bytes()
            {
                return Err(format!("the format wrote {into}"));
            }
        }
        Err(MediaTypeParserError::Length {
            constraint: Constraint::MinLength,
            count,
            ..
        }) => {
            if into != "before" || octets != b"before" {
                return Err("a refused write wrote".into());
            }
            if count != written.len() as u64 || format.is_valid(written) {
                return Err(format!("a write refused for a length counted {count}"));
            }
        }
        Err(other) => return Err(format!("the format refused to write: {other:?}")),
    }
    // The text as given, and its parts, go both ways under every option.
    let as_given = std::str::from_utf8(text).map_err(|e| e.to_string())?;
    let (slash, subtype_end) = format
        .read_value(text, |_, slash, end| (slash, end))
        .map_err(|e| format!("read_value: {e:?}"))?;
    let mut again = String::new();
    format
        .write_str(&mut again, as_given)
        .map_err(|e| format!("write_str: {e:?}"))?;
    format
        .write_parts(&mut again, as_given, slash, subtype_end)
        .map_err(|e| format!("write_parts: {e:?}"))?;
    if again != format!("{as_given}{as_given}")
        || !format.is_writable_parts(as_given, slash, subtype_end)
        || !format.is_writable_str(as_given)
    {
        return Err("write_str or write_parts wrote another text".into());
    }
    if media_type.type_() != shape.type_ || media_type.subtype() != shape.subtype {
        return Err("the type or the subtype differs".into());
    }
    if media_type.suffix() != shape.suffix.as_deref() {
        return Err(format!("the suffix is {:?}", media_type.suffix()));
    }
    let parameters: Vec<(String, String)> = media_type
        .parameters()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    if parameters != shape.parameters || media_type.parameters().len() != parameters.len() {
        return Err(format!("the parameters are {parameters:?}"));
    }
    for (name, value) in &parameters {
        let upper = name.to_ascii_uppercase();
        if media_type.parameter(name) != Some(value) || media_type.parameter(&upper) != Some(value)
        {
            return Err(format!("the parameter {name} is not found by its name"));
        }
    }
    if media_type.parameter("zz-not-there").is_some() {
        return Err("a parameter that is not there is found".into());
    }
    // The text written is a media type, the same one, written as it is. It is read with the
    // greatest `max_length`, since the case's `min_length` or `types` is of the text it read.
    let again = MediaTypeFormat::builder()
        .max_length(8192)
        .build()
        .map_err(|e| e.to_string())?
        .read(written)
        .map_err(|error| format!("the text written does not read: {error:?}"))?;
    if again != *media_type || again.to_string() != written {
        return Err("the text written reads as another media type, or is written otherwise".into());
    }
    // RFC 9110 gives a media type no canonical spelling, and the library's is never the longer.
    if written.len() > text.len() {
        return Err(format!(
            "the text written is longer than the {} octets read",
            text.len()
        ));
    }
    Ok(())
}

/// `restricted-name` answers whether, and no reason, index or constraint.
fn judge_name(case: &Case) -> Result<Asking, String> {
    if !case.options.is_empty() {
        return Err("is a question of a name, which has no option".into());
    }
    let Answer::Accepted(Value::Bool(expected), None) = &case.answer else {
        return match &case.answer {
            Answer::Accepted(Value::Bool(_), Some(_)) => {
                Err("states a written text of a name, which has none".into())
            }
            Answer::Accepted(other, _) => Err(format!("states {other}, which is no boolean")),
            _ => Err("states a refusal of a format that answers whether".into()),
        };
    };
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let mut said = vec![("bytes", is_media_type_name(&text))];
    for (before, after) in [("", ""), ("a", "a"), ("/", "/"), ("\u{e9}", "\u{e9}")] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", is_media_type_name(slice)));
    }
    if let Some(text) = units {
        said.push(("text", is_media_type_name(text)));
    }
    for (entry, answer) in said {
        if answer != *expected {
            return Err(format!("{entry}: expected {expected}, answered {answer}"));
        }
    }
    Ok(Asking::Asked)
}

/// The suite counts code points, and the library counts the bytes of a text, which is the same
/// text as UTF-8 or the octets of a case that states some.
fn byte_index(text: Option<&str>, octets: &[u8], index: usize) -> Result<usize, String> {
    match text {
        Some(text) => {
            if index > text.chars().count() {
                return Err(format!(
                    "states the index {index}, past the end of its text"
                ));
            }
            Ok(text.chars().take(index).map(char::len_utf8).sum())
        }
        None if index > octets.len() => Err(format!(
            "states the index {index}, past the end of its octets"
        )),
        None => Ok(index),
    }
}

fn make(options: &Map<String, Value>) -> Result<Made, String> {
    let mut made = Options::default();
    let mut unspeakable = false;
    for (name, value) in options {
        match name.as_str() {
            "min_length" | "max_length" => {
                let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
                // A number below 0 cannot be given: the port is not asked it, and so refuses it.
                match u64::try_from(number) {
                    Ok(number) if name == "min_length" => made.min_length = Some(number),
                    Ok(number) => made.max_length = Some(number),
                    Err(_) => unspeakable = true,
                }
            }
            "allow_parameters" => {
                made.allow_parameters =
                    Some(value.as_bool().ok_or(format!("{name} is no boolean"))?);
            }
            "types" | "suffixes" => {
                let names = names(value).ok_or(format!("{name} is no list of names"))?;
                if name == "types" {
                    made.types = Some(names);
                } else {
                    made.suffixes = Some(names);
                }
            }
            other => {
                return Err(format!(
                    "has the option {other}, which this reader does not know"
                ));
            }
        }
    }
    if unspeakable {
        return Ok(Made::Unspeakable);
    }
    Ok(if format_of(&made).is_ok() {
        Made::Format(made)
    } else {
        Made::Refused
    })
}

fn names(value: &Value) -> Option<Vec<String>> {
    let Value::Array(names) = value else {
        return None;
    };
    names
        .iter()
        .map(|name| name.as_str().map(str::to_owned))
        .collect()
}

/// The format that the options make. Its lists are leaked, which a test of a short run may do, so
/// that the format is of `'static` lifetime and is passed about as a value.
fn format_of(options: &Options) -> Result<MediaTypeFormat<'static>, ltr8_http::BuildError> {
    let leak = |names: &Vec<String>| -> &'static [&'static str] {
        let names: Vec<&'static str> = names
            .iter()
            .map(|name| &*Box::leak(name.clone().into_boxed_str()))
            .collect();
        Vec::leak(names)
    };
    let mut builder = MediaTypeFormat::builder();
    if let Some(min) = options.min_length {
        builder = builder.min_length(min);
    }
    if let Some(max) = options.max_length {
        builder = builder.max_length(max);
    }
    if let Some(allow) = options.allow_parameters {
        builder = builder.allow_parameters(allow);
    }
    if let Some(types) = &options.types {
        builder = builder.types(leak(types));
    }
    if let Some(suffixes) = &options.suffixes {
        builder = builder.suffixes(leak(suffixes));
    }
    builder.build()
}

/// Asks every read of the format, which agree: the read, the read of the text as given, the read
/// by a value function, each quiet form and the check. What `read` says is the answer.
fn ask<T: AsRef<[u8]> + ?Sized>(format: &MediaTypeFormat<'_>, text: &T) -> Said {
    let read = format.read(text);
    let said = said_of(read.clone());
    let str_read = format.read_str(text);
    let parts = format.read_value(text, |given, slash, end| (given, slash, end));
    let quiet = format.try_read(text);
    let quiet_str = format.try_read_str(text);
    let quiet_parts = format.try_read_value(text, |_, slash, end| (slash, end));
    let valid = format.is_valid(text);
    let agreed = match &read {
        Ok(media_type) => {
            let bytes = text.as_ref();
            str_read.as_ref().is_ok_and(|read| read.as_bytes() == bytes)
                && parts.as_ref().is_ok_and(|(given, slash, end)| {
                    given.as_bytes() == bytes
                        && given[..*slash].eq_ignore_ascii_case(media_type.type_())
                        && given[slash + 1..*end].eq_ignore_ascii_case(media_type.subtype())
                })
                && quiet.as_ref() == Some(media_type)
                && quiet_str.is_some_and(|read| read.as_bytes() == bytes)
                && quiet_parts == parts.as_ref().ok().map(|(_, slash, end)| (*slash, *end))
                && valid
        }
        Err(error) => {
            str_read.as_ref().err() == Some(error)
                && parts.as_ref().err() == Some(error)
                && quiet.is_none()
                && quiet_str.is_none()
                && quiet_parts.is_none()
                && !valid
        }
    };
    assert!(agreed, "the reads of {:?} part", text.as_ref());
    said
}

fn said_of(answer: Result<MediaType, MediaTypeParserError>) -> Said {
    match answer {
        Ok(media_type) => Said::Accepted(Shape {
            type_: media_type.type_().to_owned(),
            subtype: media_type.subtype().to_owned(),
            parameters: media_type
                .parameters()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            suffix: media_type.suffix().map(str::to_owned),
        }),
        Err(MediaTypeParserError::Syntax { reason, index, .. }) => Said::Reason(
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
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
        ),
        Err(
            MediaTypeParserError::Length { constraint, .. }
            | MediaTypeParserError::Constraint { constraint, .. },
        ) => Said::Constraint(constraint_name(constraint)),
        Err(other) => panic!("{other:?} is no refusal of the suite"),
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        Constraint::AllowParameters => "allow_parameters",
        Constraint::Types => "types",
        Constraint::Suffixes => "suffixes",
        other => panic!("{other:?} is no option of the suite"),
    }
}

/// A media type as the suite's `accepted` states it.
fn shape(value: &Value) -> Result<Shape, String> {
    let Value::Object(members) = value else {
        return Err(format!("{value} is no media type"));
    };
    if let Some(unknown) = members
        .keys()
        .find(|key| !matches!(key.as_str(), "type" | "subtype" | "parameters" | "suffix"))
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
    Ok(Shape {
        type_: text("type")?,
        subtype: text("subtype")?,
        parameters: named,
        suffix: members.get("suffix").map(|_| text("suffix")).transpose()?,
    })
}

fn reason_named(name: &str) -> Result<&'static str, String> {
    let known = [
        "NO_SLASH",
        "MEDIA_RANGE",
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
    ];
    known
        .into_iter()
        .find(|known| *known == name)
        .ok_or(format!(
            "has the reason {name}, which this reader does not know"
        ))
}

fn constraint_named(name: &str) -> Result<&'static str, String> {
    let known = [
        "min_length",
        "max_length",
        "allow_parameters",
        "types",
        "suffixes",
    ];
    known
        .into_iter()
        .find(|known| *known == name)
        .ok_or(format!(
            "has the constraint {name}, which this reader does not know"
        ))
}
