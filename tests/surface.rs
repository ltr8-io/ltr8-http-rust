//! The public surface: what a program may rely on of the types.

use std::any::TypeId;
use std::error::Error;
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::str::FromStr;

use ltr8_http::{
    BuildError, Constraint, MediaType, MediaTypeParser, MediaTypeParserBuilder,
    MediaTypeParserError, Parameters, Reason,
};

fn everywhere<T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe + Debug>() {}

#[test]
fn the_types_are_send_sync_unwind_safe_and_debug() {
    everywhere::<MediaType>();
    everywhere::<MediaTypeParser<'static>>();
    everywhere::<MediaTypeParserBuilder<'static>>();
    everywhere::<MediaTypeParserError>();
    everywhere::<BuildError>();
    everywhere::<Reason>();
    everywhere::<Constraint>();
    everywhere::<Parameters<'static>>();
}

fn copy_eq_hash<T: Copy + Eq + Hash>() {}

#[test]
fn every_public_type_but_the_media_type_is_copy_eq_and_hash() {
    copy_eq_hash::<MediaTypeParser<'static>>();
    copy_eq_hash::<MediaTypeParserBuilder<'static>>();
    copy_eq_hash::<MediaTypeParserError>();
    copy_eq_hash::<BuildError>();
    copy_eq_hash::<Reason>();
    copy_eq_hash::<Constraint>();
}

fn value<T: Clone + Eq + Hash + Display + FromStr<Err = MediaTypeParserError>>() {}

#[test]
fn a_media_type_is_a_value_of_a_type_of_its_own() {
    value::<MediaType>();
    assert_ne!(TypeId::of::<MediaType>(), TypeId::of::<String>());
    assert_ne!(TypeId::of::<MediaType>(), TypeId::of::<&str>());
}

/// The reads give a `Result` of the media type and of the one error type, which is not wrapped.
#[test]
fn a_read_gives_the_media_type_or_the_error_itself() {
    let parser = MediaTypeParser::builder().build().unwrap();
    let _: Result<MediaType, MediaTypeParserError> = MediaType::parse("a/b");
    let _: Result<MediaType, MediaTypeParserError> = parser.parse(b"a/b");
    let _: Result<MediaType, MediaTypeParserError> = "a/b".parse::<MediaType>();
    let _: Result<MediaTypeParser<'_>, BuildError> = MediaTypeParser::builder().build();
    let _: bool = MediaType::is_valid("a/b");
    let _: bool = parser.is_valid(b"a/b");
    let _: Option<Constraint> = parser.violation(&MediaType::parse("a/b").unwrap());
    let text = String::from("a/b");
    assert_eq!(MediaType::parse(&text), MediaType::parse("a/b"));
    assert_eq!(MediaType::parse(text.as_bytes()), MediaType::parse("a/b"));
    assert_eq!(
        MediaType::parse(&text.clone().into_bytes()),
        MediaType::parse("a/b")
    );
    assert_eq!(MediaType::parse(&b"a/b"), MediaType::parse("a/b"));
    // `.ok()` is the read that answers nothing where it refuses.
    assert!(MediaType::parse("a").ok().is_none());
}

/// A refusal is one error with no source, and so is a failed build.
#[test]
fn a_refusal_is_one_error_with_no_source() {
    let error = MediaType::parse("a").unwrap_err();
    assert!(error.source().is_none());
    let error: &dyn Error = &error;
    assert_eq!(
        error.to_string(),
        "no slash between the type and the subtype"
    );
    let build = MediaTypeParser::builder()
        .max_length(0)
        .build()
        .unwrap_err();
    assert!(Error::source(&build).is_none());
}

/// A parser is a constant, and a `static` holds one that uses every option, since each setter and
/// `build` are `const` and a list is a slice.
#[test]
fn a_parser_and_a_builder_can_be_constants() {
    static EVERY: MediaTypeParser<'static> = match MediaTypeParser::builder()
        .min_length(3)
        .max_length(100)
        .allow_parameters(false)
        .types(&["text", "image"])
        .suffixes(&["json"])
        .build()
    {
        Ok(parser) => parser,
        Err(_) => panic!("options that admit something"),
    };
    const BUILDER: MediaTypeParserBuilder<'static> = MediaTypeParser::builder().max_length(8);
    assert!(EVERY.is_valid("text/a+json"));
    assert!(!EVERY.is_valid("text/a+xml"));
    assert!(BUILDER.build().unwrap().is_valid("a/b"));
    const ANY: MediaTypeParser<'static> = MediaTypeParser::ANY;
    assert!(ANY.is_valid("a/b"));
}

/// The enums may gain a member, which a program cannot match without an arm for the rest.
#[test]
fn the_errors_and_their_enums_may_gain_a_member() {
    let error = MediaType::parse("a/b;c").unwrap_err();
    match error {
        MediaTypeParserError::Syntax { reason, index, .. } => {
            assert_eq!((reason, index), (Reason::ParameterName, Some(5)));
        }
        MediaTypeParserError::Constraint { .. } => panic!("a constraint"),
        _ => panic!("another refusal"),
    }
    // The doctests of `MediaTypeParserError` and `BuildError` hold that a program cannot make one. A
    // `Reason` or a `Constraint` it can write, and the doctests do not say otherwise.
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
