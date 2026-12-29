# Changelog

What each version of `ltr8-http` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

The parser is replaced by a format, one value that reads a media type and writes it under the same
options (Refs ltr8-io/ltr8-io-standards#99). Each break below is against 1.0.0.

Removed:

- `MediaTypeParser` and `MediaTypeParserBuilder`, with `ANY`, `builder()`, `parse`, `is_valid` and
  `violation`.
- `MediaType::parse` and `MediaType::is_valid`. `FromStr` stays, as the read of
  `MediaTypeFormat::STANDARD`.
- `MediaTypeParserError::Constraint { constraint, bound }`, which is now `Length` for a length and
  `Constraint` with the places of the type and the subtype for every other option.

Added:

- `MediaTypeFormat`, `Copy` and `const`: `STANDARD`, the format of no option, which `Default`
  answers too, and `builder()`, a `MediaTypeFormatBuilder` with `min_length`, `max_length`,
  `allow_parameters`, `types` and `suffixes`, whose `build()` answers a `BuildError` for options
  that admit nothing. `min_length()`, `max_length()`, `allow_parameters()`, `types()` and
  `suffixes()` answer the options in force, the defaults included, and two formats are equal where
  those are.
- The reads `read`, `read_str`, the text as given and borrowed, and `read_value`, which hands a
  caller's function the text as given, the index of its `/` and the index where its subtype ends;
  `try_read`, `try_read_str` and `try_read_value`, which answer `None` and make no error; and
  `is_valid`. Each takes a `str` or octets, and a range is a slice.
- The writes `write`, of a media type in its canonical text, `write_parts`, of a text by the parts
  `read_value` hands, and `write_str`, of a text as given, into a `String` or a `Vec<u8>`, and
  `is_writable`, `is_writable_parts` and `is_writable_str`. `Sink` is the sealed trait of the two
  sinks. `write_parts` panics where the text is of a length the format admits, and either it
  holds a `/` and `slash` is not its first `/` or `subtype_end` is not the first `;`, space or
  tab after it, or the text's end; or it holds no `/` and either is not its length. A text of a
  length the format refuses is refused for it, whatever its parts.
- `MediaTypeParserError::Length { constraint, count, bound }`: which bound, the length counted in
  code points, and the bound.
- `MediaTypeParserError::Constraint { constraint, slash, subtype_end }`: the option on the media
  type broken, the index of the `/` and the index where the subtype ends.

Changed:

- `min_length` and `max_length` take a `u64`, and were a `usize`; the bound of a length refusal is
  a `u64`, and was an `Option<usize>`.
- A write is held to the format's options, the length of the canonical text first, as a read is:
  `MediaTypeFormat::STANDARD` refuses to write a media type of more than 1,024 code points.
  `Display` is held to no bound. `violation` judged no length; `is_writable` judges it.
- A format given an option as its default, as a `max_length` of 1,024, is equal to one given none.
- A refusal's message names the length and the bound: "the text is 4 code points, longer than
  max_length, 3".

## 1.0.0 - 2026-12-17

The first release. It reads the media type of RFC 9110 section 8.3.1, its names as RFC 6838
section 4.2 requires and its structured syntax suffix of RFC 6839.

- `MediaType` is read by `MediaType::parse`, `is_valid` and `FromStr`, and written as one canonical
  text by `Display`. `is_media_type_name` judges a name. A text is anything that gives bytes, and an
  index counts bytes. ltr8-io/ltr8-http#19.
- `MediaTypeParser`, made by `MediaTypeParser::builder()`, has `min_length`, `max_length`,
  `allow_parameters`, `types` and `suffixes`, and `violation` judges a media type by them. A text's
  length counts code points, each ill-formed subpart of UTF-8 one: 1,024 by default and 8,192 at
  most. ltr8-io/ltr8-http#28.
- A refusal is a `MediaTypeParserError`, a `#[non_exhaustive]` enum of `Syntax`, with a reason and
  an index, and `Constraint`, with the constraint and its `bound`, the figure a text's length was
  held to for `min_length` and `max_length`, and `None` for every other option. A refusal holds
  nothing of the text. `BuildError` refuses options that make no parser. ltr8-io/ltr8-http#42.
- The crate depends on `ltr8-unicode-units` 1.0, which counts the code points, has no dependency of
  its own, and needs `alloc` as this crate does.
