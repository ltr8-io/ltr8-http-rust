# Changelog

What each version of `ltr8-http` changed. The versions are the project's, the same in every port.

## Unreleased

- Added: the first implementation, of the media type of RFC 9110 section 8.3.1, its names as
  RFC 6838 section 4.2 requires and its structured syntax suffix of RFC 6839: `MediaType`,
  `MediaTypeParser` and its options, `MediaTypeError`, and `is_media_type_name`. A text is anything
  that gives bytes, and an index counts bytes. ltr8-io/ltr8-http#19.
