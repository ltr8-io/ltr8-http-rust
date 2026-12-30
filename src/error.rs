use core::error::Error;
use core::fmt;

/// Why a text is refused as no media type.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// A reason and its index name the same place in every port of the project. Here the index counts
/// bytes. The order of the variants is the order in which a media type is judged: the `/`, a media
/// range, the type, the subtype, then the parameters from the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// The text holds no `/`. It has no index.
    NoSlash,
    /// The type or the subtype is `*`, which is `Accept`'s pattern over media types and no name.
    /// The index is the `*` that is the type, or else the one that is the subtype: `**/*` is
    /// refused at 3.
    MediaRange,
    /// The type is empty, of no octet, or longer than 127 characters. The index is 0.
    TypeLength,
    /// A character that a type may not hold where it stands. The index is that character's first
    /// byte.
    TypeCharacter,
    /// The subtype is empty, of no octet, or longer than 127 characters. The index is its first
    /// byte, after the `/`, which is the length of the text where the text ends there.
    SubtypeLength,
    /// A character that a subtype may not hold where it stands. The index is that character's
    /// first byte.
    SubtypeCharacter,
    /// Spaces or tabs that end the text after no `;`. The index is the first of them.
    TrailingWhitespace,
    /// A character other than `;` where a `;` or the end of the text belongs. The index is that
    /// character.
    Separator,
    /// A parameter, where the format's `refuse_parameters` is `true`: after a `;` and the spaces
    /// and tabs that follow it, a character other than `;`. It is judged at the first parameter,
    /// before any fault of the parameter's own. The index is that character's first byte. A write
    /// of a media type with a parameter gives it at the first parameter of the canonical text the
    /// write would have appended, as the read of that text gives it.
    Parameter,
    /// A parameter that is not a name followed by `=`. The index is the first byte after the
    /// name's characters, or the length of the text where it ends there.
    ParameterName,
    /// A quoted value with no closing `"`. The index is the opening `"`.
    UnclosedQuote,
    /// A `\` in a quoted value that is not followed by a tab, a space or a visible ASCII
    /// character. The index is the `\`.
    QuotedPair,
    /// A character that a quoted value may not hold: a control, DEL or a character beyond ASCII.
    /// The index is that character's first byte.
    QuotedCharacter,
    /// A `=` followed by neither a quoted value nor a character of a token. The index is the byte
    /// after the `=`, or the length of the text where it ends there.
    NoValue,
    /// A parameter named, without regard to ASCII case, as an earlier one is. The index is the
    /// later name's first byte.
    DuplicateParameter,
}

/// The option that a text or a media type breaks: a bound on the text's length, which a
/// [`MediaTypeParserError::Length`] or an [`AcceptParserError::Length`] names, or an option on the
/// media type, which a [`MediaTypeParserError::Constraint`] names.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The text is shorter than `min_length`.
    MinLength,
    /// The text is longer than `max_length`, which is 1,024 where it is not set.
    MaxLength,
    /// The type is not one of `types`.
    Types,
    /// The subtype is none of `suffixes` and ends in no `+` and one of them.
    Suffixes,
}

/// A text refused, or a text or a media type that a format's options refuse: what every read and
/// write of a [`MediaTypeFormat`](crate::MediaTypeFormat) answers when it refuses.
///
/// It holds nothing of the text or of the media type, so it is safe to log: a reason and an index,
/// which bound was broken with the length counted and the bound, or which option was broken with
/// where the type and the subtype end. A caller that wants an error of its own makes it from this
/// one at the call, with `map_err` or a `From` of its own, where it holds the text and the format.
///
/// Each variant is `#[non_exhaustive]`, so that a member can be added to it, if it is `Copy`, as
/// the type is, and a program cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_http::{MediaTypeParserError, Reason};
/// let _ = MediaTypeParserError::Syntax { reason: Reason::NoSlash, index: None };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_http::{Constraint, MediaTypeParserError};
/// let _ = MediaTypeParserError::Length { constraint: Constraint::MaxLength, count: 2, bound: 1 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_http::{Constraint, MediaTypeParserError};
/// let _ = MediaTypeParserError::Constraint {
///     constraint: Constraint::Types,
///     slash: 4,
///     subtype_end: 9,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MediaTypeParserError {
    /// The text is no media type.
    ///
    /// A read gives it, and a write of a text ([`write_str`](crate::MediaTypeFormat::write_str),
    /// [`write_parts`](crate::MediaTypeFormat::write_parts)), which judges the text as a read does.
    /// A write of a media type gives it only for [`Reason::Parameter`], as the read of its
    /// canonical text under `refuse_parameters` would refuse it, its index into that text.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of the text, which stands before a character: of a read,
        /// the text given, and of a write of a media type, the canonical text it would have
        /// appended. Only [`Reason::NoSlash`] has none.
        index: Option<usize>,
    },
    /// The text read, or the text a write would append, is of a length that the format's options
    /// refuse, whatever else is wrong with it.
    #[non_exhaustive]
    Length {
        /// Which bound is broken: [`Constraint::MinLength`] or [`Constraint::MaxLength`].
        constraint: Constraint,
        /// The length, in code points: of the text a read was given, counted only for this
        /// error, or of the text a write would have appended.
        count: u64,
        /// The bound in force, in code points: the format's `min_length` or `max_length`.
        bound: u64,
    },
    /// The text is a media type that the format's options refuse, or the media type a write was
    /// given is one: [`Constraint::Types`] or [`Constraint::Suffixes`].
    #[non_exhaustive]
    Constraint {
        /// The option that is broken.
        constraint: Constraint,
        /// Where the `/` stands, in bytes from the start of the text read or written: of a write
        /// of a media type, of the canonical text the write would have appended. The type is the
        /// text before it.
        slash: usize,
        /// Where the subtype ends, in the same bytes: the subtype is the text after the `/` and
        /// before this, and the parameters the text from here.
        subtype_end: usize,
    },
}

impl fmt::Display for MediaTypeParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => {
                f.write_str(match reason {
                    Reason::NoSlash => "no slash between the type and the subtype",
                    Reason::MediaRange => "a media range, a type or a subtype that is *",
                    Reason::TypeLength => "the type is empty or longer than 127 characters",
                    Reason::TypeCharacter => "a character that a type does not hold here",
                    Reason::SubtypeLength => "the subtype is empty or longer than 127 characters",
                    Reason::SubtypeCharacter => "a character that a subtype does not hold here",
                    Reason::TrailingWhitespace => {
                        "whitespace that ends the text after no semicolon"
                    }
                    Reason::Separator => "a character where a semicolon or the end belongs",
                    Reason::Parameter => "a parameter, which refuse_parameters refuses",
                    Reason::ParameterName => "a parameter that is not a name and an equals sign",
                    Reason::UnclosedQuote => "a quoted value that is not closed",
                    Reason::QuotedPair => {
                        "a backslash that no tab, space or visible character follows"
                    }
                    Reason::QuotedCharacter => "a character that a quoted value does not hold",
                    Reason::NoValue => "an equals sign that no value follows",
                    Reason::DuplicateParameter => "a parameter named as an earlier one is",
                })?;
                match index {
                    Some(index) => write!(f, ", at byte {index}"),
                    None => Ok(()),
                }
            }
            Self::Length {
                constraint,
                count,
                bound,
            } => match constraint {
                Constraint::MinLength => write!(
                    f,
                    "the text is {count} {}, shorter than min_length, {bound}",
                    code_points(*count)
                ),
                _ => write!(
                    f,
                    "the text is {count} {}, longer than max_length, {bound}",
                    code_points(*count)
                ),
            },
            Self::Constraint { constraint, .. } => f.write_str(match constraint {
                Constraint::Types => "the type is none of the types",
                _ => "the subtype has no suffix that is one of the suffixes",
            }),
        }
    }
}

impl Error for MediaTypeParserError {}

/// Why a text is refused by the field grammar of [`field`](crate::field), or a value refused by its
/// writer.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm. The
/// first five are a `quoted-string`'s, judged from the left, and the rest a field value's, judged
/// from the left too. Every reason names an index, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FieldReason {
    /// The text does not begin with `"`, the empty text among them. The index is 0.
    NoOpeningQuote,
    /// No `"` closes the quoted string. The index is the opening `"`.
    UnclosedQuote,
    /// A `\` not followed by a tab, a space or a visible ASCII character, which are all a
    /// `quoted-pair` escapes, the end of the text among them. The index is the `\`.
    QuotedPair,
    /// A character that no `qdtext` is: an ASCII control other than a tab, DEL, or a character
    /// beyond ASCII. Of a value to write, a character that no quoted string can hold, quoted or
    /// escaped. The index is that character's first byte.
    QuotedCharacter,
    /// The text goes on after the quoted string's closing `"`. The index is the byte after it.
    AfterClosingQuote,
    /// The field value begins with a space or a tab. The index is 0.
    LeadingWhitespace,
    /// The field value ends in spaces or tabs. The index is the first of them.
    TrailingWhitespace,
    /// The field value holds a CR, an LF or a NUL, which RFC 9110 section 5.5 calls invalid and
    /// dangerous. The index is that character.
    CrLfOrNul,
    /// The field value holds an ASCII control other than a tab, a CR, an LF or a NUL, or DEL. The
    /// index is that character.
    Control,
    /// The field value holds a character beyond ASCII, a C1 control among them, which `obs-text`
    /// would admit from U+0080 to U+00FF. The index is that character's first byte.
    BeyondAscii,
}

/// A text that the field grammar of [`field`](crate::field) refuses, or a value that its writer
/// refuses: why, and where.
///
/// It holds nothing of the text, so it is safe to log. It is the field grammar's one kind of
/// refusal, and no [`MediaTypeParserError`]. It is `#[non_exhaustive]`, so a program cannot make
/// one, and a member may be added:
///
/// ```compile_fail,E0639
/// use ltr8_http::{FieldReason, FieldSyntaxError};
/// let _ = FieldSyntaxError { reason: FieldReason::UnclosedQuote, index: 0 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FieldSyntaxError {
    /// What is wrong.
    pub reason: FieldReason,
    /// Where, in bytes from the start of the text or the value given, which stands before a
    /// character.
    pub index: usize,
}

impl fmt::Display for FieldSyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.reason {
            FieldReason::NoOpeningQuote => "a quoted string that does not begin with a quote",
            FieldReason::UnclosedQuote => "a quoted string that is not closed",
            FieldReason::QuotedPair => {
                "a backslash that no tab, space or visible character follows"
            }
            FieldReason::QuotedCharacter => "a character that a quoted string does not hold",
            FieldReason::AfterClosingQuote => "a text that goes on after the closing quote",
            FieldReason::LeadingWhitespace => "a field value that begins with whitespace",
            FieldReason::TrailingWhitespace => "a field value that ends in whitespace",
            FieldReason::CrLfOrNul => "a CR, an LF or a NUL, which no field value holds",
            FieldReason::Control => "a control character, which no field value holds",
            FieldReason::BeyondAscii => "a character beyond ASCII, which no field value holds here",
        })?;
        write!(f, ", at byte {}", self.index)
    }
}

impl Error for FieldSyntaxError {}

/// Why a text is refused as no `Accept` value, or as no media range where one is read alone.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// The reasons a media type has keep their names and their meaning where they are a range's, and
/// every one names an index, in bytes from the start of the field. The order of the variants is
/// the order in which an element is judged: the `/`, the type, the subtype, the parameters from the
/// left, then the weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AcceptReason {
    /// The element holds no `/`. The index is the element's first byte.
    NoSlash,
    /// The type is empty or longer than 127 characters. The index is the element's first byte.
    TypeLength,
    /// A character that a type may not hold where it stands, a `*` that is not the type of `*/*`
    /// among them. The index is that character's first byte.
    TypeCharacter,
    /// The subtype is empty or longer than 127 characters. The index is its first byte, after the
    /// `/`.
    SubtypeLength,
    /// A character that a subtype may not hold where it stands, a `*` that is not the whole subtype
    /// among them. The index is that character's first byte.
    SubtypeCharacter,
    /// Spaces or tabs that end the element after no `;`: the last of a field, or a range read
    /// alone. The index is the first of them.
    TrailingWhitespace,
    /// A character other than `;` where a `;` or the element's end belongs. The index is that
    /// character.
    Separator,
    /// A parameter that is not a name followed by `=`. The index is the first byte after the
    /// name's characters, or the element's end where it ends there.
    ParameterName,
    /// A quoted value with no closing `"`. The index is the opening `"`.
    UnclosedQuote,
    /// A `\` in a quoted value that is not followed by a tab, a space or a visible ASCII
    /// character. The index is the `\`.
    QuotedPair,
    /// A character that a quoted value may not hold: a control, DEL or a character beyond ASCII.
    /// The index is that character's first byte.
    QuotedCharacter,
    /// A `=` followed by neither a quoted value nor a character of a token. The index is the byte
    /// after the `=`, or the element's end where it ends there.
    NoValue,
    /// A parameter named, without regard to ASCII case, as an earlier one is, a second `q` among
    /// them. The index is the later name's first byte.
    DuplicateParameter,
    /// The value of `q` is no `qvalue` of RFC 9110 section 12.4.2: a quoted value, or a token that
    /// does not spell one. It is judged after every parameter. The index is the first byte that the
    /// grammar of a `qvalue` does not admit where it stands: the quote of a quoted value, `1e0`'s
    /// `e`, `0.1234`'s `4`.
    Weight,
}

/// A text refused as no `Accept` value or no media range, or of a length that an
/// [`AcceptFormat`](crate::AcceptFormat)'s options refuse: what every read and write of one answers
/// when it refuses.
///
/// It holds nothing of the text, so it is safe to log: a reason and an index, or which bound was
/// broken with the length counted and the bound. A caller that wants an error of its own makes it
/// from this one at the call, where it holds the text and the format.
///
/// Each variant is `#[non_exhaustive]`, so that a member can be added to it, if it is `Copy`, as
/// the type is, and a program cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_http::{AcceptParserError, AcceptReason};
/// let _ = AcceptParserError::Syntax { reason: AcceptReason::NoSlash, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_http::{AcceptParserError, Constraint};
/// let _ = AcceptParserError::Length { constraint: Constraint::MaxLength, count: 2, bound: 1 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AcceptParserError {
    /// The text is no `Accept` value, or no media range.
    ///
    /// A read gives it, and a write of a text ([`write_str`](crate::AcceptFormat::write_str)),
    /// which judges the text as a read does. A write of a value never gives it.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: AcceptReason,
        /// Where, in bytes from the start of the text given, which stands before a character.
        index: usize,
    },
    /// The text read, or the text a write would append, is of a length that the format's options
    /// refuse, whatever else is wrong with it.
    #[non_exhaustive]
    Length {
        /// Which bound is broken: [`Constraint::MinLength`] or [`Constraint::MaxLength`].
        constraint: Constraint,
        /// The length, in code points: of the text a read was given, counted only for this
        /// error, or of the canonical text a write would have appended.
        count: u64,
        /// The bound in force, in code points: the format's `min_length` or `max_length`.
        bound: u64,
    },
}

impl fmt::Display for AcceptParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => {
                f.write_str(match reason {
                    AcceptReason::NoSlash => "a media range with no slash",
                    AcceptReason::TypeLength => "the type is empty or longer than 127 characters",
                    AcceptReason::TypeCharacter => "a character that a type does not hold here",
                    AcceptReason::SubtypeLength => {
                        "the subtype is empty or longer than 127 characters"
                    }
                    AcceptReason::SubtypeCharacter => {
                        "a character that a subtype does not hold here"
                    }
                    AcceptReason::TrailingWhitespace => {
                        "whitespace that ends a media range after no semicolon"
                    }
                    AcceptReason::Separator => "a character where a semicolon or the end belongs",
                    AcceptReason::ParameterName => {
                        "a parameter that is not a name and an equals sign"
                    }
                    AcceptReason::UnclosedQuote => "a quoted value that is not closed",
                    AcceptReason::QuotedPair => {
                        "a backslash that no tab, space or visible character follows"
                    }
                    AcceptReason::QuotedCharacter => {
                        "a character that a quoted value does not hold"
                    }
                    AcceptReason::NoValue => "an equals sign that no value follows",
                    AcceptReason::DuplicateParameter => "a parameter named as an earlier one is",
                    AcceptReason::Weight => "a weight that is no qvalue",
                })?;
                write!(f, ", at byte {index}")
            }
            Self::Length {
                constraint,
                count,
                bound,
            } => match constraint {
                Constraint::MinLength => write!(
                    f,
                    "the text is {count} {}, shorter than min_length, {bound}",
                    code_points(*count)
                ),
                _ => write!(
                    f,
                    "the text is {count} {}, longer than max_length, {bound}",
                    code_points(*count)
                ),
            },
        }
    }
}

impl Error for AcceptParserError {}

/// The unit of a count, in the singular for one.
pub(crate) fn code_points(count: u64) -> &'static str {
    if count == 1 {
        "code point"
    } else {
        "code points"
    }
}

/// Options that make no format. Its message says why.
///
/// Its field is private, so that a program cannot make one, and a reason can be added:
///
/// ```compile_fail,E0423
/// let _ = ltr8_http::BuildError("no reason");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
