# Changelog

What each version of `ltr8-http` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

- Added: the first release, of the media type of RFC 9110 section 8.3.1, its names as RFC 6838
  section 4.2 requires and its structured syntax suffix of RFC 6839: `MediaType`, read by
  `MediaType::parse`, `is_valid` and `FromStr`, and written as one canonical text by `Display`;
  `is_media_type_name`. A text is anything that gives bytes, and an index counts bytes.
  ltr8-io/ltr8-http#19.
- Added: `MediaTypeParser`, made by `MediaTypeParser::builder()`, with `min_length`, `max_length`,
  `allow_parameters`, `types` and `suffixes`, and `violation`, which judges a media type by them.
  A text's length counts code points, each ill-formed subpart of UTF-8 one: 1,024 by default and
  8,192 at most. ltr8-io/ltr8-http#28.
- Added: the refusals, `MediaTypeParserError`, a `#[non_exhaustive]` enum of `Syntax`, with a
  reason and an index, and `Constraint`, with the constraint and its `bound`, the figure a text's
  length was held to for `min_length` and `max_length`, and `None` for every other option. A
  refusal holds nothing of the text. `BuildError` refuses options that make no parser.
  ltr8-io/ltr8-http#42.
- Added: the crate depends on `ltr8-unicode-units` 1.0, which counts the code points, has no
  dependency of its own, and needs `alloc` as this crate does.
