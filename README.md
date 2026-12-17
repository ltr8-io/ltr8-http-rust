# ltr8-http-rust

`ltr8-http` is a Rust library that reads a media type, the value of a `Content-Type` field:
[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) section 8.3.1 gives its form, its names are
[RFC 6838](https://www.rfc-editor.org/rfc/rfc6838) section 4.2's, and its structured syntax suffix
is [RFC 6839](https://www.rfc-editor.org/rfc/rfc6839)'s. It reads a text strictly and refuses it
with a reason and a place. Its one dependency is
[ltr8-unicode-units](https://crates.io/crates/ltr8-unicode-units), which counts a text's code
points and has none of its own. It needs no standard library and uses no `unsafe`.

A media type is a top-level type and a subtype, as in `text/html`, a subtype that may end in a
suffix that names the syntax beneath it, as `+json` does in `application/ld+json`, and parameters,
as in `charset=utf-8`. The library reads the value of a field, and no field: it finds no
`Content-Type` in a message, and it does no content negotiation.

It is the Rust port of the ltr8-http project, one library in several languages, whose hub is
[ltr8-io/ltr8-http](https://github.com/ltr8-io/ltr8-http). The documentation of the ltr8 libraries
is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-http
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-http = "1.0"
```

## Use

```rust
use ltr8_http::{Constraint, MediaType, MediaTypeParser, MediaTypeParserError, Reason};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A media type is read to its parts. The type, the subtype and the names are in lower case.
    let media_type = MediaType::parse("Application/LD+JSON; Profile=\"a b\"; charset=UTF-8")?;
    assert_eq!(media_type.type_(), "application");
    assert_eq!(media_type.subtype(), "ld+json");
    assert_eq!(media_type.suffix(), Some("json"));
    // A parameter is found by its name in any case. A quoted value is read to what it holds, and
    // the value of `charset` is in lower case.
    assert_eq!(media_type.parameter("PROFILE"), Some("a b"));
    assert_eq!(media_type.parameter("charset"), Some("utf-8"));
    // The parameters are in order of their names, and the text is written in one spelling.
    let parameters: Vec<_> = media_type.parameters().collect();
    assert_eq!(parameters, [("charset", "utf-8"), ("profile", "a b")]);
    assert_eq!(
        media_type.to_string(),
        "application/ld+json;charset=utf-8;profile=\"a b\""
    );

    // A text that is no media type is refused with a reason and a byte index.
    let refused = MediaType::parse("text/html; charset").unwrap_err();
    assert!(matches!(
        refused,
        MediaTypeParserError::Syntax { reason: Reason::ParameterName, index: Some(18), .. }
    ));
    assert_eq!(
        refused.to_string(),
        "a parameter that is not a name and an equals sign, at byte 18"
    );

    // A parser limits what it reads. Here only JSON, with no parameter, in 64 code points at most.
    let json = MediaTypeParser::builder()
        .max_length(64)
        .allow_parameters(false)
        .suffixes(&["json"])
        .build()?;
    assert!(json.is_valid("application/vnd.api+json"));
    assert!(matches!(
        json.parse("application/xml"),
        Err(MediaTypeParserError::Constraint { constraint: Constraint::Suffixes, .. })
    ));
    Ok(())
}
```

### Lists made at run time

A parser borrows its lists, so a list made while the program runs has to outlive the parser. Leak
it once, at the start, and the parser lives as long as the program does:

```rust
use ltr8_http::MediaTypeParser;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The names come from a file or a flag. They are leaked once, and never freed.
    let names: Vec<&'static str> = ["text", "image"]
        .iter()
        .map(|name| &*Box::leak(name.to_string().into_boxed_str()))
        .collect();
    let types: &'static [&'static str] = Box::leak(names.into_boxed_slice());
    let parser: MediaTypeParser<'static> = MediaTypeParser::builder().types(types).build()?;
    assert!(parser.is_valid("image/png"));
    assert!(!parser.is_valid("audio/ogg"));
    Ok(())
}
```

A parser that borrows a list of a function cannot be kept past the function: it cannot be returned,
stored in a `static` or sent to a thread that outlives it, and the compiler says so.

### The media type of a refusal by an option

A refusal by an option holds no media type, since a refusal holds nothing of the text. A program
that wants the media type reads the text with no option on the media type, and with the same
`max_length` where the parser raises it, and asks the parser which option it breaks:

```rust
use ltr8_http::{Constraint, MediaTypeParser};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let parser = MediaTypeParser::builder().max_length(4096).types(&["text"]).build()?;
    let text = format!("image/png;a={}", "b".repeat(2000));
    assert!(parser.parse(&text).is_err());
    let media_type = MediaTypeParser::builder().max_length(4096).build()?.parse(&text)?;
    assert_eq!(parser.violation(&media_type), Some(Constraint::Types));
    Ok(())
}
```

`violation` judges `allow_parameters`, `types` and `suffixes`, which name a constraint on the
value. The two lengths are of the text, and a media type has no length to judge.

## The public surface

| Item | What it is |
|---|---|
| `MediaType` | A media type, made only by a read. `type_()`, `subtype()`, `suffix()`, `parameters()`, `parameter(name)`, `Display`, `Eq`, `Hash` |
| `MediaType::parse(text)`, `MediaType::is_valid(text)`, `FromStr` | The read with the default options, and whether a text is one |
| `MediaTypeParser`, `MediaTypeParser::builder()`, `MediaTypeParserBuilder`, `MediaTypeParser::ANY` | A reader with options, which the builder sets one at a time: `min_length`, `max_length`, `allow_parameters`, `types`, `suffixes`, and `build()` |
| `parser.parse(text)`, `parser.is_valid(text)`, `parser.violation(&media_type)` | The read, whether, and the option on a media type that a media type breaks, or none |
| `MediaTypeParserError`, `Reason`, `Constraint`, `BuildError` | Why a text is refused, which option a text or a media type breaks, and why options make no parser |
| `is_media_type_name(text)` | Whether a text is RFC 6838 section 4.2's `restricted-name` |
| `Parameters` | The iterator that `parameters()` gives |

A text is anything that gives its bytes, `T: AsRef<[u8]> + ?Sized`: a `str`, a `String`, or octets
that are no UTF-8. An index counts bytes, and stands before a character. A range of a larger text is
read from a slice of it, and an index then counts from the slice's start. The library has no read
that answers nothing where it refuses: `MediaType::parse(text).ok()` is it.

`MediaType` is a type of the library's own, since Rust has no type for a media type, and it holds
its parts in two allocations. `MediaTypeParser` borrows its lists, so it is `Copy`, and a `static`
can hold one. A minor version may add a reason or a constraint; a caller that matches every one
keeps a default arm.

## What is read

The text is `type "/" subtype parameters`.

- **The type and the subtype** are each 1 to 127 characters, the first a letter or a digit and each
  other a letter, a digit or one of `! # $ & - ^ _ . +`. This is RFC 6838 section 4.2's
  `restricted-name`, and it is narrower than RFC 9110's `token`, which the library does not read. A
  second `/` is a character of the subtype, and so refused.
- **Parameters** are `*( OWS ";" OWS [ parameter ] )`: a `;` with spaces and tabs about it, and a
  parameter or nothing, so `text/plain;` and `text/plain;;a=b` are media types. Whitespace that
  ends the text after no `;` is refused.
- **A parameter's name** is a token of any length, so `title*` is read. RFC 6838 section 4.3 gives
  it the grammar of a `restricted-name`, which has no place for the `*` of RFC 2231.
- **A parameter's value** is a token or a quoted string. A quoted string holds a tab, a space and
  visible ASCII, and a `\` before any of those. It does not hold `obs-text`: a character beyond
  ASCII, quoted or escaped, is refused.
- **A parameter named twice**, without regard to ASCII case, is refused (RFC 6838 section 4.3).
- **A media range**, with `*` as the type or the subtype, is refused: it is `Accept`'s pattern.

The value holds the type, the subtype and the parameters' names in lower case, the value of
`charset` in lower case (RFC 9110 section 8.3.2), and every other value as written. Two media
types are equal when those are. `Display` writes one canonical text: the type, `/`, the subtype,
and each parameter in ascending order of its name as `;name=value`, the value a token where it is a
non-empty run of token characters and otherwise a quoted string, `"` and `\` escaped by `\`, with
no whitespace. RFC 9110 chooses no spelling, so this one is the library's. It reads back as the
same media type and is never longer than the text it came from.

The library judges the octets itself. It never calls a function of the standard library that reads
more than the RFCs do, such as `char::is_alphanumeric`, which takes letters of every script.

## What it refuses

A refusal is a `MediaTypeParserError`, with a reason and an index of bytes, or a constraint. The
first fault in this order is the one given: the `/`, a media range, the type by its length and then
its characters, the subtype the same way, then the parameters from the left, each wholly before the
next. A name that repeats an earlier one is found after its own value and before whatever follows
it, so `text/plain;a=1;a=` is refused for `NoValue` and `text/plain;a=1;a=2 ` for
`DuplicateParameter`. So `te xt/*` is refused for its range at 6, and not for its type at 2.

| Reason | What is wrong | Index |
|---|---|---|
| `NoSlash` | the text holds no `/` | none |
| `MediaRange` | the type or the subtype is `*` | the `*` that is the type, or else the one that is the subtype |
| `TypeLength` | the type is empty, of no octet, or longer than 127 characters | 0 |
| `TypeCharacter` | a character a type may not hold where it stands | that character |
| `SubtypeLength` | the subtype is empty, of no octet, or longer than 127 characters | the subtype's first |
| `SubtypeCharacter` | a character a subtype may not hold where it stands | that character |
| `TrailingWhitespace` | spaces or tabs end the text after no `;` | the first of them |
| `Separator` | a character other than `;` where a `;` or the end belongs | that character |
| `ParameterName` | a parameter that is not a name and a `=` | the byte after the name |
| `UnclosedQuote` | a quoted value with no closing `"` | the opening `"` |
| `QuotedPair` | a `\` not followed by a tab, a space or visible ASCII | the `\` |
| `QuotedCharacter` | a control, DEL or a character beyond ASCII in a quoted value | that character |
| `NoValue` | a `=` followed by neither a quoted value nor a token character | the byte after it |
| `DuplicateParameter` | a name that an earlier parameter has | the later name |

**A text that is octets.** The length of a name counts code points, as ltr8-unicode-units counts
them: each well-formed character is one, and each maximal subpart of an ill-formed sequence is one
(Unicode section 3.9), whether or not the octets are UTF-8. Every other rule takes the
octets one at a time, and an octet beyond ASCII is outside every part of a media type: a character
is refused at its first octet. A name is empty where it holds no octet, so the octet 0xBF alone is
refused for its character, and 127 letters and 0xBF are 128 code points.

**A refusal of a constraint carries its `bound`.** `Constraint { constraint, bound }`: for
`min_length` and `max_length` the `bound` is `Some` of the figure the length was held to, in code
points, the default 1,024 where `max_length` is not set; for every other option it is `None`. It is
the option's figure and nothing of the text. `MediaTypeParserError` is the base of the two kinds, as
the enum of every refusal of a parse; a later version may add a kind, so a `match` on it keeps an
arm for the rest.

**A refusal holds nothing of the text.** Its message, its `Debug` and its fields have the reason,
the index and the option, and never the text, so it is safe to log. The message says what is wrong
and where, in bytes. A refusal of a constraint holds no media type: `violation` judges one that a
caller has.

## The limits

A media type of more than 1,024 code points is refused before it is parsed, and a caller can raise
the limit, to 8,192 at most. A text of more than four times the limit in octets is refused with no
octet read, and so is one of fewer octets than `min_length`; the rest is counted no further than the
answer needs. The limit is the library's and no standard's: RFC 9110
bounds no field value, and RFC 6838 only a name. A longer text takes a parser of one's own.

The length is the code points of the text as it is written, its whitespace and its quoting with it,
each ill-formed subpart of UTF-8 one. It is refused with a message that says `code points`. A
text of a length the options refuse is refused for that, whatever else is wrong with it, as a
`Constraint` that has no index. The options are these, and each is unset until it is given.

| Option | Admits | Where it is not set |
|---|---|---|
| `min_length` | a text of at least this many code points, 0 or more | any length |
| `max_length` | a text of at most this many code points, 1 to 8,192 | 1,024 |
| `allow_parameters` | where `false`, a media type with no parameter (`text/plain;` has none) | `true` |
| `types` | a type that is one of the names, without regard to ASCII case | any type |
| `suffixes` | a subtype that is one of the names or ends in `+` and one of them | any subtype |

Options make no parser where `types` or `suffixes` is empty, where `max_length` is 0 or above 8,192,
where `min_length` is above `max_length`, set or by default, where `types` holds a name that is no
`restricted-name`, or where `suffixes` holds one that is none or holds a `+`. `build()` then gives a
`BuildError` that says which. A `usize` cannot be below 0, so the options of a negative length that
other ports refuse cannot be written.

```rust
use ltr8_http::MediaTypeParser;

fn main() -> Result<(), ltr8_http::BuildError> {
    // A media type of at most 4,096 code points, past the default of 1,024.
    let parser = MediaTypeParser::builder().max_length(4096).build()?;
    assert!(parser.is_valid("text/plain"));
    Ok(())
}
```

## How much it costs

Measured with `examples/measure.rs`, in release mode, on an Apple M-series laptop, over many calls,
the best of five runs, with the answer checked before the clock starts and only the call timed.

| Call | Text | Time |
|---|---|---|
| a read | `text/html; charset=utf-8`, 24 octets | 135 to 150 ns |
| a read | 1,024 octets: 170 parameters of three letters | 11.6 µs |
| a read | 8,192 octets: 1,364 parameters of three letters | 128 to 129 µs |
| a read, the dearest | 1,024 octets: 214 parameters of one and two characters, in descending order | 15.3 to 16.1 µs |
| a read, the dearest | 8,192 octets: 1,648 such parameters | 201 to 203 µs |
| a refusal | the three-letter text, the fault at the last octet, in 1,024 octets | 10.0 to 10.4 µs |
| a refusal | the same, in 8,192 octets | 117 µs |
| a refusal, the dearest | the short names in descending order, the fault at the last octet, in 1,024 octets | 14.8 to 14.9 µs |
| a refusal, the dearest | the same, in 8,192 octets | 195 µs |
| a refusal for the length | 1,025 characters of ASCII, 1,024 the limit | 0.86 µs |
| a refusal for the length | 8,193 characters of ASCII, 8,192 the limit | 6.7 µs |
| a refusal for the length | 1,025 characters of two octets | 1.0 µs |
| a refusal for the length | 8,193 characters of two octets | 7.6 µs |
| a refusal for the length | 1,025 characters of three octets | 1.7 µs |
| a refusal for the length | 8,193 characters of three octets | 11.4 µs |
| a refusal for the length, settled by its octets | more than four times the limit in octets, of any size | 3 ns |
| a refusal for the form, after a count of all the limit | 1,024 characters of four octets, with no `/` | 2.8 µs |
| a refusal for the form, after a count of all the limit | 8,192 characters of four octets, with no `/` | 20 µs |
| a refusal for the form, after a count of all the limit | 8,192 characters of three octets, with no `/` | 18 µs |
| a refusal for the form, after a count of all the limit | 8,192 characters of four octets, in a quoted value | 15 µs |

The dearest text is the one that the search for a repeated name likes least. Each name is put in
its place among those before it, which is found by halving, and then everything after that place
moves up by one. Names of one and two characters are the shortest, so a text holds the most of them,
and in descending order each goes to the front. At 8,192 octets the cost is 25 ns an octet, where
the same text of three-letter names in ascending order costs 16 and one long value costs 2 to 3. The
work does not grow in step with the length: from 1,024 octets to 8,192 the dearest text goes from
15 to 25 ns an octet. Most of the cost of a refusal is the cost of the read up to the fault, since
the text is read once from the left. A text of 8,192 octets is read in 0.2 ms or less.

A text of no more octets than the limit is not counted, since it cannot hold more code points than
it has octets, and every media type that is read is ASCII, so no read row above holds a count. A
text one octet past the limit is counted, which costs 0.8 µs for 1,024 octets of ASCII and 6.7 µs
for 8,192: what the refusal of such a text costs. A refusal for the length is that count, to one
code point past the limit, and then no more, so it costs by the width of the characters: from 0.9 µs
for ASCII to 11.4 µs for characters of three octets, at the upper bound. It is not read at all where
its octets settle the answer, which a text of more than four times the limit in octets does: 3 ns,
of any size. The dearest refusal for the length is not one for the length but for the form: a text
of the limit's code points, in characters of four octets, is counted whole and then refused, 20 µs
at 8,192 code points, which is 32,768 octets.

**Memory.** A value keeps its octets in two allocations: the type, the subtype, and each name and
value, one after the other, and two bytes for where each ends. `text/html; charset=utf-8` keeps 20
octets and 8, and the struct is 32 bytes. The 1,364 parameters of an 8,192-octet text keep about
10.9 KB. A read holds two lists beside them while it reads, of 10 and 2 bytes for as many
parameters as the text has `;`, at most a quarter of its octets, and gives them back: 12 bytes
times 1,364 is 16 KB. A text that is refused makes those lists and no more. A text of 8,192 code
points may be of 32,768 octets, so a quarter of its octets is more than a quarter of 8,192: the
lists of a text of 4,679 `;` and 3,510 characters of four octets reach 56 KB, which is refused
at the first of those characters. A test counts every allocation, and holds that ceiling
(`a_refusal_of_the_most_octets_makes_lists_of_56_kb_at_most`).

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]` and needs `alloc`, and so does its one
dependency, `ltr8-unicode-units` 1.0, which with its default `alloc` feature, which this crate keeps,
declares `extern crate alloc`: a target with no allocator builds neither. That dependency is of
the ltr8 family and has none of its own, which a test checks.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins.

## Issues and contributions

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub lists](https://github.com/ltr8-io/ltr8-http/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-http/issues), whichever port it concerns. Pull requests
are not accepted here: the ports must answer alike, so a change is made by the project across
every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-http/blob/main/CONTRIBUTING.md) gives the
policy in full.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-http-rust/blob/main/LICENSE).
