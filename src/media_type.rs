use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;
use core::iter::FusedIterator;
use core::str::FromStr;

use crate::error::MediaTypeParserError;
use crate::format::MediaTypeFormat;
use crate::read::{self, Scanned, is_token_octet, lower_cmp};
use crate::sink::sealed::Append;

/// A media type: a type and a subtype, which RFC 6838 names, and the parameters of RFC 9110
/// section 8.3.1.
///
/// It is made by a read and by nothing else, so it always is one: a [`MediaTypeFormat`]'s, or
/// [`FromStr`], which reads as [`MediaTypeFormat::STANDARD`] does. It holds
///
/// - the type and the subtype, in lower case: RFC 6838 makes each case-insensitive;
/// - the parameters, each a name in lower case and a value, in ascending order of the name, no name
///   twice. A value read from a quoted string is without its quotes, and each `quoted-pair` is the
///   character it escapes. The value of `charset` is in lower case, since RFC 9110 section 8.3.2
///   makes it case-insensitive. Every other value is as it was written, since the RFC gives no
///   other that meaning.
///
/// Two media types are equal when their types, subtypes and parameters are equal, so
/// `Text/Plain; Charset=UTF-8` and `text/plain;charset="utf-8"` are one. A hash is of the same.
///
/// [`Display`](fmt::Display) writes the canonical text, held to no bound, and a format's
/// [`write`](MediaTypeFormat::write) writes the same text held to the format's options: the type,
/// `/` and the subtype, then for each parameter `;`, its name, `=` and its value, written as a
/// token where it is a token and otherwise as a quoted string whose `"` and `\` are escaped by a
/// `\`, with no whitespace. RFC 6838 attaches no meaning to the order of parameters, RFC 9110
/// makes a token equal to its quoted form, and neither chooses a spelling: this is the library's.
/// It reads back as the same media type, and is never longer than the text that was read.
///
/// ```
/// use ltr8_http::MediaTypeFormat;
///
/// let media_type = MediaTypeFormat::STANDARD.read("Text/HTML ; Q=\"a\\\"b\"; charset=UTF-8")?;
/// assert_eq!(media_type.type_(), "text");
/// assert_eq!(media_type.subtype(), "html");
/// assert_eq!(media_type.parameter("CHARSET"), Some("utf-8"));
/// assert_eq!(media_type.to_string(), "text/html;charset=utf-8;q=\"a\\\"b\"");
/// # Ok::<(), ltr8_http::MediaTypeParserError>(())
/// ```
///
/// A media type is made by a read alone, so a write is never handed one that no read gives. Its
/// fields are private, and it has no default:
///
/// ```compile_fail,E0451
/// let _ = ltr8_http::MediaType { text: "a/b".into(), ends: [1, 2].into() };
/// ```
///
/// ```compile_fail,E0599
/// let _ = ltr8_http::MediaType::default();
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MediaType {
    /// The type, the subtype, and each parameter's name and value, one after the other.
    text: Box<str>,
    /// Where each of those ends. The first begins at 0, and each other where the one before ends.
    /// A text is at most 8,192 octets, so a place fits 16 bits.
    ends: Box<[u16]>,
}

impl MediaType {
    /// Makes the value of a text that `scanned` says is a media type.
    pub(crate) fn make(text: &[u8], scanned: Scanned) -> Self {
        let params = || {
            scanned
                .order
                .iter()
                .map(|&at| &scanned.params[usize::from(at)])
        };
        let kept: usize = params()
            .map(|param| {
                let value = param.value(text);
                // A `quoted-pair` of two octets is one character.
                let escapes = if param.escaped { escapes_in(value) } else { 0 };
                param.name(text).len() + value.len() - escapes
            })
            .sum();
        let subtype = scanned.subtype_end - scanned.slash - 1;
        let mut out = String::with_capacity(scanned.slash + subtype + kept);
        let mut ends = Vec::with_capacity(2 + 2 * scanned.params.len());
        push_lower(&mut out, &text[..scanned.slash]);
        ends.push(end(&out));
        push_lower(&mut out, &text[scanned.slash + 1..scanned.subtype_end]);
        ends.push(end(&out));
        for param in params() {
            push_lower(&mut out, param.name(text));
            ends.push(end(&out));
            let value = param.value(text);
            let is_charset = param.name(text).eq_ignore_ascii_case(b"charset");
            let mut octets = value.iter().copied();
            while let Some(mut octet) = octets.next() {
                if param.escaped && octet == b'\\' {
                    // The scan has judged that a character follows.
                    octet = octets.next().unwrap_or(b'\\');
                }
                out.push(char::from(if is_charset {
                    octet.to_ascii_lowercase()
                } else {
                    octet
                }));
            }
            ends.push(end(&out));
        }
        Self {
            text: out.into_boxed_str(),
            ends: ends.into_boxed_slice(),
        }
    }

    /// The type, in lower case.
    #[must_use]
    pub fn type_(&self) -> &str {
        self.piece(0)
    }

    /// The subtype, in lower case.
    #[must_use]
    pub fn subtype(&self) -> &str {
        self.piece(1)
    }

    /// The structured syntax suffix of RFC 6839, where the subtype holds a `+`: the text after its
    /// last `+`, which is empty where the subtype ends in one. `None` otherwise.
    #[must_use]
    pub fn suffix(&self) -> Option<&str> {
        let subtype = self.subtype();
        subtype.rfind('+').map(|at| &subtype[at + 1..])
    }

    /// The parameters in ascending order of their names, as lower case, each a name and a value.
    /// No name is twice.
    #[must_use]
    pub fn parameters(&self) -> Parameters<'_> {
        Parameters {
            media_type: self,
            from: 0,
            to: self.count(),
        }
    }

    /// The value of the parameter of this name, which is matched without regard to ASCII case.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&str> {
        let (mut low, mut high) = (0, self.count());
        while low < high {
            let middle = low + (high - low) / 2;
            match lower_cmp(self.piece(2 + 2 * middle).as_bytes(), name.as_bytes()) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return Some(self.piece(3 + 2 * middle)),
            }
        }
        None
    }

    /// The number of parameters.
    fn count(&self) -> usize {
        (self.ends.len() - 2) / 2
    }

    fn piece(&self, which: usize) -> &str {
        let to = usize::from(self.ends[which]);
        let from = if which == 0 {
            0
        } else {
            usize::from(self.ends[which - 1])
        };
        &self.text[from..to]
    }

    /// Hands each piece of the canonical text to `piece`, in order, so that a write, its length and
    /// `Display` spell the one text.
    fn spell(&self, piece: &mut impl FnMut(&str)) {
        piece(self.type_());
        piece("/");
        piece(self.subtype());
        for (name, value) in self.parameters() {
            piece(";");
            piece(name);
            piece("=");
            if !value.is_empty() && value.bytes().all(is_token_octet) {
                piece(value);
            } else {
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
        }
    }

    /// The length in bytes of the canonical text, which is ASCII, so its code points too. Nothing
    /// is spelled.
    pub(crate) fn written_length(&self) -> usize {
        let mut length = 0;
        self.spell(&mut |piece| length += piece.len());
        length
    }

    /// Appends the canonical text.
    pub(crate) fn append<S: Append + ?Sized>(&self, sink: &mut S) {
        sink.reserve_bytes(self.written_length());
        self.spell(&mut |piece| sink.append(piece));
    }

    /// The number of parameters, and where the `/` and the end of the subtype stand in the
    /// canonical text.
    pub(crate) fn parts(&self) -> (usize, usize, usize) {
        let slash = self.type_().len();
        (self.count(), slash, slash + 1 + self.subtype().len())
    }
}

/// The octets of the escapes in a quoted string's content: each `\` begins a pair, and the octet
/// after it is not one.
fn escapes_in(value: &[u8]) -> usize {
    let mut escapes = 0;
    let mut at = 0;
    while at < value.len() {
        if value[at] == b'\\' {
            escapes += 1;
            at += 1;
        }
        at += 1;
    }
    escapes
}

fn end(out: &str) -> u16 {
    // A read of at most 8,192 octets keeps fewer.
    u16::try_from(out.len()).unwrap_or(u16::MAX)
}

fn push_lower(out: &mut String, octets: &[u8]) {
    out.extend(
        octets
            .iter()
            .map(|octet| char::from(octet.to_ascii_lowercase())),
    );
}

impl fmt::Display for MediaType {
    /// Writes the canonical text. A width and a precision act on it as on a `String`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.width().is_none() && f.precision().is_none() {
            let mut result = Ok(());
            self.spell(&mut |piece| {
                if result.is_ok() {
                    result = f.write_str(piece);
                }
            });
            return result;
        }
        let mut text = String::new();
        self.append(&mut text);
        f.pad(&text)
    }
}

impl fmt::Debug for MediaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaType")
            .field("type", &self.type_())
            .field("subtype", &self.subtype())
            .field("parameters", &DebugParameters(self.parameters()))
            .finish()
    }
}

struct DebugParameters<'a>(Parameters<'a>);

impl fmt::Debug for DebugParameters<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.0.clone()).finish()
    }
}

impl FromStr for MediaType {
    type Err = MediaTypeParserError;

    /// Reads the text as [`MediaTypeFormat::STANDARD`] does.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        MediaTypeFormat::STANDARD.read(text)
    }
}

/// The parameters of a [`MediaType`] in ascending order of their lower case names, each a name and
/// a value.
#[derive(Clone, Debug)]
pub struct Parameters<'a> {
    media_type: &'a MediaType,
    from: usize,
    to: usize,
}

impl<'a> Iterator for Parameters<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        if self.from == self.to {
            return None;
        }
        let at = self.from;
        self.from += 1;
        Some(self.item(at))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let left = self.to - self.from;
        (left, Some(left))
    }
}

impl DoubleEndedIterator for Parameters<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.from == self.to {
            return None;
        }
        self.to -= 1;
        Some(self.item(self.to))
    }
}

impl ExactSizeIterator for Parameters<'_> {}

impl FusedIterator for Parameters<'_> {}

impl<'a> Parameters<'a> {
    fn item(&self, at: usize) -> (&'a str, &'a str) {
        (
            self.media_type.piece(2 + 2 * at),
            self.media_type.piece(3 + 2 * at),
        )
    }
}

/// Whether the text is RFC 6838 section 4.2's `restricted-name`, which a media type's type, its
/// subtype and its structured syntax suffix are: 1 to 127 characters, the first a letter or a
/// digit and each other a letter, a digit or one of `! # $ & - ^ _ . +`.
///
/// Octets that are no UTF-8 are no name. The answer is `false` for a `*`, which is a media range's.
///
/// ```
/// use ltr8_http::is_media_type_name;
///
/// assert!(is_media_type_name("vnd.api+json"));
/// assert!(!is_media_type_name("*"));
/// assert!(!is_media_type_name(b"a\xFF"));
/// ```
#[must_use]
pub fn is_media_type_name<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
    read::is_restricted_name(text.as_ref())
}
