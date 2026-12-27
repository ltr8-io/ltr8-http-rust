//! The public surface: what a program may rely on of the types.

use std::any::TypeId;
use std::error::Error;
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::str::FromStr;

use ltr8_http::{
    BuildError, Constraint, MediaType, MediaTypeFormat, MediaTypeFormatBuilder,
    MediaTypeParserError, Parameters, Reason, Sink,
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
}

fn copy_eq_hash<T: Copy + Eq + Hash>() {}

#[test]
fn every_public_type_but_the_media_type_is_copy_eq_and_hash() {
    copy_eq_hash::<MediaTypeFormat<'static>>();
    copy_eq_hash::<MediaTypeFormatBuilder<'static>>();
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
        .allow_parameters(false)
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
