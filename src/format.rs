use core::str;

use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

use crate::error::{BuildError, Constraint, MediaTypeParserError, Reason};
use crate::media_type::MediaType;
use crate::read::{self, Scanned};
use crate::sink::Sink;

/// 1,024 code points, the longest text that a format admits where no option says otherwise.
const MAX_LENGTH: u64 = 1024;
/// 8,192 code points, the most that `max_length` may be: eight times the default.
const UPPER_BOUND: u64 = 8 * MAX_LENGTH;

/// Reads a media type and writes one, under the same options: one immutable value for both
/// directions.
///
/// [`STANDARD`](Self::STANDARD) is the format of no option. [`builder`](Self::builder) makes
/// another. Each option is unset until it is given:
///
/// | Option | Admits | Where it is not set |
/// |---|---|---|
/// | `min_length` | a text of at least this many code points, 0 or more | 0 |
/// | `max_length` | a text of at most this many code points, 1 to 8,192 | 1,024 |
/// | `refuse_parameters` | where `true`, a media type with no parameter (`text/plain;` has none) | `false` |
/// | `types` | a type that is one of the names, compared without ASCII case | any type |
/// | `suffixes` | a subtype that is one of the names or ends in `+` and one of them, compared without ASCII case | any subtype |
///
/// The length is the code points of the text as it is written, each ill-formed subpart of UTF-8
/// one, its whitespace and its quoting with it, and is judged before the text is read: a text of a
/// length the options refuse is refused for that, whatever else is wrong with it, as a
/// [`MediaTypeParserError::Length`]. `refuse_parameters` changes what the grammar reads: under
/// `true` a parameter is no part of the text, refused as a [`MediaTypeParserError::Syntax`] for
/// [`Reason::Parameter`] at its first character, in the order of [`Reason`]. `types` and
/// `suffixes` are judged once the text is one, in the order of the table, and the first that is
/// broken is named, as a [`MediaTypeParserError::Constraint`]. A list is a set, so a name given
/// twice, in one case or in two, admits what it would once. A write is held to the same options,
/// by the canonical text it would append.
///
/// A format borrows its lists, so it is `Copy`, `Send` and `Sync`, holds nothing of what it read,
/// and has `const` construction, so a `static` holds one that is made of lists that are constants.
/// Two formats are equal where their options are, as the accessors answer them, a list being the
/// same names in the same order.
///
/// # What a judgement of a text allocates
///
/// A judgement of a text makes two lists while it reads the parameters, of where each stands and of
/// their order, so that a repeated name is found by halving, and gives them back: two allocations,
/// of 12 bytes for each of k places, where k is the fewer of the `;` after the subtype's end and a
/// quarter of the octets after it. It makes them exactly where the length is admitted, a `/` is
/// found, the type and the subtype are names, and after the subtype's end there are a `;` and at
/// least four octets, whether a parameter stands there or not and whether the text is refused or
/// not: `a/b;c=d`, `a/b;;;;` and `a/b;  ;` make them, and `a/b`, `a/b;c` and `a b;c=d` do not.
/// Under `refuse_parameters` no parameter is kept, and no list is made. Of any other text it
/// allocates nothing. A text makes lists of at most 6,996 bytes at a `max_length` of 1,024, and
/// 56,148 at 8,192.
///
/// The calls that judge a text are [`is_valid`](Self::is_valid), [`read_str`](Self::read_str),
/// [`try_read_str`](Self::try_read_str), [`read_value`](Self::read_value),
/// [`try_read_value`](Self::try_read_value), [`try_read`](Self::try_read), [`read`](Self::read),
/// [`write_str`](Self::write_str), [`write_parts`](Self::write_parts),
/// [`is_writable_str`](Self::is_writable_str) and [`is_writable_parts`](Self::is_writable_parts).
/// A read that answers a media type makes its two allocations beside them. A write of a value and a
/// check of one allocate nothing, but what the sink grows by.
///
/// ```
/// use ltr8_http::{Constraint, MediaTypeFormat, MediaTypeParserError, Reason};
///
/// static JSON_ONLY: MediaTypeFormat = match MediaTypeFormat::builder()
///     .refuse_parameters(true)
///     .suffixes(&["json"])
///     .build()
/// {
///     Ok(format) => format,
///     Err(_) => panic!("options that admit something"),
/// };
///
/// assert!(JSON_ONLY.is_valid("application/ld+json"));
/// assert!(matches!(
///     JSON_ONLY.read("application/xml"),
///     Err(MediaTypeParserError::Constraint { constraint: Constraint::Suffixes, .. }),
/// ));
/// assert!(matches!(
///     JSON_ONLY.read("application/json; charset=utf-8"),
///     Err(MediaTypeParserError::Syntax { reason: Reason::Parameter, index: Some(18), .. }),
/// ));
/// ```
///
/// A format is made by its builder alone, which refuses options that admit nothing, so its fields
/// are private:
///
/// ```compile_fail,E0451
/// let _ = ltr8_http::MediaTypeFormat {
///     min_length: 9,
///     max_length: 1,
///     refuse_parameters: false,
///     types: None,
///     suffixes: None,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MediaTypeFormat<'a> {
    min_length: u64,
    max_length: u64,
    refuse_parameters: bool,
    types: Option<&'a [&'a str]>,
    suffixes: Option<&'a [&'a str]>,
}

/// The options of a [`MediaTypeFormat`], set one at a time. A setter that is called twice keeps
/// the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct MediaTypeFormatBuilder<'a> {
    min_length: Option<u64>,
    max_length: Option<u64>,
    refuse_parameters: bool,
    types: Option<&'a [&'a str]>,
    suffixes: Option<&'a [&'a str]>,
}

/// Why a text is refused, before the error is made: the error's count is made only for a read
/// that answers it.
#[derive(Debug, Clone, Copy)]
enum Fault {
    Short,
    Long,
    Syntax(Reason, Option<usize>),
    Option(Constraint, usize, usize),
}

impl MediaTypeFormat<'static> {
    /// The format with no option set: a text of at most 1,024 code points, and any media type.
    pub const STANDARD: Self = Self {
        min_length: 0,
        max_length: MAX_LENGTH,
        refuse_parameters: false,
        types: None,
        suffixes: None,
    };
}

impl<'a> MediaTypeFormat<'a> {
    /// Begins a format whose options are set one at a time.
    pub const fn builder() -> MediaTypeFormatBuilder<'a> {
        MediaTypeFormatBuilder {
            min_length: None,
            max_length: None,
            refuse_parameters: false,
            types: None,
            suffixes: None,
        }
    }

    /// The least length of a text, in code points: 0 where none was given.
    #[must_use]
    pub const fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The greatest length of a text, in code points: the one given, or 1,024.
    #[must_use]
    pub const fn max_length(&self) -> u64 {
        self.max_length
    }

    /// Whether a media type with a parameter is refused: `false` unless `true` was given.
    #[must_use]
    pub const fn refuse_parameters(&self) -> bool {
        self.refuse_parameters
    }

    /// The names a type is one of, as given, or `None` where any type is admitted.
    #[must_use]
    pub const fn types(&self) -> Option<&'a [&'a str]> {
        self.types
    }

    /// The names a subtype is or ends in after a `+`, as given, or `None` where any subtype is
    /// admitted.
    #[must_use]
    pub const fn suffixes(&self) -> Option<&'a [&'a str]> {
        self.suffixes
    }

    /// Reads the text to a media type.
    ///
    /// A text is anything that gives its bytes, a `str` or octets that may be no UTF-8, which a
    /// media type, being ASCII, refuses where they stand. A range of a larger text is read from a
    /// slice of it, with no copy, and an index counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or it is no media type, a parameter under
    /// `refuse_parameters` among them, or it is one that the options refuse. The length is judged
    /// first, then the text in the order of [`Reason`], then `types` and `suffixes`. A refusal for
    /// the length counts the whole text for its `count`, where the quiet forms and the checks count
    /// no further than one code point past the bound. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    pub fn read<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<MediaType, MediaTypeParserError> {
        let text = text.as_ref();
        let scanned = self
            .judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        Ok(MediaType::make(text, scanned))
    }

    /// The media type that [`read`](Self::read) answers, or `None` where it refuses. It makes no
    /// error. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<MediaType> {
        let text = text.as_ref();
        let scanned = self.judge(text).ok()?;
        Some(MediaType::make(text, scanned))
    }

    /// Reads the text and answers it as it was given, borrowed: a text that [`read`](Self::read)
    /// reads, judged by every option as `read` judges it, and refused where `read` refuses it, with
    /// the same error. No media type is made. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, MediaTypeParserError> {
        let text = text.as_ref();
        self.judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        Ok(judged_str(text))
    }

    /// The text that [`read_str`](Self::read_str) answers, or `None` where it refuses. It makes no
    /// error. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judge(text).ok()?;
        Some(judged_str(text))
    }

    /// Reads the text and hands the caller's function where its parts stand, with no media type
    /// made: the text as given, borrowed, where the `/` stands and where the subtype ends, each in
    /// bytes from its start. The type is the text before the `/`, the subtype the text after it and
    /// before the subtype's end, and the parameters the text from there. The function is called
    /// once, only after the text and the options are judged, and never for a text refused; what it
    /// answers is the read's answer. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// ```
    /// use ltr8_http::MediaTypeFormat;
    ///
    /// let subtype = MediaTypeFormat::STANDARD.read_value("text/HTML; q=1", |text, slash, end| {
    ///     text[slash + 1..end].to_ascii_lowercase()
    /// })?;
    /// assert_eq!(subtype, "html");
    /// # Ok::<(), ltr8_http::MediaTypeParserError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<'t, V, T, F>(&self, text: &'t T, value: F) -> Result<V, MediaTypeParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(&'t str, usize, usize) -> V,
    {
        let text = text.as_ref();
        let scanned = self
            .judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        Ok(value(judged_str(text), scanned.slash, scanned.subtype_end))
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses. It makes no
    /// error, and calls the function only for a text it reads. It allocates as [What a judgement of
    /// a text allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    pub fn try_read_value<'t, V, T, F>(&self, text: &'t T, value: F) -> Option<V>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnOnce(&'t str, usize, usize) -> V,
    {
        let text = text.as_ref();
        let scanned = self.judge(text).ok()?;
        Some(value(judged_str(text), scanned.slash, scanned.subtype_end))
    }

    /// Whether [`read`](Self::read) reads the text. It makes no media type and no error. It
    /// allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judge(text.as_ref()).is_ok()
    }

    /// Appends the media type's canonical text, which [`Display`](core::fmt::Display) writes too.
    /// The format's [`read`](Self::read) of what it appends answers an equal media type.
    ///
    /// # Errors
    ///
    /// The canonical text is of a length the options refuse, a [`MediaTypeParserError::Length`];
    /// or the media type has a parameter under `refuse_parameters`, a
    /// [`MediaTypeParserError::Syntax`] for [`Reason::Parameter`] whose index is the first
    /// parameter's in the canonical text the write would have appended; or it is one that
    /// `types` or `suffixes` refuse, a [`MediaTypeParserError::Constraint`] whose places are in the
    /// text the write would have appended. They are judged in that order. Nothing is appended.
    pub fn write<S: Sink>(
        &self,
        sink: &mut S,
        media_type: &MediaType,
    ) -> Result<(), MediaTypeParserError> {
        self.writable(media_type)?;
        media_type.append(sink);
        Ok(())
    }

    /// Appends a text whose parts stand where [`read_value`](Self::read_value) hands them, as it
    /// is, where the format reads it: so that a value a caller made of the parts it was handed goes
    /// both ways. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read) of the text, its index into the text given. Nothing is
    /// appended.
    ///
    /// # Panics
    ///
    /// Where the text is of a length the format admits, and either it holds a `/` and `slash` is
    /// not its first `/` or `subtype_end` is not the first `;`, space or tab after it, or the
    /// text's end; or it holds no `/` and either is not its length. A text of a length the format
    /// refuses is refused for it, whatever its parts. Such parts are no parts of the text, a fault
    /// of the caller's and no refusal. [`is_writable_parts`](Self::is_writable_parts) answers
    /// `false` for them.
    pub fn write_parts<S: Sink>(
        &self,
        sink: &mut S,
        text: &str,
        slash: usize,
        subtype_end: usize,
    ) -> Result<(), MediaTypeParserError> {
        let octets = text.as_bytes();
        self.length(octets)
            .map_err(|fault| self.refusal(octets, fault))?;
        assert!(
            are_parts(octets, slash, subtype_end),
            "the text has no type before {slash} and no subtype before {subtype_end}"
        );
        self.grammar(octets)
            .map_err(|fault| self.refusal(octets, fault))?;
        sink.append(text);
        Ok(())
    }

    /// Appends the text as it is, where [`read_str`](Self::read_str) reads it, so that a text read
    /// and written goes both ways unchanged under every option. It allocates as [What a judgement
    /// of a text allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read) of the text, its index into the text given. Nothing is
    /// appended.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), MediaTypeParserError> {
        let octets = text.as_bytes();
        self.judge(octets)
            .map_err(|fault| self.refusal(octets, fault))?;
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the media type. It spells nothing and allocates
    /// nothing.
    #[must_use]
    pub fn is_writable(&self, media_type: &MediaType) -> bool {
        self.writable(media_type).is_ok()
    }

    /// Whether [`write_parts`](Self::write_parts) writes the text with these parts: `false`, and no
    /// panic, for parts that are no parts of it. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn is_writable_parts(&self, text: &str, slash: usize, subtype_end: usize) -> bool {
        let octets = text.as_bytes();
        self.length(octets).is_ok()
            && are_parts(octets, slash, subtype_end)
            && self.grammar(octets).is_ok()
    }

    /// Whether [`write_str`](Self::write_str) writes the text, which is where
    /// [`is_valid`](Self::is_valid) is true. It allocates as [What a judgement of a text
    /// allocates](MediaTypeFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    /// Judges the length, then the text, then the options on the media type it is.
    fn judge(&self, text: &[u8]) -> Result<Scanned, Fault> {
        self.length(text)?;
        self.grammar(text)
    }

    /// The bound that a length breaks, `min_length` first. The length is the text's code points,
    /// each ill-formed subpart of UTF-8 one, as ltr8-unicode-units counts them. A text that its
    /// octets settle is not read: one of more than four times the maximum in octets, or of fewer
    /// octets than the least.
    fn length(&self, text: &[u8]) -> Result<(), Fault> {
        if self.min_length > 0 && is_shorter_than_code_points_bytes(text, figure(self.min_length)) {
            return Err(Fault::Short);
        }
        if is_longer_than_code_points_bytes(text, figure(self.max_length)) {
            return Err(Fault::Long);
        }
        Ok(())
    }

    /// Reads a text of a length the options admit, then judges `types` and `suffixes`.
    fn grammar(&self, text: &[u8]) -> Result<Scanned, Fault> {
        let scanned = read::scan(text, self.refuse_parameters).map_err(|(kind, index)| {
            let (reason, index) = kind.media_type(index);
            Fault::Syntax(reason, index)
        })?;
        match self.broken(scanned.type_(text), scanned.subtype(text)) {
            Some(constraint) => Err(Fault::Option(
                constraint,
                scanned.slash,
                scanned.subtype_end,
            )),
            None => Ok(scanned),
        }
    }

    /// The error of a text refused, its count made here and only here.
    fn refusal(&self, text: &[u8], fault: Fault) -> MediaTypeParserError {
        let count = || u64::try_from(code_point_length(text)).unwrap_or(u64::MAX);
        match fault {
            Fault::Short => MediaTypeParserError::Length {
                constraint: Constraint::MinLength,
                count: count(),
                bound: self.min_length,
            },
            Fault::Long => MediaTypeParserError::Length {
                constraint: Constraint::MaxLength,
                count: count(),
                bound: self.max_length,
            },
            Fault::Syntax(reason, index) => MediaTypeParserError::Syntax { reason, index },
            Fault::Option(constraint, slash, subtype_end) => MediaTypeParserError::Constraint {
                constraint,
                slash,
                subtype_end,
            },
        }
    }

    /// Judges a media type to be written: the length of its canonical text, `min_length` first,
    /// then a parameter under `refuse_parameters`, as the read of that text would, then `types`
    /// and `suffixes`.
    fn writable(&self, media_type: &MediaType) -> Result<(), MediaTypeParserError> {
        let count = u64::try_from(media_type.written_length()).unwrap_or(u64::MAX);
        let (constraint, bound) = if count < self.min_length {
            (Constraint::MinLength, self.min_length)
        } else if count > self.max_length {
            (Constraint::MaxLength, self.max_length)
        } else {
            let (parameters, slash, subtype_end) = media_type.parts();
            // As the read of the canonical text refuses it: its first parameter begins after the
            // `;` that ends the subtype, which no whitespace follows.
            if self.refuse_parameters && parameters > 0 {
                return Err(MediaTypeParserError::Syntax {
                    reason: Reason::Parameter,
                    index: Some(subtype_end + 1),
                });
            }
            let broken = self.broken(
                media_type.type_().as_bytes(),
                media_type.subtype().as_bytes(),
            );
            return match broken {
                Some(constraint) => Err(MediaTypeParserError::Constraint {
                    constraint,
                    slash,
                    subtype_end,
                }),
                None => Ok(()),
            };
        };
        Err(MediaTypeParserError::Length {
            constraint,
            count,
            bound,
        })
    }

    /// The first of `types` and `suffixes` that the parts break. The type and the subtype are ASCII
    /// and may be in any case.
    fn broken(&self, type_: &[u8], subtype: &[u8]) -> Option<Constraint> {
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

impl Default for MediaTypeFormat<'static> {
    /// [`MediaTypeFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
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

/// Whether `slash` and `subtype_end` stand where a read of the text hands them: the first `/`, and
/// the first `;`, space or tab after it or the end. A text with no `/` has both at its end.
fn are_parts(text: &[u8], slash: usize, subtype_end: usize) -> bool {
    match text.iter().position(|&octet| octet == b'/') {
        None => slash == text.len() && subtype_end == text.len(),
        Some(at) => {
            let end = text[at + 1..]
                .iter()
                .position(|&octet| matches!(octet, b';' | b' ' | b'\t'))
                .map_or(text.len(), |end| at + 1 + end);
            slash == at && subtype_end == end
        }
    }
}

/// A figure of the options as a count of code points to judge by. Every figure a format holds is
/// at most 8,192, which every `usize` holds.
fn figure(figure: u64) -> usize {
    usize::try_from(figure).unwrap_or(usize::MAX)
}

/// The judged text as a `str`. A judged text is ASCII, so the `str` is always made.
fn judged_str(text: &[u8]) -> &str {
    str::from_utf8(text).unwrap_or("")
}

impl<'a> MediaTypeFormatBuilder<'a> {
    /// Admits a text of at least this many code points, each ill-formed subpart of UTF-8 one.
    pub const fn min_length(mut self, code_points: u64) -> Self {
        self.min_length = Some(code_points);
        self
    }

    /// Admits a text of at most this many code points, each ill-formed subpart of UTF-8 one, which
    /// is 1 to 8,192.
    pub const fn max_length(mut self, code_points: u64) -> Self {
        self.max_length = Some(code_points);
        self
    }

    /// Where `true`, admits a media type with no parameter alone, and refuses a parameter as the
    /// text's syntax, for [`Reason::Parameter`].
    pub const fn refuse_parameters(mut self, refuse: bool) -> Self {
        self.refuse_parameters = refuse;
        self
    }

    /// Admits a media type whose type is one of these names, compared without ASCII case.
    pub const fn types(mut self, names: &'a [&'a str]) -> Self {
        self.types = Some(names);
        self
    }

    /// Admits a media type whose subtype is one of these names, or ends in `+` and one of them,
    /// compared without ASCII case.
    pub const fn suffixes(mut self, names: &'a [&'a str]) -> Self {
        self.suffixes = Some(names);
        self
    }

    /// Makes the format.
    ///
    /// # Errors
    ///
    /// Options make no format where `types` or `suffixes` is empty, which would admit nothing,
    /// where `max_length` is 0 or above 8,192, where `min_length` is above `max_length`, set or by
    /// default, where `types` holds a name that is no `restricted-name`, or where `suffixes` holds
    /// one that is none or holds a `+`. The error says which, and names the first it finds, in
    /// this order: `max_length`, `min_length`, `types`, `suffixes`.
    pub const fn build(self) -> Result<MediaTypeFormat<'a>, BuildError> {
        let max_length = match self.max_length {
            Some(max) => max,
            None => MAX_LENGTH,
        };
        if max_length == 0 {
            return Err(BuildError("max_length is 0, which admits no text"));
        }
        if max_length > UPPER_BOUND {
            return Err(BuildError("max_length is above 8192, the most there is"));
        }
        let min_length = match self.min_length {
            Some(min) => min,
            None => 0,
        };
        if min_length > max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        if let Some(names) = self.types {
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
        if let Some(names) = self.suffixes {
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
        Ok(MediaTypeFormat {
            min_length,
            max_length,
            refuse_parameters: self.refuse_parameters,
            types: self.types,
            suffixes: self.suffixes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bound(format: &MediaTypeFormat<'_>, text: &[u8]) -> Option<Constraint> {
        match format.length(text) {
            Err(Fault::Short) => Some(Constraint::MinLength),
            Err(Fault::Long) => Some(Constraint::MaxLength),
            _ => None,
        }
    }

    /// The length is the text's code points, each ill-formed subpart of UTF-8 one, at the limit,
    /// one under and one over, for characters of one to four octets and for a subpart of each
    /// length.
    #[test]
    fn the_length_is_counted_in_code_points() {
        let format = MediaTypeFormat::builder().min_length(3).max_length(10);
        let format = format.build().unwrap();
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
            assert_eq!(bound(&format, &of(2)), Some(Constraint::MinLength));
            assert_eq!(bound(&format, &of(3)), None);
            assert_eq!(bound(&format, &of(10)), None);
            assert_eq!(bound(&format, &of(11)), Some(Constraint::MaxLength));
        }
        // A surrogate's encoding is three octets and three subparts.
        let surrogate = [0xED, 0xA0, 0x80];
        assert_eq!(bound(&format, &surrogate.repeat(3)), None);
        assert_eq!(
            bound(&format, &surrogate.repeat(4)),
            Some(Constraint::MaxLength)
        );
        assert_eq!(bound(&format, &surrogate), None);
        // The octets settle some: fewer than the least, and more than four times the greatest.
        assert_eq!(bound(&format, b""), Some(Constraint::MinLength));
        assert_eq!(bound(&format, &[b'a'; 41]), Some(Constraint::MaxLength));
        assert_eq!(bound(&format, &[0xF0, 0x9F, 0x98, 0x80].repeat(10)), None);
        let standard = MediaTypeFormat::STANDARD;
        for (text, expected) in [
            ("a".repeat(1024), None),
            ("a".repeat(1025), Some(Constraint::MaxLength)),
            ("\u{1f600}".repeat(1024), None),
            ("\u{1f600}".repeat(1025), Some(Constraint::MaxLength)),
        ] {
            assert_eq!(bound(&standard, text.as_bytes()), expected);
        }
    }

    /// The parts a read hands are the parts `write_parts` takes, and no others.
    #[test]
    fn the_parts_are_where_a_read_hands_them() {
        for text in ["a/b", "a/b;c=d", "a/b c", "a/b\t;", "ab", "", "a/b/c;d=/"] {
            let octets = text.as_bytes();
            let (slash, end) = match read::scan(octets, false) {
                Ok(scanned) => (scanned.slash, scanned.subtype_end),
                Err(_) => {
                    let slash = text.find('/').unwrap_or(text.len());
                    let end = text[slash.min(text.len())..]
                        .find([';', ' ', '\t'])
                        .map_or(text.len(), |at| slash + at);
                    (slash, end)
                }
            };
            assert!(are_parts(octets, slash, end), "{text}");
            assert!(!are_parts(octets, slash + 1, end), "{text}");
            assert!(!are_parts(octets, slash, end + 1), "{text}");
        }
    }

    /// The suite's `choice-length-limit.write-upper-bound.3` and `.4` state a media type whose
    /// canonical text is 8,193 code points, which no format a caller makes reads, since none is
    /// made with a greater `max_length`. A format of the crate's own, of the text's own length,
    /// reads it here, and the format of the upper bound refuses its write for `max_length`, with
    /// the text's count, and appends nothing.
    #[test]
    fn a_media_type_past_the_upper_bound_is_refused_by_the_write() {
        let unbounded = MediaTypeFormat {
            max_length: 8193,
            ..MediaTypeFormat::STANDARD
        };
        let upper = MediaTypeFormat::builder().max_length(8192).build().unwrap();
        for text in [
            alloc::format!("a/b;c={}", "d".repeat(8187)),
            alloc::format!("a/b;c=\"{}e\"", "\\\"".repeat(4092)),
        ] {
            assert_eq!(text.chars().count(), 8193);
            let media_type = unbounded.read(&text).unwrap();
            let mut sink = alloc::string::String::from("<");
            assert_eq!(
                upper.write(&mut sink, &media_type),
                Err(MediaTypeParserError::Length {
                    constraint: Constraint::MaxLength,
                    count: 8193,
                    bound: 8192,
                })
            );
            assert!(!upper.is_writable(&media_type));
            assert_eq!(sink, "<");
            unbounded.write(&mut sink, &media_type).unwrap();
            assert_eq!(sink[1..], text);
        }
    }
}
