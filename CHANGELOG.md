# Changelog

What each version of `ltr8-http` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## 1.1.0 - YYYY-MM-DD

The parser is replaced by a format, one value that reads a media type and writes it under the same
options (Refs ltr8-io/ltr8-io-standards#99). Each break below is against 1.0.0.

The tests read the hub's suite at version 3 of the case format, through the reader the Rust ports
share. The published crate is unchanged by it.

Removed:

- `MediaTypeParser` and `MediaTypeParserBuilder`, with `ANY`, `builder()`, `parse`, `is_valid` and
  `violation`.
- `MediaType::parse` and `MediaType::is_valid`. `FromStr` stays, as the read of
  `MediaTypeFormat::STANDARD`.
- `MediaTypeParserError::Constraint { constraint, bound }`, which is now `Length` for a length and
  `Constraint` with the places of the type and the subtype for every other option.
- The option `allow_parameters`, `true` where unset, and `Constraint::AllowParameters`, its
  refusal, with no alias. In its place is `refuse_parameters`, below. A caller that set
  `allow_parameters(false)` sets `refuse_parameters(true)`, and one that matched
  `Constraint::AllowParameters` matches `MediaTypeParserError::Syntax` with
  `Reason::Parameter`. ltr8-io/ltr8-http#56.

Added:

- `MediaTypeFormat`, `Copy` and `const`: `STANDARD`, the format of no option, which `Default`
  answers too, and `builder()`, a `MediaTypeFormatBuilder` with `min_length`, `max_length`,
  `refuse_parameters`, `types` and `suffixes`, whose `build()` answers a `BuildError` for options
  that admit nothing. `min_length()`, `max_length()`, `refuse_parameters()`, `types()` and
  `suffixes()` answer the options in force, the defaults included, and two formats are equal where
  those are.
- `refuse_parameters(bool)`, `false` where unset, and `Reason::Parameter`. Under `true` a media
  type with a parameter is no text of the format: a read refuses it as a `Syntax` for `Parameter`
  at the parameter's first character, after the `;` and the spaces and tabs that follow it,
  judged at the first parameter and before any fault of its own, and a write of a media type with
  a parameter refuses it for `Parameter` as the read of its canonical text would, at the first
  parameter of that text, after the length and before `types` and `suffixes`. An empty parameter
  is none, so `text/plain;` and `text/plain; ;` are read. Only the media type takes the option.
  ltr8-io/ltr8-http#56.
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
- `MediaTypeParserError::Constraint { constraint, slash, subtype_end }`: `types` or `suffixes`
  broken, the index of the `/` and the index where the subtype ends.
- `field`, a module of RFC 9110 section 5's field grammar, as functions of a `str` or octets, an
  index in bytes: `is_tchar`, `is_ows_char`, `is_token`, `is_field_name`, `token_end`,
  `token_start`, `ows_end` and `ows_start`; `read_quoted_string`, a `Cow<str>` of the value quoted,
  `try_read_quoted_string` and `is_quoted_string`; `read_field_value`, `try_read_field_value` and
  `is_field_value`; `write_token_or_quoted_string`, which writes a value as a media type writes a
  parameter's, and `is_writable_token_or_quoted_string`; and `list_elements`, RFC 9110 section
  5.6.1's list split as a recipient reads it, an iterator of `ListElements` of the elements'
  ranges. Nothing beyond ASCII is read. ltr8-io/ltr8-http#52.
- `FieldSyntaxError`, the field grammar's refusal, with a `reason` of ten `FieldReason`s and an
  `index`. It holds nothing of the text.
- `Accept`, the value of an `Accept` field, read by an `AcceptFormat`: its `MediaRange`s in the
  field's order, `ranges()`, read by the list rule, and `weight(&media_type)`, the weight of the
  most specific range that matches, by RFC 9110 section 12.5.1, 0 where none does.
  `MediaRange` is a range and its weight, a `u16` of thousandths read by the `qvalue` grammar,
  with `type_()`, `subtype()`, `parameters()`, `parameter(name)` and `matches(&media_type)`. A `q`
  in any case, wherever it stands, is the weight. Each has `Display`, its canonical text, and
  `FromStr`. ltr8-io/ltr8-http#53.
- `AcceptFormat`, `Copy` and `const`, with `STANDARD` and `builder()`, an `AcceptFormatBuilder` of
  `min_length` and `max_length`, 1,024 code points by default and 8,192 at most: `read`,
  `read_media_range` and `read_str`, `try_read`, `try_read_media_range` and `try_read_str`,
  `is_valid` and `is_valid_media_range`; `write`, `write_media_range` and `write_str`, and
  `is_writable`, `is_writable_media_range` and `is_writable_str`. A write is held to the length of
  the canonical text, which for an `Accept` may be longer than the text read.
- `AcceptParserError`: `Syntax { reason, index }`, with an `AcceptReason` of fourteen, the media
  type's reasons but `MediaRange`, and `Weight`; and `Length { constraint, count, bound }`.

Changed:

- `min_length` and `max_length` take a `u64`, and were a `usize`; the bound of a length refusal is
  a `u64`, and was an `Option<usize>`.
- A write is held to the format's options, the length of the canonical text first, as a read is:
  `MediaTypeFormat::STANDARD` refuses to write a media type of more than 1,024 code points.
  `Display` is held to no bound. `violation` judged no length; `is_writable` judges it.
- A format given an option as its default, as a `max_length` of 1,024, is equal to one given none.
- A refusal's message names the length and the bound: "the text is 4 code points, longer than
  max_length, 3".
- A media type's parameter values are spelled by the field grammar's code, and its parameters read
  by the same quoted string. No answer changes.
- The conformance suite, at the commit `scripts/fetch-references.sh` pins, holds the cases of the
  field grammar and of `Accept`, and the cases of `refuse_parameters` in place of those of
  `allow_parameters`.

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
