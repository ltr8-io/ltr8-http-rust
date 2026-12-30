//! The public surface: what a program may rely on of the types.

use std::any::TypeId;
use std::error::Error;
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::str::FromStr;

use ltr8_http::field::ListElements;
use ltr8_http::{
    Accept, AcceptFormat, AcceptFormatBuilder, AcceptParserError, AcceptReason, BuildError,
    Constraint, FieldReason, FieldSyntaxError, MediaRange, MediaType, MediaTypeFormat,
    MediaTypeFormatBuilder, MediaTypeParserError, Parameters, Reason, Sink, field,
};

fn everywhere<T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe + Debug>() {}

#[test]
fn the_types_are_send_sync_unwind_safe_and_debug() {
    everywhere::<MediaType>();
    everywhere::<MediaTypeFormat<'static>>();
    everywhere::<MediaTypeFormatBuilder<'static>>();
    everywhere::<MediaTypeParserError>();
    everywhere::<BuildError>();
    everywhere::<Reason>();
    everywhere::<Constraint>();
    everywhere::<Parameters<'static>>();
    everywhere::<Accept>();
    everywhere::<MediaRange>();
    everywhere::<AcceptFormat>();
    everywhere::<AcceptFormatBuilder>();
    everywhere::<AcceptParserError>();
    everywhere::<AcceptReason>();
    everywhere::<FieldSyntaxError>();
    everywhere::<FieldReason>();
    everywhere::<ListElements<'static>>();
}

fn copy_eq_hash<T: Copy + Eq + Hash>() {}

#[test]
fn every_public_type_but_the_values_is_copy_eq_and_hash() {
    copy_eq_hash::<AcceptFormat>();
    copy_eq_hash::<AcceptFormatBuilder>();
    copy_eq_hash::<AcceptParserError>();
    copy_eq_hash::<AcceptReason>();
    copy_eq_hash::<FieldSyntaxError>();
    copy_eq_hash::<FieldReason>();
    copy_eq_hash::<MediaTypeFormat<'static>>();
    copy_eq_hash::<MediaTypeFormatBuilder<'static>>();
    copy_eq_hash::<MediaTypeParserError>();
    copy_eq_hash::<BuildError>();
    copy_eq_hash::<Reason>();
    copy_eq_hash::<Constraint>();
}

fn value<T: Clone + Eq + Hash + Display + FromStr<Err = E>, E>() {}

#[test]
fn a_media_type_is_a_value_of_a_type_of_its_own() {
    value::<MediaType, MediaTypeParserError>();
    value::<Accept, AcceptParserError>();
    value::<MediaRange, AcceptParserError>();
    assert_ne!(TypeId::of::<MediaType>(), TypeId::of::<String>());
    assert_ne!(TypeId::of::<MediaType>(), TypeId::of::<&str>());
}

/// The reads and the writes give a `Result` of the media type and of the one error type, which is
/// not wrapped, and the quiet reads an `Option`.
#[test]
fn a_read_gives_the_media_type_or_the_error_itself() {
    let format = MediaTypeFormat::builder().build().unwrap();
    let _: Result<MediaType, MediaTypeParserError> = MediaTypeFormat::STANDARD.read("a/b");
    let _: Result<MediaType, MediaTypeParserError> = format.read(b"a/b");
    let _: Result<MediaType, MediaTypeParserError> = "a/b".parse::<MediaType>();
    let _: Result<MediaTypeFormat<'_>, BuildError> = MediaTypeFormat::builder().build();
    let _: Result<&str, MediaTypeParserError> = format.read_str("a/b");
    let _: Result<usize, MediaTypeParserError> = format.read_value("a/b", |_, slash, _| slash);
    let _: Option<MediaType> = format.try_read("a/b");
    let _: Option<&str> = format.try_read_str(b"a/b");
    let _: Option<usize> = format.try_read_value("a/b", |_, _, end| end);
    let _: bool = MediaTypeFormat::STANDARD.is_valid("a/b");
    let _: bool = format.is_valid(b"a/b");
    let media_type = MediaTypeFormat::STANDARD.read("a/b").unwrap();
    let mut sink = String::new();
    let _: Result<(), MediaTypeParserError> = format.write(&mut sink, &media_type);
    let _: Result<(), MediaTypeParserError> = format.write_str(&mut Vec::new(), "a/b");
    let _: Result<(), MediaTypeParserError> = format.write_parts(&mut sink, "a/b", 1, 3);
    let _: bool = format.is_writable(&media_type);
    let _: bool = format.is_writable_str("a/b");
    let _: bool = format.is_writable_parts("a/b", 1, 3);
    let text = String::from("a/b");
    assert_eq!(
        MediaTypeFormat::STANDARD.read(&text),
        MediaTypeFormat::STANDARD.read("a/b")
    );
    assert_eq!(
        MediaTypeFormat::STANDARD.read(text.as_bytes()),
        MediaTypeFormat::STANDARD.read("a/b")
    );
    assert_eq!(
        MediaTypeFormat::STANDARD.read(&text.clone().into_bytes()),
        MediaTypeFormat::STANDARD.read("a/b")
    );
    assert_eq!(
        MediaTypeFormat::STANDARD.read(&b"a/b"),
        MediaTypeFormat::STANDARD.read("a/b")
    );
    assert!(MediaTypeFormat::STANDARD.try_read("a").is_none());
}

/// The reads and writes of `Accept` and of the field grammar give a `Result` of the value and of
/// their one error type, and the quiet reads an `Option`.
#[test]
fn a_read_of_accept_or_of_the_field_grammar_gives_the_value_or_the_error_itself() {
    let format = AcceptFormat::builder().build().unwrap();
    let _: Result<Accept, AcceptParserError> = format.read("a/b");
    let _: Result<MediaRange, AcceptParserError> = format.read_media_range(b"a/b");
    let _: Result<&str, AcceptParserError> = format.read_str("a/b");
    let _: Option<Accept> = format.try_read("a/b");
    let _: Option<MediaRange> = format.try_read_media_range("a/b");
    let _: Option<&str> = format.try_read_str("a/b");
    let _: bool = format.is_valid("a/b");
    let _: bool = format.is_valid_media_range("a/b");
    let accept = format.read("a/b").unwrap();
    let range = accept.ranges()[0].clone();
    let _: Result<(), AcceptParserError> = format.write(&mut String::new(), &accept);
    let _: Result<(), AcceptParserError> = format.write_media_range(&mut Vec::new(), &range);
    let _: Result<(), AcceptParserError> = format.write_str(&mut String::new(), "a/b");
    let _: bool = format.is_writable(&accept);
    let _: bool = format.is_writable_media_range(&range);
    let _: bool = format.is_writable_str("a/b");
    let _: u16 = accept.weight(&"a/b".parse::<MediaType>().unwrap());
    let _: u16 = range.weight();
    let _: Result<std::borrow::Cow<'_, str>, FieldSyntaxError> = field::read_quoted_string("\"\"");
    let _: Option<std::borrow::Cow<'_, str>> = field::try_read_quoted_string(b"\"\"");
    let _: Result<&str, FieldSyntaxError> = field::read_field_value("a");
    let _: Option<&str> = field::try_read_field_value("a");
    let _: Result<(), FieldSyntaxError> =
        field::write_token_or_quoted_string(&mut String::new(), "a");
    let _: ListElements<'_> = field::list_elements("a, b");
    let _: usize = field::token_end("a") + field::token_start("a");
    let _: usize = field::ows_end(" ") + field::ows_start(" ");
}

/// The errors of `Accept` and of the field grammar may gain a member, which a program cannot match
/// without an arm for the rest.
#[test]
fn the_errors_of_accept_and_of_the_field_grammar_may_gain_a_member() {
    match AcceptFormat::STANDARD.read("a").unwrap_err() {
        AcceptParserError::Syntax { reason, index, .. } => {
            assert_eq!((reason, index), (AcceptReason::NoSlash, 0));
        }
        AcceptParserError::Length { .. } => panic!("a length"),
        _ => panic!("another refusal"),
    }
    let FieldSyntaxError { reason, index, .. } = field::read_field_value(" ").unwrap_err();
    assert_eq!((reason, index), (FieldReason::LeadingWhitespace, 0));
    assert!(
        AcceptFormat::STANDARD
            .read("a")
            .unwrap_err()
            .source()
            .is_none()
    );
    assert!(field::read_field_value(" ").unwrap_err().source().is_none());
}

fn fused_alone<T: std::iter::FusedIterator + Clone>() {}

/// The elements of a list are an iterator that stays done.
#[test]
fn the_elements_of_a_list_are_a_fused_iterator() {
    fused_alone::<ListElements<'static>>();
}

fn sink<S: Sink>() {}

/// A write appends to a `String` or to octets.
#[test]
fn a_write_appends_to_a_string_or_to_octets() {
    sink::<String>();
    sink::<Vec<u8>>();
}

/// A refusal is one error with no source, and so is a failed build.
#[test]
fn a_refusal_is_one_error_with_no_source() {
    let error = MediaTypeFormat::STANDARD.read("a").unwrap_err();
    assert!(error.source().is_none());
    let error: &dyn Error = &error;
    assert_eq!(
        error.to_string(),
        "no slash between the type and the subtype"
    );
    let build = MediaTypeFormat::builder()
        .max_length(0)
        .build()
        .unwrap_err();
    assert!(Error::source(&build).is_none());
}

/// A format is a constant, and a `static` holds one that uses every option, since each setter and
/// `build` are `const` and a list is a slice.
#[test]
fn a_format_and_a_builder_can_be_constants() {
    static EVERY: MediaTypeFormat<'static> = match MediaTypeFormat::builder()
        .min_length(3)
        .max_length(100)
        .refuse_parameters(true)
        .types(&["text", "image"])
        .suffixes(&["json"])
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("options that admit something"),
    };
    const BUILDER: MediaTypeFormatBuilder<'static> = MediaTypeFormat::builder().max_length(8);
    assert!(EVERY.is_valid("text/a+json"));
    assert!(!EVERY.is_valid("text/a+xml"));
    assert!(BUILDER.build().unwrap().is_valid("a/b"));
    const STANDARD: MediaTypeFormat<'static> = MediaTypeFormat::STANDARD;
    assert!(STANDARD.is_valid("a/b"));
    assert_eq!(MediaTypeFormat::default(), STANDARD);
}

/// The enums may gain a member, which a program cannot match without an arm for the rest.
#[test]
fn the_errors_and_their_enums_may_gain_a_member() {
    let error = MediaTypeFormat::STANDARD.read("a/b;c").unwrap_err();
    match error {
        MediaTypeParserError::Syntax { reason, index, .. } => {
            assert_eq!((reason, index), (Reason::ParameterName, Some(5)));
        }
        MediaTypeParserError::Length { .. } => panic!("a length"),
        MediaTypeParserError::Constraint { .. } => panic!("a constraint"),
        _ => panic!("another refusal"),
    }
    // The doctests of `MediaTypeParserError` and `BuildError` hold that a program cannot make one.
    // A `Reason` or a `Constraint` it can write, and the doctests do not say otherwise.
}

fn fused<T: std::iter::FusedIterator + ExactSizeIterator + DoubleEndedIterator>() {}

/// The parameters of a media type are an iterator that stays done, knows its length and walks
/// from either end.
#[test]
fn the_parameters_are_a_fused_exact_double_ended_iterator() {
    fused::<Parameters<'static>>();
}

/// The library has one dependency, of the ltr8 family, which has none of its own, and it forbids
/// unsafe code by a line of its own.
#[test]
fn the_library_has_one_dependency_and_it_is_of_the_family() {
    let manifest = include_str!("../Cargo.toml");
    let (_, after) = manifest.split_once("[dependencies]").unwrap();
    let (dependencies, _) = after.split_once("\n[").unwrap();
    let lines: Vec<&str> = dependencies
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(lines, ["ltr8-unicode-units = \"1.0\""], "{manifest}");
    assert!(!manifest.contains("[build-dependencies"));
    assert!(manifest.contains("[dev-dependencies]"));
    // The lock lists dev-dependencies too: the family's crate and the one that reads the suite are
    // the whole list, and the family's crate has no dependency of its own.
    let lock = include_str!("../Cargo.lock");
    let first = lock.find("name = \"ltr8-http\"").unwrap();
    let block = &lock[first..];
    let block = &block[..block.find("\n\n").unwrap_or(block.len())];
    assert!(
        block.ends_with("dependencies = [\n \"ltr8-unicode-units\",\n \"serde_json\",\n]"),
        "the lock lists another dependency: {block}"
    );
    let first = lock.find("name = \"ltr8-unicode-units\"").unwrap();
    let block = &lock[first..];
    let block = &block[..block.find("\n\n").unwrap_or(block.len())];
    assert!(!block.contains("dependencies"), "{block}");
    assert!(block.contains("version = \"1."), "{block}");
}

#[test]
fn the_library_forbids_unsafe_code_by_its_own_line() {
    let lib = include_str!("../src/lib.rs");
    assert!(lib.lines().any(|line| line == "#![forbid(unsafe_code)]"));
    assert!(lib.lines().any(|line| line == "#![no_std]"));
}
