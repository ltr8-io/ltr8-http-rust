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

/// The option that a text or a media type breaks.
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
    /// The subtype is no one of `suffixes` and ends in no `+` and one of them.
    Suffixes,
}

/// Every refusal of a parse: a text refused, or a text or a media type that a parser's options
/// refuse.
///
/// A refusal holds nothing of the text, so it is safe to log, and a constraint's refusal holds no
/// media type: [`MediaTypeParser::violation`](crate::MediaTypeParser::violation) judges one that
/// the caller holds.
///
/// Both variants are `#[non_exhaustive]`, so that a member can be added to either, if it is
/// `Copy`, as the type is, and a program cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_http::{MediaTypeParserError, Reason};
/// let _ = MediaTypeParserError::Syntax { reason: Reason::NoSlash, index: None };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_http::{Constraint, MediaTypeParserError};
/// let _ = MediaTypeParserError::Constraint { constraint: Constraint::Types, bound: None };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MediaTypeParserError {
    /// The text is no media type.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of what was read, which stands before a character.
        /// Only [`Reason::NoSlash`] has none.
        index: Option<usize>,
    },
    /// The text is of a length that the parser's options refuse, whatever else is wrong with it,
    /// or it is a media type that they refuse.
    #[non_exhaustive]
    Constraint {
        /// The option that is broken.
        constraint: Constraint,
        /// The figure the text's length was held to, in code points, for `min_length` and
        /// `max_length`; `None` for every other option. It is the option's figure, and nothing
        /// of the text.
        bound: Option<usize>,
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
            Self::Constraint { constraint, .. } => f.write_str(match constraint {
                Constraint::MinLength => "the text is shorter than min_length code points",
                Constraint::MaxLength => "the text is longer than max_length code points",
                Constraint::AllowParameters => {
                    "the media type has a parameter, which allow_parameters refuses"
                }
                Constraint::Types => "the type is none of the types",
                Constraint::Suffixes => "the subtype has no suffix that is one of the suffixes",
            }),
        }
    }
}

impl Error for MediaTypeParserError {}

/// Options that make no parser. Its message says why.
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
