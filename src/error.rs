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
/// [`MediaTypeParserError::Length`] names, or an option on the media type, which a
/// [`MediaTypeParserError::Constraint`] names.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The text is shorter than `min_length`.
    MinLength,
    /// The text is longer than `max_length`, which is 1,024 where it is not set.
    MaxLength,
    /// The media type has a parameter where `allow_parameters` is `false`.
    AllowParameters,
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
    /// A write of a media type never gives it.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of the text given, which stands before a character.
        /// Only [`Reason::NoSlash`] has none.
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
    /// given is one: [`Constraint::AllowParameters`], [`Constraint::Types`] or
    /// [`Constraint::Suffixes`].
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
                Constraint::AllowParameters => {
                    "the media type has a parameter, which allow_parameters refuses"
                }
                Constraint::Types => "the type is none of the types",
                _ => "the subtype has no suffix that is one of the suffixes",
            }),
        }
    }
}

impl Error for MediaTypeParserError {}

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
