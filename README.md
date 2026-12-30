# ltr8-http-rust

`ltr8-http` is a Rust library that reads a media type, the value of a `Content-Type` field:
[RFC 9110](https://www.rfc-editor.org/rfc/rfc9110) section 8.3.1 gives its form, its names are
[RFC 6838](https://www.rfc-editor.org/rfc/rfc6838) section 4.2's, and its structured syntax suffix
is [RFC 6839](https://www.rfc-editor.org/rfc/rfc6839)'s. It reads the value of an `Accept` field
and gives the weight it gives a media type (RFC 9110 section 12.5.1), and answers the questions of
the field grammar that both are made of (RFC 9110 section 5). It reads a text strictly and refuses
it with a reason and a place. Its one dependency is
[ltr8-unicode-units](https://crates.io/crates/ltr8-unicode-units), which counts a text's code
points and has none of its own. It needs no standard library and uses no `unsafe`.

A media type is a top-level type and a subtype, as in `text/html`, a subtype that may end in a
suffix that names the syntax beneath it, as `+json` does in `application/ld+json`, and parameters,
as in `charset=utf-8`. The library reads the value of a field, and no field: it finds no
`Content-Type` in a message, and it chooses no representation for a client.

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
use ltr8_http::{Constraint, MediaType, MediaTypeFormat, MediaTypeParserError, Reason};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A format reads a media type to its parts. The type, the subtype and the names are in lower
    // case.
    let media_type =
        MediaTypeFormat::STANDARD.read("Application/LD+JSON; Profile=\"a b\"; charset=UTF-8")?;
    assert_eq!(media_type.type_(), "application");
    assert_eq!(media_type.subtype(), "ld+json");
    assert_eq!(media_type.suffix(), Some("json"));
    // A parameter is found by its name in any case. A quoted value is read to what it holds, and
    // the value of `charset` is in lower case.
    assert_eq!(media_type.parameter("PROFILE"), Some("a b"));
    assert_eq!(media_type.parameter("charset"), Some("utf-8"));
    // The parameters are in order of their names.
    let parameters: Vec<_> = media_type.parameters().collect();
    assert_eq!(parameters, [("charset", "utf-8"), ("profile", "a b")]);

    // The same format writes one, in one spelling, into a `String` or a `Vec<u8>`.
    let mut text = String::new();
    MediaTypeFormat::STANDARD.write(&mut text, &media_type)?;
    assert_eq!(text, "application/ld+json;charset=utf-8;profile=\"a b\"");
    assert_eq!(media_type.to_string(), text);

    // A text that is no media type is refused with a reason and a byte index.
    let refused = MediaTypeFormat::STANDARD.read("text/html; charset").unwrap_err();
    assert!(matches!(
        refused,
        MediaTypeParserError::Syntax { reason: Reason::ParameterName, index: Some(18), .. }
    ));
    assert_eq!(
        refused.to_string(),
        "a parameter that is not a name and an equals sign, at byte 18"
    );

    // A format limits what it reads. Here only JSON, with no parameter, in 64 code points at most.
    static JSON: MediaTypeFormat = match MediaTypeFormat::builder()
        .max_length(64)
        .refuse_parameters(true)
        .suffixes(&["json"])
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    assert!(JSON.is_valid("application/vnd.api+json"));
    assert!(matches!(
        JSON.read("application/xml"),
        Err(MediaTypeParserError::Constraint { constraint: Constraint::Suffixes, .. })
    ));
    // A parameter is no part of its text, refused where it begins.
    assert!(matches!(
        JSON.read("application/json; charset=utf-8"),
        Err(MediaTypeParserError::Syntax { reason: Reason::Parameter, index: Some(18), .. })
    ));
    // A write is held to the same options.
    let xml: MediaType = "application/xml".parse()?;
    assert!(!JSON.is_writable(&xml));
    Ok(())
}
```

## The format

A `MediaTypeFormat` is one immutable value that reads a text and writes a media type, under the
same options. `MediaTypeFormat::STANDARD` is the format of no option, which `Default` answers too;
`MediaTypeFormat::builder()` makes another, with `min_length`, `max_length`, `refuse_parameters`,
`types` and `suffixes`, and `build()` refuses options that admit nothing with a `BuildError`. A
format is `Copy`, `Send` and `Sync`, holds nothing of what it read, and is built in a `const`. Its
accessors, `min_length()`, `max_length()`, `refuse_parameters()`, `types()` and `suffixes()`,
answer the options in force, the defaults included, so a format built again from them is equal to
the first.

| Method | Answers |
|---|---|
| `read(text)` | the media type, a `Result<MediaType, MediaTypeParserError>` |
| `read_str(text)` | the text as given, borrowed: a `Result<&str, _>`, judged as `read` judges it |
| `read_value(text, value)` | what the caller's function makes of the text as given and where its `/` and its subtype's end stand, with no media type made |
| `try_read`, `try_read_str`, `try_read_value` | the same, or `None` where the read refuses: no error is made |
| `is_valid(text)` | whether `read` reads it |
| `write(sink, &media_type)` | appends the media type's canonical text to a `String` or a `Vec<u8>` |
| `write_parts(sink, text, slash, subtype_end)` | appends a text whose parts stand where `read_value` hands them, as it is |
| `write_str(sink, text)` | appends the text as given, where `read_str` reads it |
| `is_writable(&media_type)`, `is_writable_parts(text, slash, subtype_end)`, `is_writable_str(text)` | whether the write writes it; it spells nothing, and allocates as What a judgement of a text allocates says |

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or
octets that are no UTF-8. A range of a larger text is read from a slice of it, and nothing is
copied. An index counts bytes from the start of what is given, and stands before a character. The
same UTF-8 gives the same answer as a `str` and as octets. `read_str` and `read_value` hand the
text as a `&str`, which an accepted text is, since every media type is ASCII.

Every read of one format reads the same texts, and refuses each with the same error. The value
function is called once, after the whole text is judged, and never for a text refused. `slash` is
the index of the `/`, and `subtype_end` the index where the subtype ends, at a `;`, a space, a tab
or the end.

**What a write writes.** `write` appends the canonical text that `Display` writes, and the format's
read of it answers an equal media type. A write is held to the format's options: the length of the
canonical text first, then a parameter under `refuse_parameters`, refused as a `Syntax` for
`Parameter` at the first parameter of that text, as the read of it would refuse it, and then `types`
and `suffixes`, as a read judges them; a refusal by one of those two is a `Constraint` whose `slash`
and `subtype_end` are in the text the write would have appended. That is the one place the read and
the write part: a length judges the spelling, and the canonical text may be shorter than the text
read, so a text read under a `min_length` may be refused to write, as `a/b ; c=d`, nine code points,
is written `a/b;c=d`, seven. `read_str` and `write_str` go both ways under every option, and so do
`read_value` and `write_parts`. A refused write appends nothing. `write_parts` panics where the text
is of a length the format admits, and either it holds a `/` and `slash` is not its first `/` or
`subtype_end` is not the first `;`, space or tab after it, or the text's end; or it holds no `/` and
either is not its length. A text of a length the format refuses is refused for it, whatever its
parts. Such parts are a fault of the caller's and no refusal, and `is_writable_parts` answers
`false` for them. `Display` and `to_string()` are held to no bound.

**A caller's own error.** Every read and write answers the library's `MediaTypeParserError`, which
holds nothing of the input. A caller that wants its own makes it at the call, where it holds the
text, the slice and the format, with `map_err` or a `From` of its own; the function is called for a
refusal alone, never by a quiet read or a check. The places a refusal by an option carries name the
type and the subtype in the caller's text:

```rust
use ltr8_http::{MediaType, MediaTypeFormat, MediaTypeParserError};

#[derive(Debug)]
struct FieldError {
    text: String,
    type_: Option<String>,
    error: MediaTypeParserError,
}

fn field(text: &str) -> Result<MediaType, FieldError> {
    static IMAGES: MediaTypeFormat = match MediaTypeFormat::builder().types(&["image"]).build() {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    IMAGES.read(text).map_err(|error| FieldError {
        text: text.to_owned(),
        type_: match error {
            MediaTypeParserError::Constraint { slash, .. } => Some(text[..slash].to_owned()),
            _ => None,
        },
        error,
    })
}

let refused = field("Text/HTML").unwrap_err();
assert_eq!((refused.text.as_str(), refused.type_.as_deref()), ("Text/HTML", Some("Text")));
```

### Lists made at run time

A format borrows its lists, so a list made while the program runs has to outlive the format. Leak
it once, at the start, and the format lives as long as the program does:

```rust
use ltr8_http::MediaTypeFormat;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The names come from a file or a flag. They are leaked once, and never freed.
    let names: Vec<&'static str> = ["text", "image"]
        .iter()
        .map(|name| &*Box::leak(name.to_string().into_boxed_str()))
        .collect();
    let types: &'static [&'static str] = Box::leak(names.into_boxed_slice());
    let format: MediaTypeFormat<'static> = MediaTypeFormat::builder().types(types).build()?;
    assert!(format.is_valid("image/png"));
    assert!(!format.is_valid("audio/ogg"));
    Ok(())
}
```

A format that borrows a list of a function cannot be kept past the function: it cannot be
returned, stored in a `static` or sent to a thread that outlives it, and the compiler says so.

### The media type of a refusal by an option

A refusal by an option holds no media type, since a refusal holds nothing of the text. A program
that wants the media type reads the text with no option on the media type, and with the same
`max_length` where the format raises it, and asks the format whether it writes it:

```rust
use ltr8_http::{Constraint, MediaTypeFormat, MediaTypeParserError};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let format = MediaTypeFormat::builder().max_length(4096).types(&["text"]).build()?;
    let text = format!("image/png;a={}", "b".repeat(2000));
    assert!(format.read(&text).is_err());
    let media_type = MediaTypeFormat::builder().max_length(4096).build()?.read(&text)?;
    assert!(!format.is_writable(&media_type));
    assert!(matches!(
        format.write(&mut String::new(), &media_type),
        Err(MediaTypeParserError::Constraint { constraint: Constraint::Types, .. })
    ));
    Ok(())
}
```

## The field grammar

`ltr8_http::field` answers what RFC 9110 section 5 says of a field, as functions. Each takes a
text, a `str` or octets, borrowed, and a range of a larger text is a slice of it. An index counts
bytes from the start of what is given, as every index of the library does.

| Function | Answers |
|---|---|
| `is_tchar(c)`, `is_ows_char(c)` | whether a `char` is a `tchar` (section 5.6.2), or a field's whitespace, a space or a tab (section 5.6.3) |
| `is_token(text)`, `is_field_name(text)` | whether a text is one or more `tchar` (sections 5.6.2 and 5.1) |
| `token_end(text)`, `token_start(text)` | where a run of `tchar` that begins the text ends, and where one that ends it begins |
| `ows_end(text)`, `ows_start(text)` | the same of a run of spaces and tabs: the step past the whitespace about a `,` or a `;` |
| `read_quoted_string(text)` | the value a quoted string (section 5.6.4) quotes, a `Cow<str>`, borrowed where it holds no `quoted-pair` |
| `read_field_value(text)` | the text as given, a `&str`, where it is a field value (section 5.5), which may be empty |
| `try_read_quoted_string`, `try_read_field_value`, `is_quoted_string`, `is_field_value` | the same, or `None`, or whether: no error is made |
| `write_token_or_quoted_string(sink, value)` | appends a value as a media type writes a parameter's: itself where it is a token, and otherwise quoted, a `\` before each `"` and `\` alone |
| `is_writable_token_or_quoted_string(value)` | whether that write writes it |
| `list_elements(text)` | the elements of a list (section 5.6.1), each the range of bytes it stands at, by an iterator |

A `tchar` is a letter, a digit or one of ``! # $ % & ' * + - . ^ _ ` | ~``, and a field's
whitespace is a space and a tab and nothing that `char::is_whitespace` takes. A quoted string is
`"`, characters and `quoted-pair`s, and `"`: a character in it is a tab, a space or visible ASCII
but `"` and `\`, and a `quoted-pair` is `\` and a tab, a space or visible ASCII. A field value is
visible ASCII, with spaces and tabs between and none at either end. Nothing beyond ASCII is read in
either: RFC 9110 admits `obs-text`, the octets 0x80 to 0xFF, and the library refuses it, as the
media type does. A media type's parameters are read and written by these same rules, through the
same code, so the two cannot part.

**The list** is split and not judged, as a recipient reads it: elements separated by commas, with
whitespace beside a comma, and empty elements, which are skipped. A `"` opens a quoted string
wherever it stands, and a comma in one separates nothing; a quoted string never closed runs to the
end. Whitespace at either end of the field is handed over with the element beside it, and a
control or a character beyond ASCII is its element's, each for the caller to judge by the
element's grammar. It is RFC 9110's list, not RFC 9651's List, and a comment's parentheses
delimit nothing in it. It is for a field whose elements are tokens, parameters and quoted strings,
as `Accept`'s are, and not for one whose element may hold a `"` or a `\` that is no quoted
string's: an entity-tag may end in `\` (section 8.8.3), so in `"abc\", "x"` the list takes the `\`
to escape the `"` and finds one element where `If-None-Match` holds two.

```rust
use ltr8_http::{FieldReason, field};

assert!(field::is_token("no-cache"));
assert!(field::is_field_name("Content-Type"));
assert_eq!(field::read_quoted_string("\"a \\\"b\\\"\"")?, "a \"b\"");
let mut text = String::new();
field::write_token_or_quoted_string(&mut text, "a b")?;
assert_eq!(text, "\"a b\"");
assert_eq!(field::ows_end(" \tb"), 2);
let elements: Vec<_> = field::list_elements(" , a, \"b,c\"").collect();
assert_eq!(elements, [3..4, 6..11]);
let refused = field::read_field_value("a\r\nb").unwrap_err();
assert_eq!((refused.reason, refused.index), (FieldReason::CrLfOrNul, 1));
# Ok::<(), ltr8_http::FieldSyntaxError>(())
```

RFC 9651's structured fields have a Token and a String of their own, and neither is this grammar's:
its Token begins with a letter or `*` and may hold `:` and `/`, and its String admits no tab and
escapes only `"` and `\`. No function here reads a structured field.

A refusal is a `FieldSyntaxError`, a `#[non_exhaustive]` struct of a `reason` and an `index`, which
holds nothing of the text. Faults are met from the left: a field value's leading whitespace first,
then each character, then trailing whitespace.

| Reason | What is wrong | Index |
|---|---|---|
| `NoOpeningQuote` | the text does not begin with `"` | 0 |
| `UnclosedQuote` | the quoted string has no closing `"` | the opening `"` |
| `QuotedPair` | a `\` not followed by a tab, a space or visible ASCII | the `\` |
| `QuotedCharacter` | a control, DEL or a character beyond ASCII in a quoted string, or in a value `write_token_or_quoted_string` is given | that character |
| `AfterClosingQuote` | the text goes on after the closing `"` | the byte after it |
| `LeadingWhitespace` | the field value begins with a space or a tab | 0 |
| `TrailingWhitespace` | the field value ends in spaces or tabs | the first of them |
| `CrLfOrNul` | a CR, an LF or a NUL in the field value, which RFC 9110 calls dangerous | that character |
| `Control` | another control, or DEL, in the field value | that character |
| `BeyondAscii` | a character beyond ASCII in the field value | that character |

`FieldReason` is `#[non_exhaustive]`: a minor version may add a reason. A refused write appends
nothing.

## Accept

`AcceptFormat::STANDARD.read(text)` reads the value of an `Accept` field (RFC 9110 section
12.5.1): the media ranges it lists, in the order it gives them, each with its weight.
`accept.weight(&media_type)` is the weight the field gives a media type, in thousandths.

```rust
use ltr8_http::{AcceptFormat, AcceptParserError, AcceptReason, MediaTypeFormat};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let text = "text/html, application/xhtml+xml, application/xml;q=0.9, */*;q=0.8";
    let accept = AcceptFormat::STANDARD.read(text)?;
    let types = MediaTypeFormat::STANDARD;
    assert_eq!(accept.weight(&types.read("text/html")?), 1000);
    assert_eq!(accept.weight(&types.read("application/xml")?), 900);
    assert_eq!(accept.weight(&types.read("image/png")?), 800);
    assert_eq!(accept.ranges()[3].type_(), "*");
    assert_eq!(accept.to_string(), text);

    // One range alone, as a caller that splits the list reads each element.
    let range = AcceptFormat::STANDARD.read_media_range("Text/*; Q=0.50")?;
    assert_eq!((range.subtype(), range.weight()), ("*", 500));
    assert!(range.matches(&types.read("text/plain")?));
    assert_eq!(range.to_string(), "text/*;q=0.5");

    // A weight is a qvalue, read by its grammar, and a refusal gives a reason and a byte index.
    assert!(matches!(
        AcceptFormat::STANDARD.read("text/html;q=0.1234"),
        Err(AcceptParserError::Syntax { reason: AcceptReason::Weight, index: 17, .. })
    ));
    Ok(())
}
```

**The text is the field's combined value.** A request may carry `Accept` on several field lines.
Its value is the lines' values in order, joined by commas (RFC 9110 sections 5.2 and 5.3), so a
caller with several lines joins them with `", "` and reads the one text.

**A media range** is `*/*`, `type/*` or `type/subtype`, each with parameters. It is a `MediaRange`,
a type of its own, since a range is a pattern over media types and not one: a `MediaTypeFormat`
refuses it, with the reason `MediaRange`. Its type and subtype are RFC 6838 names, as a media
type's are, or `*`; `*/html` is no range. Its parameters are read and compared as a media type's
are. A parameter named `q`, in any case and wherever it stands, is the range's weight and no
parameter of it, as RFC 9110 section 12.5.1 has a recipient read it: `text/html;q=0.5;level=1` is
`text/html;level=1` at 0.5. A second `q` is a repeated parameter.

**A weight** is RFC 9110 section 12.4.2's `qvalue`: `0` or `1`, then optionally `.` and up to three
digits, all zero after a `1`. It is read by that grammar and by no reader of a number, so `NaN`,
`.5`, `1e0`, `0.1234`, `1.001`, `2` and the quoted `"0.5"` are refused, and `0.` and `1.` are
read. `weight()` is a `u16` of thousandths, 0 to 1,000, and 1,000 where the range has no `q`: three
places are all a weight has, so it holds each exactly, and weights compare as integers.

**The list** is read by `field::list_elements`, RFC 9110 section 5.6.1's rule for a recipient:
empty elements, as in `text/html, , */*`, are counted for nothing, and so is whitespace beside a
comma. Section 5.5 has the parser of a field line exclude the whitespace at its ends, so a value
handed over has none, and the library refuses whitespace at the ends of the text beside no comma:
`" text/html"` and `"text/html "` are refused, and `"text/html, "` and `" ,text/html"` are read.

**The weight of a media type** is that of the most specific range that matches it. A range matches
a media type whose type is the range's, or the range's is `*`, whose subtype is the range's, or the
range's is `*`, and which has each of the range's parameters with the same value. `type/subtype` is
more specific than `type/*`, which is more specific than `*/*`; of two of one kind, the one with
more parameters is the more specific; and of two as specific, the first in the field. A media type
no range matches has the weight 0 (section 12.4.3). RFC 9110's Table 5 is a test, with the weight of
`text/html;level=3` as the verified erratum 7138 corrects it, 0.3.

**Present and empty, or absent.** The empty text, or one of empty elements alone such as `,`, is
an `Accept` of no range, and every media type's weight is then 0. So a caller that serves only
where the weight is above 0 answers a client that sends an empty `Accept` with 406 (Not
Acceptable), which section 12.4.1 allows, as it allows disregarding the field; which to do is the
caller's, and `accept.ranges().is_empty()` tells it that it has this case. A request with no
`Accept` field has no preference, which is no `Accept` value. The library has no method that
chooses a representation.

| Method | Answers |
|---|---|
| `read(text)` | the field, a `Result<Accept, AcceptParserError>` |
| `read_media_range(text)` | one element of the list alone, a `Result<MediaRange, _>`, by the code `read` reads each element with |
| `read_str(text)` | the text as given, borrowed, judged as `read` judges it |
| `try_read`, `try_read_media_range`, `try_read_str` | the same, or `None`: no error is made |
| `is_valid(text)`, `is_valid_media_range(text)` | whether the read reads it |
| `write(sink, &accept)`, `write_media_range(sink, &range)` | appends the canonical text to a `String` or a `Vec<u8>` |
| `write_str(sink, text)` | appends the text as given, where `read_str` reads it |
| `is_writable(&accept)`, `is_writable_media_range(&range)`, `is_writable_str(text)` | whether the write writes it |

An `AcceptFormat` has `min_length` and `max_length`, as a `MediaTypeFormat` has: 1,024 code points
by default and 8,192 at most, judged before anything else. Its builder, its accessors, `STANDARD`
and `Default` are as a media type's format's. A range alone is held to the same bounds, holds no
comma outside a quoted string, no whitespace at its start and none at its end after no `;`, and
the empty text is no range.

**What a write writes.** The canonical text of a range is its media type's, then `;q=` and the
weight in the fewest digits where it is not 1, as `;q=0` and `;q=0.05`; of a field, its ranges
joined by `", "`. `Display` writes it too, held to no bound. The format's read of it answers an
equal value. A write is held to the length of the canonical text, which may part from the text
read: `a/b,a/b`, of 7 code points, is written `a/b, a/b`, of 8, so a format with a `max_length` of
7 reads it and refuses to write it, and a range read under a `min_length` may be written shorter.
`read_str` and `write_str` go both ways under every option. A refused write appends nothing.

**Refused** with an `AcceptParserError`: `Syntax { reason, index }`, whose `AcceptReason` holds the
reasons of a media type by their names but `MediaRange`, of the range they are found in, and
`Weight`, a `q` whose value is no weight, at the first byte the `qvalue` grammar does not take, or
at the `"` of a quoted one; or `Length { constraint, count, bound }`, as a media type's. The ranges
are judged from the left, each wholly before the next, and each as a media type is, its weight
last. An index counts bytes from the start of the field. `NoSlash` is at the start of its range,
since a field has a place for every range. A refusal holds nothing of the text.

**A lenient reading.** `read` refuses the field for one malformed element. A caller that would
rather drop such an element walks the list itself and reads each element alone, which RFC 9110
section 2.4 allows: "Unless noted otherwise, a recipient MAY attempt to recover a usable protocol
element from an invalid construct." Over a field that `read` reads, it gives the same ranges:

```rust
use ltr8_http::{AcceptFormat, MediaRange, field};

let text = "text/html;q=0.9, image/png;q=2, */*;q=0.1";
let ranges: Vec<MediaRange> = field::list_elements(text)
    .filter_map(|at| AcceptFormat::STANDARD.try_read_media_range(&text[at]))
    .collect();
assert_eq!(ranges.len(), 2);
assert_eq!(ranges[1].weight(), 100);
```

The kept ranges are a `Vec<MediaRange>` and not an `Accept`: the library makes no `Accept` of
ranges a caller holds.

## The public surface

| Item | What it is |
|---|---|
| `MediaTypeFormat` | The format: `STANDARD`, `builder()`, the accessors, and the reads and writes above. `Copy`, `Eq`, `Hash`, `Debug`, `Default` |
| `MediaTypeFormatBuilder` | `min_length(n)`, `max_length(n)`, each a `u64`, `refuse_parameters(bool)`, `types(&names)`, `suffixes(&names)`, then `build()`, a `Result` |
| `Sink` | What a write appends to: `String` and `Vec<u8>`, and no other, the trait sealed |
| `MediaType` | A media type, made only by a read. `type_()`, `subtype()`, `suffix()`, `parameters()`, `parameter(name)`, `Clone`, `Display`, `Eq`, `Hash`, and `FromStr`, the read of `STANDARD` |
| `Parameters` | The iterator that `parameters()` gives |
| `MediaTypeParserError` | `Syntax { reason, index }`, `Length { constraint, count, bound }` or `Constraint { constraint, slash, subtype_end }` |
| `Reason` | Why a text is no media type |
| `Constraint` | Which option a text or a media type breaks: `MinLength` and `MaxLength` in a `Length`, `Types` and `Suffixes` in a `Constraint` |
| `BuildError` | Options that make no format, with a message that says why |
| `is_media_type_name(text)` | Whether a text is RFC 6838 section 4.2's `restricted-name` |
| `AcceptFormat` | The format of `Accept`: `STANDARD`, `builder()`, `min_length()`, `max_length()`, and the reads and writes above. `Copy`, `Eq`, `Hash`, `Debug`, `Default` |
| `AcceptFormatBuilder` | `min_length(n)`, `max_length(n)`, each a `u64`, then `build()`, a `Result` |
| `Accept` | An `Accept` field, made only by a read. `ranges()`, `weight(&media_type)`, `Clone`, `Display`, `Eq`, `Hash`, and `FromStr`, the read of `STANDARD` |
| `MediaRange` | A media range and its weight. `type_()`, `subtype()`, `parameters()`, `parameter(name)`, `weight()`, `matches(&media_type)`, `Clone`, `Display`, `Eq`, `Hash`, `FromStr` |
| `AcceptParserError` | `Syntax { reason, index }` or `Length { constraint, count, bound }` |
| `AcceptReason` | Why a text is no `Accept` or no media range |
| `field` | The module of the field grammar's functions, and `ListElements`, the iterator of `list_elements` |
| `FieldSyntaxError`, `FieldReason` | Why a text is no quoted string or no field value, or a value is not written, and where |

`MediaType` is a type of the library's own, since Rust has no type for a media type, and it holds
its parts in two allocations; `Accept` and `MediaRange` are too, a range a media type and its
weight, and a field a `Vec` of ranges made once at its size. `MediaTypeFormat` borrows its lists, so
it is `Copy`, and a `static` can hold one. The errors and the enums are `#[non_exhaustive]`: a minor
version may add a reason, a constraint or a kind, and a caller that matches every one keeps a
default arm.

## From 1.0

The parser and the value's reads are gone; each is a call on a format.

| 1.0 | Now |
|---|---|
| `MediaType::parse(text)` | `MediaTypeFormat::STANDARD.read(text)`; `FromStr` stays, and is that read |
| `MediaType::is_valid(text)` | `MediaTypeFormat::STANDARD.is_valid(text)` |
| `MediaTypeParser`, `MediaTypeParserBuilder` | `MediaTypeFormat`, `MediaTypeFormatBuilder` |
| `MediaTypeParser::ANY` | `MediaTypeFormat::STANDARD`, or `MediaTypeFormat::default()` |
| `parser.parse(text)`, `parser.is_valid(text)` | `format.read(text)`, `format.is_valid(text)` |
| `parser.violation(&media_type)` | `format.is_writable(&media_type)`, and the error of `format.write`, which judges the length too |
| `.min_length(n)`, `.max_length(n)` of a `usize` | the same of a `u64` |
| `MediaTypeParserError::Constraint { constraint, bound: Some(n) }` | `MediaTypeParserError::Length { constraint, count, bound: n }` |
| `MediaTypeParserError::Constraint { constraint, bound: None }` | `MediaTypeParserError::Constraint { constraint, slash, subtype_end }` |
| `.ok()` of a read | `try_read`, which makes no error |
| `media_type.to_string()` | the same, held to no bound; `format.write` is held to the format's |

A format given an option as its default is now equal to one where it is unset, since a format
holds the options in force: `builder().max_length(1024).build()` is `STANDARD`. The message of a
refusal of a length now gives the count and the bound.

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
next. Under `refuse_parameters` the first parameter is refused at its first character, before any
fault of its own, so `text/html;a` is refused for `Parameter` at 10 and not for `ParameterName` at
11; an empty parameter is none, so `text/html;` and `text/html; ;` are read. A name that repeats an
earlier one is found after its own value and before whatever follows it, so `text/plain;a=1;a=` is
refused for `NoValue` and `text/plain;a=1;a=2 ` for `DuplicateParameter`. So `te xt/*` is refused
for its range at 6, and not for its type at 2.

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
| `Parameter` | under `refuse_parameters`, a parameter: after a `;` and the spaces and tabs that follow it, a character other than `;` | that character; of a write of a media type, the first parameter of the canonical text it would have appended |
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

**A refusal of a length carries its count and its bound.** `Length { constraint, count, bound }`:
the `count` is the text's code points, and the `bound` the figure the length was held to, the
default 1,024 where `max_length` is not set. A refusal by `types` or `suffixes` is
`Constraint { constraint, slash, subtype_end }`: the index of the `/` and of the subtype's end, so
that a caller finds the type and the subtype in its own text. Each is a figure, and nothing of the
text. `MediaTypeParserError` is the base of the three kinds, as the enum of every refusal of a read
or a write; a later version may add a kind, so a `match` on it keeps an arm for the rest.

**A refusal holds nothing of the text.** Its message, its `Debug` and its fields have the reason,
the index, the option and its figures, and never the text, so it is safe to log. The message says
what is wrong and where, in bytes. A refusal by an option holds no media type: a write of one that
a caller has says whether the format writes it.

## The limits

A media type of more than 1,024 code points is refused before it is read, and a caller can raise
the limit, to 8,192 at most. A text of more than four times the limit in octets is refused with no
octet read, and so is one of fewer octets than `min_length`; the rest is counted no further than the
answer needs. The limit is the library's and no standard's: RFC 9110
bounds no field value, and RFC 6838 only a name. A longer text takes a reader of one's own.

The length is the code points of the text as it is written, its whitespace and its quoting with it,
each ill-formed subpart of UTF-8 one. It is refused with a message that says `code points`. A
text of a length the options refuse is refused for that, whatever else is wrong with it, as a
`Length` that has no index. The options are these, and each is unset until it is given.

| Option | Admits | Where it is not set |
|---|---|---|
| `min_length` | a text of at least this many code points, 0 or more | any length |
| `max_length` | a text of at most this many code points, 1 to 8,192 | 1,024 |
| `refuse_parameters` | where `true`, a media type with no parameter (`text/plain;` has none), a parameter refused as the text's syntax, for `Parameter` | `false` |
| `types` | a type that is one of the names, without regard to ASCII case | any type |
| `suffixes` | a subtype that is one of the names or ends in `+` and one of them | any subtype |

Options make no format where `types` or `suffixes` is empty, where `max_length` is 0 or above 8,192,
where `min_length` is above `max_length`, set or by default, where `types` holds a name that is no
`restricted-name`, or where `suffixes` holds one that is none or holds a `+`. `build()` then gives a
`BuildError` that says which. A `u64` cannot be below 0, so the options of a negative length that
other ports refuse cannot be written.

```rust
use ltr8_http::MediaTypeFormat;

fn main() -> Result<(), ltr8_http::BuildError> {
    // A media type of at most 4,096 code points, past the default of 1,024.
    let format = MediaTypeFormat::builder().max_length(4096).build()?;
    assert!(format.is_valid("text/plain"));
    assert_eq!(format.max_length(), 4096);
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
| a refusal for the length, by `is_valid` or `try_read` | 1,025 characters of ASCII, 1,024 the limit | 0.86 µs |
| a refusal for the length, by `is_valid` or `try_read` | 8,193 characters of ASCII, 8,192 the limit | 6.7 µs |
| a refusal for the length, by `is_valid` or `try_read` | 1,025 characters of two octets | 1.0 µs |
| a refusal for the length, by `is_valid` or `try_read` | 8,193 characters of two octets | 7.6 µs |
| a refusal for the length, by `is_valid` or `try_read` | 1,025 characters of three octets | 1.7 µs |
| a refusal for the length, by `is_valid` or `try_read` | 8,193 characters of three octets | 11.4 µs |
| a refusal for the length, settled by its octets, by `is_valid` or `try_read` | more than four times the limit in octets, of any size | 3 ns |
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
for 8,192: what the refusal of such a text costs. The rows of a refusal for the length are of
`is_valid`, `try_read` and the other quiet reads, which count to one code point past the limit, and
then no more, so they cost by the width of the characters: from 0.9 µs for ASCII to 11.4 µs for
characters of three octets, at the upper bound. They do not read the text at all where its octets
settle the answer, which a text of more than four times the limit in octets does: 3 ns, of any size.
A refused `read`, and every call that answers the error, counts the whole text for the error's
`count`, so its cost grows with the text's length. Measured again on the same machine: 1.2 µs for
1,025 characters of ASCII against 0.86 µs for `is_valid`, 23 µs for 8,193 characters of three
octets against 11.6 µs, and 311 µs for 1,000,000 octets of ASCII against 3 ns. A caller that needs
no count asks `is_valid` or `try_read`. The dearest refusal for the length is not one for the
length but for the form: a text of the limit's code points, in characters of four octets, is
counted whole and then refused, 20 µs at 8,192 code points, which is 32,768 octets.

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

**What a judgement of a text allocates.** A judgement of a text makes the two lists while it reads
the parameters, of where each stands and of their order, so that a repeated name is found by
halving, and gives them back: two allocations, of 12 bytes for each of k places, where k is the
fewer of the `;` after the subtype's end and a quarter of the octets after it. It makes them exactly
where the length is admitted, a `/` is found, the type and the subtype are names, and after the
subtype's end there are a `;` and at least four octets, whether a parameter stands there or not and
whether the text is refused or not: `a/b;c=d`, `a/b;;;;` and `a/b;  ;` make them, and `a/b`, `a/b;c`
and `a b;c=d` do not. Under `refuse_parameters` no parameter is kept, and no list is made
(`a_judgement_under_refuse_parameters_makes_no_list`). Of any other text it allocates nothing. The
calls that judge a text are `is_valid`, `read_str`, `try_read_str`, `read_value`, `try_read_value`,
`try_read`, `read`, `write_str`, `write_parts`, `is_writable_str` and `is_writable_parts`; a read
that answers a media type makes its two allocations beside them. A write of a value and a check of
one allocate nothing, but what the sink grows by. A text makes lists of at most 6,996 bytes at a
`max_length` of 1,024, and 56,148 at 8,192. The lists are the library's one allocation in a check: a
check with none would compare each name with every other, or hold a list of 4 KB on the stack at
every call.
`a_judgement_of_a_text_allocates_nothing_but_the_two_lists_of_a_text_with_room_for_a_parameter`
holds the rule and the bound of 1,024.

`AcceptFormat` judges each range so, a weight among its parameters and a type or a subtype of `*`
where a range admits it. A judgement of a field makes the two lists for each element with room, up
to the first refused, each given back before the next, and no list of ranges; a field of 8,192 code
points makes 2,048 allocations at most, since an element with room is at least seven octets and a
comma, 12,288 bytes for `a/b;;;;` given 1,024 times. The calls that judge a text are `is_valid`,
`read_str`, `try_read_str`, `write_str`, `is_writable_str`, `read`, `try_read`,
`is_valid_media_range`, `read_media_range` and `try_read_media_range`; a read that answers a value
makes its allocations beside them. A write of a value and a check of one allocate nothing, but what
the sink grows by. A refused `read` and `read_media_range` count the whole text for the error's
`count`, as a media type's does, at the same cost.
`a_judgement_of_a_field_or_a_range_allocates_nothing_but_the_two_lists_of_each_with_room` holds
the rule and the bound.

## Origin

This port is written from the hub's documents, its
[`docs/surface.md`](https://github.com/ltr8-io/ltr8-http/blob/main/docs/surface.md) and
[`docs/differences.md`](https://github.com/ltr8-io/ltr8-http/blob/main/docs/differences.md), from
its conformance suite,
[`conformance/cases/`](https://github.com/ltr8-io/ltr8-http/tree/main/conformance/cases) and the
contract in its README, and from the RFC Editor's text of RFC 9110 sections 5.1, 5.5, 5.6, 8.3,
12.4.2 and 12.5.1 with its verified erratum 7138, RFC 6838 sections 4.2 and 4.3, and RFC 6839. No
other port is its reference.

## Requirements

Rust 1.85 or later, edition 2024. The crate is `#![no_std]` and needs `alloc`, and so does its one
dependency, `ltr8-unicode-units` 1.0, which with its default `alloc` feature, which this crate
keeps, declares `extern crate alloc`: a target with no allocator builds neither. That dependency is
of the ltr8 family and has none of its own, which a test checks.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins, by the reader of case format version 3 that the Rust ports share
(`tests/reader/`), which needs git, and Python 3.13 or later for the hub's tool: `python3`, or the
one `LTR8_HUB_TOOLS_PYTHON` names.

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
