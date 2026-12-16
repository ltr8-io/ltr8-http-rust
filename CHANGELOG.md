# Changelog

What each version of `ltr8-http` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

- Changed: **a text's length counts code points.** `min_length` and `max_length` counted octets, and
  count code points, each ill-formed subpart of UTF-8 one and a character beyond U+FFFF one. The
  figures stay: 1,024 by default, 8,192 at most. A text of characters beyond ASCII that was refused
  for its length is now refused for its form, since no part of a media type is beyond ASCII, and a
  name of 127 letters and an octet from 0x80 to 0xBF is now refused for its length, since that
  octet is a 128th code point. The message of a refusal for a length says `code points`.
  ltr8-io/ltr8-http#28.
- Changed: **the crate depends on `ltr8-unicode-units` 1.0**, which counts the code points and has
  no dependency of its own, and needs `alloc` as this crate does. A refusal of a text of 8,192
  code points in characters of four octets makes lists of up to 56 KB, against 24.5 KB before.
  ltr8-io/ltr8-http#28.
- The conformance suite is pinned at the hub's commit that counts a limit in code points.
  ltr8-io/ltr8-http#28.

- Added: the first implementation, of the media type of RFC 9110 section 8.3.1, its names as
  RFC 6838 section 4.2 requires and its structured syntax suffix of RFC 6839: `MediaType`,
  `MediaTypeParser` and its options, `MediaTypeError`, and `is_media_type_name`. A text is anything
  that gives bytes, and an index counts bytes. ltr8-io/ltr8-http#19.
