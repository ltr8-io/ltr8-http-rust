//! Reads a media type, as RFC 9110 section 8.3.1 writes it in a `Content-Type` field, its names as
//! RFC 6838 section 4.2 requires and its structured syntax suffix as RFC 6839 defines it.
//!
//! - [`MediaType`] is a media type: its type, its subtype, its parameters and its suffix, and the
//!   canonical text it is written as.
//! - [`MediaTypeFormat`] reads a media type and writes one, under options that limit the length of
//!   a text and what is admitted. [`MediaTypeFormat::STANDARD`] is the format of no option.
//! - [`MediaTypeParserError`] says why a text is refused, and where, by a [`Reason`] and an index,
//!   or the [`Constraint`] that an option makes.
//! - [`is_media_type_name`] answers whether a text is a `restricted-name`.
//!
//! A text is anything that gives its bytes, a `str` or octets, and an index counts bytes. A limit
//! on its length counts code points. The library's one dependency is `ltr8-unicode-units`, which
//! counts them. The library needs `alloc`, and so does that dependency, which with its
//! default `alloc` feature, which this crate keeps, declares `extern crate alloc`.
//!
//! ```
//! use ltr8_http::MediaTypeFormat;
//!
//! let media_type = MediaTypeFormat::STANDARD.read("application/ld+json; charset=UTF-8")?;
//! assert_eq!(media_type.suffix(), Some("json"));
//! let mut text = String::new();
//! MediaTypeFormat::STANDARD.write(&mut text, &media_type)?;
//! assert_eq!(text, "application/ld+json;charset=utf-8");
//! # Ok::<(), ltr8_http::MediaTypeParserError>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
// The unit tests count with a thread-local, which only the standard library has.
#[cfg(test)]
extern crate std;

mod error;
mod format;
mod media_type;
mod read;
mod sink;

pub use error::{BuildError, Constraint, MediaTypeParserError, Reason};
pub use format::{MediaTypeFormat, MediaTypeFormatBuilder};
pub use media_type::{MediaType, Parameters, is_media_type_name};
pub use sink::Sink;

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
