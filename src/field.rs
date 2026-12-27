//! RFC 9110 section 5's grammar of a field, as questions a caller asks of a text apart from any
//! media type: whether a character is a `tchar`, whether a text is a `token` or a field name and
//! where a run of `tchar` or of whitespace ends, a `quoted-string` and the text it quotes, a value
//! written as a token where it is one and quoted otherwise, whether a text is a field value, and
//! where the elements of a list begin and end. A media type's parameters are read and written by
//! these same rules, and [`AcceptFormat`](crate::AcceptFormat) reads its list by the list's.
//!
//! - A `tchar` is a letter or a digit of ASCII, or one of ``! # $ % & ' * + - . ^ _ ` | ~``
//!   (section 5.6.2), and a `token` one or more of them. A field name is a token (section 5.1).
//! - A `quoted-string` is `"`, then characters and `quoted-pair`s, then `"` (section 5.6.4). A
//!   character in it is a tab, a space or a visible ASCII character but `"` and `\`; a
//!   `quoted-pair` is `\` and a tab, a space or a visible ASCII character, and stands for the
//!   character after the `\`.
//! - A field value is visible ASCII characters, with spaces and tabs between them and none at
//!   either end (section 5.5). It may be empty.
//! - The whitespace of a field, section 5.6.3's `OWS`, `RWS` and `BWS`, is spaces and tabs and
//!   nothing else.
//! - A list-based field's value is elements separated by commas, with whitespace beside them, and
//!   empty elements that a recipient ignores (section 5.6.1).
//!
//! **Not RFC 9651's.** A structured field has a Token and a String of its own, and neither is this
//! grammar's: its Token begins with a letter or `*` and may hold `:` and `/`, and its String admits
//! no tab and escapes `"` and `\` alone. No question here reads a structured field.
//!
//! **Nothing beyond ASCII.** RFC 9110 admits `obs-text`, the octets 0x80 to 0xFF, in a field value,
//! in a quoted string and after a `\`. A text here is a `str` or octets, and the library cannot
//! tell a field read one character an octet from one decoded as UTF-8, so it refuses every octet
//! from 0x80, as it does in a media type. Each octet is judged alone, and a character of several
//! octets is refused at its first.
//!
//! A text is anything that gives its bytes, borrowed, and a range of a larger text is a slice of
//! it. An index counts bytes from the start of what is given. No question bounds the length of its
//! text, and each takes time linear in it: a caller that holds a field to a length holds these to
//! it. A refusal is a [`FieldSyntaxError`], which holds nothing of the text.
//!
//! ```
//! use ltr8_http::field;
//!
//! assert!(field::is_token("max-age"));
//! assert_eq!(field::read_quoted_string(r#""a\"b""#)?, "a\"b");
//! let mut written = String::new();
//! field::write_token_or_quoted_string(&mut written, "a b")?;
//! assert_eq!(written, "\"a b\"");
//! let list = "a, , b;q=\"x,y\"";
//! let elements: Vec<&str> = field::list_elements(list).map(|at| &list[at]).collect();
//! assert_eq!(elements, ["a", "b;q=\"x,y\""]);
//! # Ok::<(), ltr8_http::FieldSyntaxError>(())
//! ```

use alloc::borrow::Cow;
use alloc::string::String;
use core::iter::FusedIterator;
use core::ops::Range;
use core::str;

use crate::error::{FieldReason, FieldSyntaxError};
use crate::sink::Sink;

/// Whether `c` is RFC 9110 section 5.6.2's `tchar`: a letter or a digit of ASCII, or one of
/// ``! # $ % & ' * + - . ^ _ ` | ~``.
#[must_use]
pub const fn is_tchar(c: char) -> bool {
    c.is_ascii() && is_token_octet(c as u8)
}

/// Whether `c` is the whitespace of a field: a space or a tab, the characters of RFC 9110 section
/// 5.6.3's `OWS`, `RWS` and `BWS`, and nothing else. It is not [`char::is_whitespace`], which
/// takes a line feed and more.
#[must_use]
pub const fn is_ows_char(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

/// Whether the text is RFC 9110 section 5.6.2's `token`: one or more `tchar`. It is not RFC 9651's
/// Token, which begins with a letter or `*` and may hold `:` and `/`.
#[must_use]
pub fn is_token<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
    let text = text.as_ref();
    !text.is_empty() && token_end(text) == text.len()
}

/// Whether the text is a field name, RFC 9110 section 5.1's `token`. Field names compare without
/// ASCII case, which this does not judge.
#[must_use]
pub fn is_field_name<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
    is_token(text)
}

/// Where the run of `tchar` that begins the text ends: 0 where its first character is none, and
/// its length where every one is.
#[must_use]
pub fn token_end<T: AsRef<[u8]> + ?Sized>(text: &T) -> usize {
    let text = text.as_ref();
    text.iter()
        .position(|&octet| !is_token_octet(octet))
        .unwrap_or(text.len())
}

/// Where the run of `tchar` that ends the text begins: its length where its last character is
/// none, and 0 where every one is. A reader that has met the `=` after a parameter's name finds
/// the name's start so, from the slice that ends at the `=`.
#[must_use]
pub fn token_start<T: AsRef<[u8]> + ?Sized>(text: &T) -> usize {
    let text = text.as_ref();
    text.iter()
        .rposition(|&octet| !is_token_octet(octet))
        .map_or(0, |at| at + 1)
}

/// Where the run of spaces and tabs that begins the text ends: the step past `OWS`.
#[must_use]
pub fn ows_end<T: AsRef<[u8]> + ?Sized>(text: &T) -> usize {
    ows_end_from(text.as_ref(), 0)
}

/// Where the run of spaces and tabs that ends the text begins. A reader of a list trims an
/// element's end so, the `OWS` before a `,`.
#[must_use]
pub fn ows_start<T: AsRef<[u8]> + ?Sized>(text: &T) -> usize {
    ows_start_before(text.as_ref(), 0, text.as_ref().len())
}

/// The text that the `quoted-string` the text is quotes: the characters between its quotes, each
/// `quoted-pair` read as the character after its `\`, so `"a\"b"` quotes `a"b`. It is borrowed from
/// the text where the string holds no `quoted-pair`. It is not RFC 9651's String.
///
/// # Errors
///
/// The text is no quoted string, with the first fault from the left: a text that does not begin
/// with `"`, then each character and each `\` within the quotes in turn, then what follows the
/// closing `"`.
pub fn read_quoted_string<T: AsRef<[u8]> + ?Sized>(
    text: &T,
) -> Result<Cow<'_, str>, FieldSyntaxError> {
    let text = text.as_ref();
    let escaped =
        quoted_string(text).map_err(|(reason, index)| FieldSyntaxError { reason, index })?;
    Ok(unquoted(text, escaped))
}

/// The text that [`read_quoted_string`] answers, or `None` where it refuses. It makes no error.
#[must_use]
pub fn try_read_quoted_string<T: AsRef<[u8]> + ?Sized>(text: &T) -> Option<Cow<'_, str>> {
    let text = text.as_ref();
    let escaped = quoted_string(text).ok()?;
    Some(unquoted(text, escaped))
}

/// Whether the text is RFC 9110 section 5.6.4's `quoted-string`, as [`read_quoted_string`] reads
/// it. It allocates nothing.
#[must_use]
pub fn is_quoted_string<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
    quoted_string(text.as_ref()).is_ok()
}

/// The field value the text is, as given and borrowed: visible ASCII characters with spaces and
/// tabs between them and none at either end, RFC 9110 section 5.5's `field-value`. It may be
/// empty.
///
/// # Errors
///
/// The text is no field value, with the first fault from the left: whitespace that begins it, then
/// each character in turn, then whitespace that ends it.
pub fn read_field_value<T: AsRef<[u8]> + ?Sized>(text: &T) -> Result<&str, FieldSyntaxError> {
    let text = text.as_ref();
    field_value(text).map_err(|(reason, index)| FieldSyntaxError { reason, index })?;
    Ok(ascii(text))
}

/// The text that [`read_field_value`] answers, or `None` where it refuses. It makes no error.
#[must_use]
pub fn try_read_field_value<T: AsRef<[u8]> + ?Sized>(text: &T) -> Option<&str> {
    let text = text.as_ref();
    field_value(text).ok()?;
    Some(ascii(text))
}

/// Whether the text is a field value, as [`read_field_value`] reads it.
#[must_use]
pub fn is_field_value<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
    field_value(text.as_ref()).is_ok()
}

/// Appends the value as RFC 9110 section 5.6.6 writes a parameter's value: as itself where it is a
/// `token`, and otherwise as a `quoted-string`, with a `\` before each `"` and `\` and before
/// nothing else, as section 5.6.4 says a sender quotes. The empty value is `""`. A media type
/// writes each parameter's value so, and [`read_quoted_string`] reads a value written quoted back
/// to itself.
///
/// # Errors
///
/// The value holds a character that no quoted string can hold, quoted or escaped: an ASCII control
/// other than a tab, DEL, or a character beyond ASCII. The error is
/// [`FieldReason::QuotedCharacter`] at the first such character's first byte. Nothing is appended.
pub fn write_token_or_quoted_string<S: Sink>(
    sink: &mut S,
    value: &str,
) -> Result<(), FieldSyntaxError> {
    if let Some(index) = unquotable(value.as_bytes()) {
        return Err(FieldSyntaxError {
            reason: FieldReason::QuotedCharacter,
            index,
        });
    }
    sink.reserve_bytes(token_or_quoted_length(value));
    spell_token_or_quoted(value, &mut |piece| sink.append(piece));
    Ok(())
}

/// Whether [`write_token_or_quoted_string`] writes the value. It allocates nothing.
#[must_use]
pub fn is_writable_token_or_quoted_string(value: &str) -> bool {
    unquotable(value.as_bytes()).is_none()
}

/// Where each element of a list begins and ends, in order: RFC 9110 section 5.6.1's list, a
/// list-based field's value, read as section 5.6.1.2 has a recipient read it,
/// `[ element ] *( OWS "," OWS [ element ] )`. Each is a range of bytes of the text, never empty,
/// and holds no comma outside a quoted string. Nothing is allocated.
///
/// - **A comma outside a quoted string** separates two elements, and the empty elements between
///   two commas, before the first and after the last are none.
/// - **Whitespace beside a comma is the list's**, and whitespace at either end of the text beside
///   no comma is the element's, for its reader to refuse: section 5.5 has the parser of a field
///   line exclude whitespace at either end before it evaluates the value, so a value handed over
///   has none.
/// - **A `"` opens a quoted string wherever it stands** outside one, as section 5.5 delimits a
///   comma by one, and a comma within it separates nothing. A quoted string is stepped over and not
///   judged: a `\` takes the octet after it, and one never closed, a `\` at the end among them,
///   runs to the end of the text.
/// - **Every other character is its element's**, a control and an octet beyond ASCII among them. A
///   comment's parentheses (section 5.6.5) delimit nothing.
///
/// The list is split and not judged: what an element holds is its reader's to judge. It is RFC
/// 9110's list, not RFC 9651's List, and is for a field whose elements are tokens, parameters and
/// quoted strings, as `Accept`'s are. An entity-tag may end in `\` (section 8.8.3), so in
/// `"abc\", "x"` the rule takes the `\` to escape the `"` after it, and finds one element where
/// `If-None-Match` holds two.
#[must_use]
pub fn list_elements<T: AsRef<[u8]> + ?Sized>(text: &T) -> ListElements<'_> {
    ListElements {
        text: text.as_ref(),
        at: 0,
    }
}

/// The elements of a list, which [`list_elements`] makes: each a range of bytes of the text.
#[derive(Debug, Clone)]
pub struct ListElements<'t> {
    text: &'t [u8],
    at: usize,
}

impl Iterator for ListElements<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Range<usize>> {
        let start = element_start(self.text, self.at);
        if start == self.text.len() {
            self.at = start;
            return None;
        }
        let end = element_end(self.text, start);
        self.at = end;
        Some(start..end)
    }
}

impl FusedIterator for ListElements<'_> {}

/// RFC 9110 section 5.6.2's `tchar`.
pub(crate) const fn is_token_octet(octet: u8) -> bool {
    octet.is_ascii_alphanumeric()
        || matches!(
            octet,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

/// What a `quoted-pair` may escape, and what a quoted string may hold at all: a tab, a space or a
/// visible ASCII character. `obs-text` is refused, by the owner's ruling.
const fn is_quoted_pair_octet(octet: u8) -> bool {
    matches!(octet, b'\t' | b' '..=b'~')
}

/// Where the run of spaces and tabs from `at` ends.
pub(crate) fn ows_end_from(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && matches!(text[at], b' ' | b'\t') {
        at += 1;
    }
    at
}

/// Where the run of spaces and tabs that ends at `end` begins, no earlier than `from`.
fn ows_start_before(text: &[u8], from: usize, mut end: usize) -> usize {
    while end > from && matches!(text[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    end
}

/// Why a quoted string is refused, wherever it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuoteFault {
    Unclosed,
    Pair,
    Character,
}

/// The quoted string whose `"` opens at `open`: where it ends, after its closing `"`, and whether
/// it holds a `quoted-pair`; or the first fault from the left and its index. A string that is not
/// closed and holds a character it may not is refused for that character. A media type's
/// parameter value is read by it.
pub(crate) fn quoted_end(text: &[u8], open: usize) -> Result<(usize, bool), (QuoteFault, usize)> {
    let mut at = open + 1;
    let mut escaped = false;
    loop {
        let Some(&octet) = text.get(at) else {
            return Err((QuoteFault::Unclosed, open));
        };
        match octet {
            b'"' => return Ok((at + 1, escaped)),
            b'\\' => match text.get(at + 1) {
                Some(&next) if is_quoted_pair_octet(next) => {
                    escaped = true;
                    at += 2;
                }
                _ => return Err((QuoteFault::Pair, at)),
            },
            _ if is_quoted_pair_octet(octet) => at += 1,
            _ => return Err((QuoteFault::Character, at)),
        }
    }
}

/// The whole text as one quoted string: whether it holds a `quoted-pair`, or the first fault.
fn quoted_string(text: &[u8]) -> Result<bool, (FieldReason, usize)> {
    if text.first() != Some(&b'"') {
        return Err((FieldReason::NoOpeningQuote, 0));
    }
    match quoted_end(text, 0) {
        Ok((end, _)) if end != text.len() => Err((FieldReason::AfterClosingQuote, end)),
        Ok((_, escaped)) => Ok(escaped),
        Err((fault, index)) => Err((
            match fault {
                QuoteFault::Unclosed => FieldReason::UnclosedQuote,
                QuoteFault::Pair => FieldReason::QuotedPair,
                QuoteFault::Character => FieldReason::QuotedCharacter,
            },
            index,
        )),
    }
}

/// The content of the quoted string that is the whole judged text, each `quoted-pair` read.
fn unquoted(text: &[u8], escaped: bool) -> Cow<'_, str> {
    let content = &text[1..text.len() - 1];
    if !escaped {
        return Cow::Borrowed(ascii(content));
    }
    let mut value = String::with_capacity(content.len());
    let mut octets = content.iter();
    while let Some(&octet) = octets.next() {
        // The judging has found a character after each `\`.
        let octet = if octet == b'\\' {
            octets.next().copied().unwrap_or(octet)
        } else {
            octet
        };
        value.push(char::from(octet));
    }
    Cow::Owned(value)
}

/// Judges a field value from the left: whitespace that begins it, then each octet, then whitespace
/// that ends it.
fn field_value(text: &[u8]) -> Result<(), (FieldReason, usize)> {
    if matches!(text.first(), Some(b' ' | b'\t')) {
        return Err((FieldReason::LeadingWhitespace, 0));
    }
    let mut end = 0;
    for (at, &octet) in text.iter().enumerate() {
        match octet {
            b' ' | b'\t' => continue,
            b'!'..=b'~' => end = at + 1,
            b'\r' | b'\n' | 0 => return Err((FieldReason::CrLfOrNul, at)),
            0..=0x1F | 0x7F => return Err((FieldReason::Control, at)),
            _ => return Err((FieldReason::BeyondAscii, at)),
        }
    }
    if end < text.len() {
        return Err((FieldReason::TrailingWhitespace, end));
    }
    Ok(())
}

/// The first octet of a value that no quoted string can hold, quoted or escaped.
fn unquotable(value: &[u8]) -> Option<usize> {
    value.iter().position(|&octet| !is_quoted_pair_octet(octet))
}

/// The length of the value as [`spell_token_or_quoted`] spells it: itself where it is a token, and
/// otherwise its two quotes, its octets and a `\` before each `"` and `\`.
pub(crate) fn token_or_quoted_length(value: &str) -> usize {
    if is_token(value) {
        return value.len();
    }
    value.len() + 2 + value.bytes().filter(|&o| o == b'"' || o == b'\\').count()
}

/// Hands each piece of the value, written as a token where it is one and quoted otherwise, to
/// `piece`, in order, so that the writer, a media type's canonical text and its length spell the
/// one text. The value is one that a quoted string can hold, as every value a read makes is.
pub(crate) fn spell_token_or_quoted(value: &str, piece: &mut impl FnMut(&str)) {
    if is_token(value) {
        piece(value);
        return;
    }
    piece("\"");
    let mut rest = value;
    while let Some(at) = rest.find(['"', '\\']) {
        piece(&rest[..at]);
        piece("\\");
        piece(&rest[at..=at]);
        rest = &rest[at + 1..];
    }
    piece(rest);
    piece("\"");
}

/// Where the next element of a list begins, at or after `from`: past commas, the whitespace beside
/// them and the empty elements between them; the text's length where none is left. At the list's
/// start, whitespace that no comma follows is the element's.
fn element_start(text: &[u8], from: usize) -> usize {
    let mut at = from;
    let mut after_comma = false;
    loop {
        let next = ows_end_from(text, at);
        if next < text.len() && text[next] == b',' {
            at = next + 1;
            after_comma = true;
        } else if after_comma || next == at {
            return next;
        } else {
            return at;
        }
    }
}

/// Where the element that begins at `from` ends: before the whitespace before the first comma
/// outside a quoted string, or the text's end.
fn element_end(text: &[u8], from: usize) -> usize {
    let mut at = from;
    while at < text.len() {
        match text[at] {
            b',' => return ows_start_before(text, from, at),
            b'"' => match quoted_string_end(text, at) {
                Some(end) => at = end,
                None => return text.len(),
            },
            _ => at += 1,
        }
    }
    text.len()
}

/// Where the quoted string whose `"` opens at `open` ends, after its closing `"`, found and not
/// judged: a `\` takes the octet after it, whatever that is. `None` where it is not closed, a `\`
/// that is the last octet included.
fn quoted_string_end(text: &[u8], open: usize) -> Option<usize> {
    let mut at = open + 1;
    while at < text.len() {
        match text[at] {
            b'"' => return Some(at + 1),
            b'\\' if at + 1 < text.len() => at += 2,
            _ => at += 1,
        }
    }
    None
}

/// The judged text as a `str`. Every octet of it is ASCII, so the `str` is always made.
fn ascii(text: &[u8]) -> &str {
    str::from_utf8(text).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;

    /// A `\` as the last octet of a quoted string takes nothing, and the string runs to the end.
    #[test]
    fn a_backslash_at_the_end_closes_no_quoted_string_of_a_list() {
        assert_eq!(quoted_string_end(b"\"a\\", 0), None);
        assert_eq!(quoted_string_end(b"\"a\\\"", 0), None);
        assert_eq!(quoted_string_end(b"\"a\\\"\"", 0), Some(5));
        let elements: Vec<_> = list_elements("a, \"b, c").collect();
        assert_eq!(elements, [0..1, 3..8]);
    }
}
