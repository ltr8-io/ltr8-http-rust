use ltr8_unicode_units::{is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes};

use crate::error::{BuildError, Constraint, MediaTypeParserError};
use crate::media_type::MediaType;
use crate::read::{self, Fault, Scanned};

/// 1,024 code points, the longest text that a read admits where no option says otherwise.
const MAX_LENGTH: usize = 1024;
/// 8,192 code points, the most that `max_length` may be: eight times the default.
const UPPER_BOUND: usize = 8 * MAX_LENGTH;

/// A reader of media types, whose options limit the length of the text and what is read.
///
/// Each option is unset until it is given. A parser holds its lists by reference, so it is `Copy`
/// and a `static` can hold one that is made of lists that are constants.
///
/// | Option | Admits | Where it is not set |
/// |---|---|---|
/// | `min_length` | a text of at least this many code points, 0 or more | any length |
/// | `max_length` | a text of at most this many code points, 1 to 8,192 | 1,024 |
/// | `allow_parameters` | where `false`, a media type with no parameter (`text/plain;` has none) | `true` |
/// | `types` | a type that is one of the names, compared without ASCII case | any type |
/// | `suffixes` | a subtype that is one of the names or ends in `+` and one of them, compared without ASCII case | any subtype |
///
/// The length is the code points of the text as it is written, each ill-formed subpart of UTF-8
/// one, its whitespace and its quoting with it, and is judged before the text is parsed: a text of
/// a length the options refuse is refused for that, whatever else is wrong with it. The options on
/// the media type are judged once the text is one, in the order of the table, and the first that is
/// broken is named. A list is a set, so a name given twice, in one case or in two, admits what it
/// would once.
///
/// Options make no parser where `types` or `suffixes` is empty, which would admit nothing, where
/// `max_length` is 0 or above 8,192, where `min_length` is above `max_length`, set or by default,
/// where `types` holds a name that is no `restricted-name`, or where `suffixes` holds one that is
/// none or holds a `+`.
///
/// Two parsers are equal when they were made of the same options, a list being the same names in
/// the same order. A `max_length` that is given as the default makes a parser that admits what one
/// with none admits, and is not equal to it.
///
/// ```
/// use ltr8_http::{Constraint, MediaTypeParser, MediaTypeParserError};
///
/// static JSON_ONLY: MediaTypeParser = match MediaTypeParser::builder()
///     .allow_parameters(false)
///     .suffixes(&["json"])
///     .build()
/// {
///     Ok(parser) => parser,
///     Err(_) => panic!("options that admit something"),
/// };
///
/// assert!(JSON_ONLY.is_valid("application/ld+json"));
/// assert!(matches!(
///     JSON_ONLY.parse("application/xml"),
///     Err(MediaTypeParserError::Constraint { constraint: Constraint::Suffixes, .. }),
/// ));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MediaTypeParser<'a> {
    min_length: Option<usize>,
    max_length: Option<usize>,
    allow_parameters: Option<bool>,
    types: Option<&'a [&'a str]>,
    suffixes: Option<&'a [&'a str]>,
}

/// The options of a [`MediaTypeParser`], set one at a time. A setter that is called twice keeps
/// the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct MediaTypeParserBuilder<'a> {
    parser: MediaTypeParser<'a>,
}

impl MediaTypeParser<'static> {
    /// The parser with no option set: a text of at most 1,024 code points, and any media type. It is
    /// what [`MediaType::parse`] reads with.
    pub const ANY: Self = Self::new();
}

impl<'a> MediaTypeParser<'a> {
    const fn new() -> Self {
        Self {
            min_length: None,
            max_length: None,
            allow_parameters: None,
            types: None,
            suffixes: None,
        }
    }

    /// Begins a parser whose options are set one at a time.
    pub const fn builder() -> MediaTypeParserBuilder<'a> {
        MediaTypeParserBuilder {
            parser: Self::new(),
        }
    }

    /// Reads the text to a media type.
    ///
    /// A text is anything that gives its bytes, a `str` or octets that may be no UTF-8. A range of
    /// a larger text is read from a slice of it, and an index counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or it is no media type, or it is one that
    /// the options refuse. The length is judged first, then the text in the order of
    /// [`Reason`](crate::Reason), then the options on the media type.
    pub fn parse<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<MediaType, MediaTypeParserError> {
        let text = text.as_ref();
        let scanned = self.check(text)?;
        Ok(MediaType::make(text, scanned))
    }

    /// Whether the text is one that [`parse`](Self::parse) reads.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.check(text.as_ref()).is_ok()
    }

    /// The option that a media type breaks, or none. It judges the three options on a media type
    /// and not the length, which is a text's. A media type that [`parse`](Self::parse) of this
    /// parser reads breaks none.
    #[must_use]
    pub fn violation(&self, media_type: &MediaType) -> Option<Constraint> {
        self.judge(
            media_type.type_().as_bytes(),
            media_type.subtype().as_bytes(),
            media_type.parameters().len(),
        )
    }

    /// Judges the length, then the text, then the options on the media type it is.
    fn check(&self, text: &[u8]) -> Result<Scanned, MediaTypeParserError> {
        if let Some(constraint) = self.length_violation(text) {
            let bound = match constraint {
                Constraint::MinLength => self.min_length,
                _ => Some(self.max_length.unwrap_or(MAX_LENGTH)),
            };
            return Err(MediaTypeParserError::Constraint { constraint, bound });
        }
        let scanned = read::scan(text).map_err(syntax)?;
        match self.judge(
            scanned.type_(text),
            scanned.subtype(text),
            scanned.params.len(),
        ) {
            Some(constraint) => Err(MediaTypeParserError::Constraint {
                constraint,
                bound: None,
            }),
            None => Ok(scanned),
        }
    }

    /// The option that a length breaks, `min_length` first. The length is the text's code points,
    /// each ill-formed subpart of UTF-8 one, as ltr8-unicode-units counts them. A text that its
    /// octets settle is not read: one of more than four times the maximum in octets, or of fewer
    /// octets than the least.
    fn length_violation(&self, text: &[u8]) -> Option<Constraint> {
        let max = match self.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        };
        if self
            .min_length
            .is_some_and(|min| is_shorter_than_code_points_bytes(text, min))
        {
            Some(Constraint::MinLength)
        } else if is_longer_than_code_points_bytes(text, max) {
            Some(Constraint::MaxLength)
        } else {
            None
        }
    }

    /// The first of `allow_parameters`, `types` and `suffixes` that the parts break. The type and
    /// the subtype are ASCII and may be in any case.
    fn judge(&self, type_: &[u8], subtype: &[u8], parameters: usize) -> Option<Constraint> {
        if self.allow_parameters == Some(false) && parameters > 0 {
            return Some(Constraint::AllowParameters);
        }
        if let Some(types) = self.types {
            if !types
                .iter()
                .any(|name| name.as_bytes().eq_ignore_ascii_case(type_))
            {
                return Some(Constraint::Types);
            }
        }
        if let Some(suffixes) = self.suffixes {
            if !suffixes
                .iter()
                .any(|name| ends_in(subtype, name.as_bytes()))
            {
                return Some(Constraint::Suffixes);
            }
        }
        None
    }
}

/// Whether the subtype is the name, or ends in `+` and the name, without regard to ASCII case.
fn ends_in(subtype: &[u8], name: &[u8]) -> bool {
    if subtype.eq_ignore_ascii_case(name) {
        return true;
    }
    match subtype.len().checked_sub(name.len() + 1) {
        Some(plus) => subtype[plus] == b'+' && subtype[plus + 1..].eq_ignore_ascii_case(name),
        None => false,
    }
}

impl<'a> MediaTypeParserBuilder<'a> {
    /// Admits a text of at least this many code points, each ill-formed subpart of UTF-8 one.
    pub const fn min_length(mut self, code_points: usize) -> Self {
        self.parser.min_length = Some(code_points);
        self
    }

    /// Admits a text of at most this many code points, each ill-formed subpart of UTF-8 one, which
    /// is 1 to 8,192.
    pub const fn max_length(mut self, code_points: usize) -> Self {
        self.parser.max_length = Some(code_points);
        self
    }

    /// Where `false`, admits a media type with no parameter alone.
    pub const fn allow_parameters(mut self, allow: bool) -> Self {
        self.parser.allow_parameters = Some(allow);
        self
    }

    /// Admits a media type whose type is one of these names, compared without ASCII case.
    pub const fn types(mut self, names: &'a [&'a str]) -> Self {
        self.parser.types = Some(names);
        self
    }

    /// Admits a media type whose subtype is one of these names, or ends in `+` and one of them,
    /// compared without ASCII case.
    pub const fn suffixes(mut self, names: &'a [&'a str]) -> Self {
        self.parser.suffixes = Some(names);
        self
    }

    /// Makes the parser.
    ///
    /// # Errors
    ///
    /// Options make no parser in the cases that [`MediaTypeParser`] lists. The error says which,
    /// and names the first it finds, in this order: `max_length`, `min_length`, `types`,
    /// `suffixes`.
    pub const fn build(self) -> Result<MediaTypeParser<'a>, BuildError> {
        let parser = self.parser;
        let max = match parser.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        };
        if max == 0 {
            return Err(BuildError("max_length is 0, which admits no text"));
        }
        if max > UPPER_BOUND {
            return Err(BuildError("max_length is above 8192, the most there is"));
        }
        if let Some(min) = parser.min_length {
            if min > max {
                return Err(BuildError("min_length is above max_length"));
            }
        }
        if let Some(names) = parser.types {
            if names.is_empty() {
                return Err(BuildError("types is empty, which admits no media type"));
            }
            let mut at = 0;
            while at < names.len() {
                if !read::is_restricted_name(names[at].as_bytes()) {
                    return Err(BuildError("types holds a name that is no restricted-name"));
                }
                at += 1;
            }
        }
        if let Some(names) = parser.suffixes {
            if names.is_empty() {
                return Err(BuildError("suffixes is empty, which admits no media type"));
            }
            let mut at = 0;
            while at < names.len() {
                let name = names[at].as_bytes();
                if !read::is_restricted_name(name) {
                    return Err(BuildError(
                        "suffixes holds a name that is no restricted-name",
                    ));
                }
                let mut plus = 0;
                while plus < name.len() {
                    if name[plus] == b'+' {
                        return Err(BuildError("suffixes holds a name with a plus"));
                    }
                    plus += 1;
                }
                at += 1;
            }
        }
        Ok(parser)
    }
}

fn syntax((reason, index): Fault) -> MediaTypeParserError {
    MediaTypeParserError::Syntax { reason, index }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The length is the text's code points, each ill-formed subpart of UTF-8 one, at the limit, one
    /// under and one over, for characters of one to four octets and for a subpart of each length.
    #[test]
    fn the_length_is_counted_in_code_points() {
        let parser = MediaTypeParser::builder().min_length(3).max_length(10);
        let parser = parser.build().unwrap();
        let units: [&[u8]; 6] = [
            b"a",
            "\u{e9}".as_bytes(),
            "\u{20ac}".as_bytes(),
            "\u{1f600}".as_bytes(),
            // One maximal subpart each: a lead truncated, a continuation alone, and a surrogate's
            // encoding, which is three, so that one is not here.
            &[0xE2, 0x82],
            &[0xBF],
        ];
        for unit in units {
            let of = |count: usize| unit.repeat(count);
            assert_eq!(parser.length_violation(&of(2)), Some(Constraint::MinLength));
            assert_eq!(parser.length_violation(&of(3)), None);
            assert_eq!(parser.length_violation(&of(10)), None);
            assert_eq!(
                parser.length_violation(&of(11)),
                Some(Constraint::MaxLength)
            );
        }
        // A surrogate's encoding is three octets and three subparts.
        let surrogate = [0xED, 0xA0, 0x80];
        assert_eq!(parser.length_violation(&surrogate.repeat(3)), None);
        assert_eq!(
            parser.length_violation(&surrogate.repeat(4)),
            Some(Constraint::MaxLength)
        );
        assert_eq!(parser.length_violation(&surrogate), None);
        // The octets settle some: fewer than the least, and more than four times the greatest.
        assert_eq!(parser.length_violation(b""), Some(Constraint::MinLength));
        assert_eq!(
            parser.length_violation(&[b'a'; 41]),
            Some(Constraint::MaxLength)
        );
        assert_eq!(
            parser.length_violation(&[0xF0, 0x9F, 0x98, 0x80].repeat(10)),
            None
        );
        for (parser, text, expected) in [
            (MediaTypeParser::ANY, "a".repeat(1024), None),
            (
                MediaTypeParser::ANY,
                "a".repeat(1025),
                Some(Constraint::MaxLength),
            ),
            (MediaTypeParser::ANY, "\u{1f600}".repeat(1024), None),
            (
                MediaTypeParser::ANY,
                "\u{1f600}".repeat(1025),
                Some(Constraint::MaxLength),
            ),
        ] {
            assert_eq!(parser.length_violation(text.as_bytes()), expected);
        }
    }
}
