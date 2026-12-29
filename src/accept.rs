use alloc::vec::Vec;
use core::fmt;
use core::str::{self, FromStr};

use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

use crate::error::{AcceptParserError, AcceptReason, BuildError, Constraint};
use crate::field::list_elements;
use crate::media_type::{MediaType, Parameters};
use crate::read::{self, ONE};
use crate::sink::Sink;

/// 1,024 code points, the longest text that a format admits where no option says otherwise: the
/// longest values in common use, a browser's of several hundred among them, and a media type's own
/// default.
const MAX_LENGTH: u64 = 1024;
/// 8,192 code points, the most that `max_length` may be: eight times the default, and the length a
/// server commonly holds a whole field line to.
const UPPER_BOUND: u64 = 8 * MAX_LENGTH;

/// The value of an `Accept` field (RFC 9110 section 12.5.1): the media ranges a request prefers,
/// each with its weight, in the order the field gives them, as in
/// `text/html, application/xml;q=0.9, */*;q=0.8`.
///
/// **The text is the field's combined value.** A request may carry `Accept` on several field
/// lines, and its value is the lines' values in order, joined by commas (sections 5.2 and 5.3), so
/// a caller with several lines joins them with `", "` and reads the one text.
///
/// **The list** is read by section 5.6.1's rule for a recipient, as
/// [`field::list_elements`](crate::field::list_elements) walks it: elements separated by a comma
/// with whitespace about it, and empty elements, which count for nothing. Whitespace at either end
/// of the text, beside no comma, is refused: section 5.5 has the parser of a field line exclude it
/// before it evaluates the value, so a value handed over has none.
///
/// **A field present and empty**, the empty text or `,`, is an `Accept` of no range, and every
/// media type's weight is then 0, by section 12.4.3: "If no wildcard is present, values that are
/// not explicitly mentioned in the field are considered unacceptable." A request with no `Accept`
/// field has no preference (section 12.4.1), which is no value of this type.
///
/// [`Display`](fmt::Display) writes the canonical text: each range's, in order, joined by `", "`,
/// as section 5.3 advises ("For consistency, use comma SP."), and nothing for an `Accept` of no
/// range. It is held to no bound, so it may be longer than the text read: `a/b,a/b` writes
/// `a/b, a/b`. [`FromStr`] reads as [`AcceptFormat::STANDARD`] does.
///
/// ```
/// use ltr8_http::{AcceptFormat, MediaTypeFormat};
///
/// let accept = AcceptFormat::STANDARD.read("text/html, application/*;q=0.9, */*;q=0.1")?;
/// let html = MediaTypeFormat::STANDARD.read("text/html").unwrap();
/// let json = MediaTypeFormat::STANDARD.read("application/json").unwrap();
/// assert_eq!(accept.weight(&html), 1000);
/// assert_eq!(accept.weight(&json), 900);
/// assert_eq!(accept.to_string(), "text/html, application/*;q=0.9, */*;q=0.1");
/// # Ok::<(), ltr8_http::AcceptParserError>(())
/// ```
///
/// An `Accept` is made by a read alone, so a write is never handed one that no read gives. Its
/// field is private, and it has no default:
///
/// ```compile_fail,E0451
/// let _ = ltr8_http::Accept { ranges: Vec::new() };
/// ```
///
/// ```compile_fail,E0599
/// let _ = ltr8_http::Accept::default();
/// ```
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Accept {
    ranges: Vec<MediaRange>,
}

impl Accept {
    /// The media ranges, each with its weight, in the order the field gives them. An empty element
    /// is none of them, and two ranges alike are both kept.
    #[must_use]
    pub fn ranges(&self) -> &[MediaRange] {
        &self.ranges
    }

    /// The weight this field gives the media type, in thousandths from 0 to 1,000, by RFC 9110
    /// section 12.5.1: the weight of the most specific range that
    /// [`matches`](MediaRange::matches) it. `type/subtype` is more specific than `type/*`, which
    /// is more specific than `*/*`, and of two of one kind, the one with more parameters; of two as
    /// specific, the first in the field. Where no range matches it the weight is 0, not acceptable
    /// (section 12.4.3), and so it is for every media type of an `Accept` of no range.
    #[must_use]
    pub fn weight(&self, media_type: &MediaType) -> u16 {
        let mut decides: Option<&MediaRange> = None;
        for range in &self.ranges {
            if decides.is_none_or(|decides| range.precedes(decides)) && range.matches(media_type) {
                decides = Some(range);
            }
        }
        decides.map_or(0, MediaRange::weight)
    }

    /// The length in bytes of the canonical text, which is ASCII, so its code points too.
    fn written_length(&self) -> usize {
        let commas = self.ranges.len().saturating_sub(1) * 2;
        commas
            + self
                .ranges
                .iter()
                .map(MediaRange::written_length)
                .sum::<usize>()
    }

    fn spell(&self, piece: &mut impl FnMut(&str)) {
        for (at, range) in self.ranges.iter().enumerate() {
            if at > 0 {
                piece(", ");
            }
            range.spell(piece);
        }
    }
}

impl fmt::Display for Accept {
    /// Writes the canonical text. A width and a precision act on it as on a `String`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display(f, |mut piece| self.spell(&mut piece))
    }
}

impl FromStr for Accept {
    type Err = AcceptParserError;

    /// Reads the text as [`AcceptFormat::STANDARD`] does.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        AcceptFormat::STANDARD.read(text)
    }
}

/// A media range of an `Accept` field (RFC 9110 section 12.5.1), with the weight that follows it:
/// `*/*`, every media type; `type/*`, every subtype of one type; or `type/subtype`, one media type;
/// each with parameters. It is a pattern over media types and no media type, so a
/// [`MediaTypeFormat`](crate::MediaTypeFormat) refuses it.
///
/// It is made by a read and by nothing else: an element of an [`Accept`], or one read alone by
/// [`AcceptFormat::read_media_range`], which reads exactly what an element is. The type and the
/// subtype are RFC 6838 section 4.2's `restricted-name`, in lower case, or `*`. The parameters are
/// read and compared as a media type's are. A parameter named `q`, in any case and wherever it
/// stands among them, is the weight and no parameter of the range, as section 12.5.1 has a
/// recipient read it.
///
/// The weight is section 12.4.2's `qvalue` in thousandths, from 0 to 1,000, and 1,000 where the
/// range has no `q`. Three decimal places are all a `qvalue` has, so the integer holds each
/// exactly, as no floating point number holds 0.001, and two weights compare as integers.
///
/// [`Display`](fmt::Display) writes the canonical text: the range as a media type's canonical text
/// is written, then `;q=` and the weight in the fewest digits where it is not 1 (`0`, `0.5`,
/// `0.05`, `0.001`). It is never longer than the text read. [`FromStr`] reads as
/// [`AcceptFormat::STANDARD`]'s `read_media_range` does.
///
/// Its fields are private, and it has no default:
///
/// ```compile_fail,E0451
/// let media = ltr8_http::MediaTypeFormat::STANDARD.read("a/b").unwrap();
/// let _ = ltr8_http::MediaRange { media, weight: 1001 };
/// ```
///
/// ```compile_fail,E0599
/// let _ = ltr8_http::MediaRange::default();
/// ```
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MediaRange {
    /// The type, the subtype and the parameters, held as a media type's are, `*` among them.
    media: MediaType,
    weight: u16,
}

impl MediaRange {
    /// The type, in lower case, or `*` where the range is `*/*`.
    #[must_use]
    pub fn type_(&self) -> &str {
        self.media.type_()
    }

    /// The subtype, in lower case, or `*` where the range is `type/*` or `*/*`.
    #[must_use]
    pub fn subtype(&self) -> &str {
        self.media.subtype()
    }

    /// The parameters but the weight, in ascending order of their names, as lower case, each a name
    /// and a value, as a media type's are.
    #[must_use]
    pub fn parameters(&self) -> Parameters<'_> {
        self.media.parameters()
    }

    /// The value of the parameter of this name, which is matched without regard to ASCII case. The
    /// weight is none: `parameter("q")` is `None`.
    #[must_use]
    pub fn parameter(&self, name: &str) -> Option<&str> {
        self.media.parameter(name)
    }

    /// The weight, in thousandths: 0 to 1,000, 0 not acceptable, and 1,000 where the range has no
    /// `q`.
    #[must_use]
    pub const fn weight(&self) -> u16 {
        self.weight
    }

    /// Whether the range covers the media type: its type is the range's or the range's is `*`, its
    /// subtype is the range's or the range's is `*`, and it has each of the range's parameters with
    /// an equal value, as two media types compare one. It may have others. The weight plays no
    /// part.
    #[must_use]
    pub fn matches(&self, media_type: &MediaType) -> bool {
        let (type_, subtype) = (self.type_(), self.subtype());
        (type_ == "*" || type_ == media_type.type_())
            && (subtype == "*" || subtype == media_type.subtype())
            && self
                .parameters()
                .all(|(name, value)| media_type.parameter(name) == Some(value))
    }

    /// Whether this range is more specific than the other, so that where both match a media type
    /// its weight decides: the kind first, then the number of parameters.
    fn precedes(&self, other: &Self) -> bool {
        let (kind, other_kind) = (self.kind(), other.kind());
        if kind == other_kind {
            self.parameters().len() > other.parameters().len()
        } else {
            kind > other_kind
        }
    }

    fn kind(&self) -> u8 {
        if self.type_() == "*" {
            0
        } else if self.subtype() == "*" {
            1
        } else {
            2
        }
    }

    /// The length in bytes of the canonical text, which is ASCII, so its code points too.
    fn written_length(&self) -> usize {
        let mut length = 0;
        self.spell(&mut |piece| length += piece.len());
        length
    }

    fn spell(&self, piece: &mut impl FnMut(&str)) {
        self.media.spell(piece);
        if self.weight == ONE {
            return;
        }
        if self.weight == 0 {
            piece(";q=0");
            return;
        }
        piece(";q=0.");
        let digits = [
            b'0' + (self.weight / 100) as u8,
            b'0' + (self.weight / 10 % 10) as u8,
            b'0' + (self.weight % 10) as u8,
        ];
        let kept = 3 - digits.iter().rev().take_while(|&&d| d == b'0').count();
        piece(str::from_utf8(&digits[..kept]).unwrap_or(""));
    }
}

impl fmt::Display for MediaRange {
    /// Writes the canonical text. A width and a precision act on it as on a `String`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display(f, |mut piece| self.spell(&mut piece))
    }
}

impl fmt::Debug for MediaRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaRange")
            .field("type", &self.type_())
            .field("subtype", &self.subtype())
            .field("parameters", &DebugParameters(self.parameters()))
            .field("weight", &self.weight)
            .finish()
    }
}

struct DebugParameters<'a>(Parameters<'a>);

impl fmt::Debug for DebugParameters<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map().entries(self.0.clone()).finish()
    }
}

impl FromStr for MediaRange {
    type Err = AcceptParserError;

    /// Reads the text as [`AcceptFormat::STANDARD`]'s
    /// [`read_media_range`](AcceptFormat::read_media_range) does.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        AcceptFormat::STANDARD.read_media_range(text)
    }
}

/// Writes the pieces to the formatter, padded as a `String` is where a width or a precision is
/// given.
fn display(f: &mut fmt::Formatter<'_>, spell: impl Fn(&mut dyn FnMut(&str))) -> fmt::Result {
    if f.width().is_none() && f.precision().is_none() {
        let mut result = Ok(());
        spell(&mut |piece| {
            if result.is_ok() {
                result = f.write_str(piece);
            }
        });
        return result;
    }
    let mut text = alloc::string::String::new();
    spell(&mut |piece| text.push_str(piece));
    f.pad(&text)
}

/// Reads the value of an `Accept` field, and one media range of it alone, and writes each, under
/// one set of options: one immutable value for both directions.
///
/// [`STANDARD`](Self::STANDARD) is the format of no option. [`builder`](Self::builder) makes
/// another:
///
/// | Option | Admits | Where it is not set |
/// |---|---|---|
/// | `min_length` | a text of at least this many code points, 0 or more | 0 |
/// | `max_length` | a text of at most this many code points, 1 to 8,192 | 1,024 |
///
/// The length is the code points of the text as it is written, each ill-formed subpart of UTF-8
/// one, and is judged first: a text of a length the options refuse is refused for that, whatever
/// else is wrong with it, as an [`AcceptParserError::Length`]. The bound on the length bounds the
/// number of elements, empty ones among them, so no option counts them. RFC 9110 bounds no field,
/// and the bound is the library's.
///
/// A field is read by the list rule, and each element as
/// [`read_media_range`](Self::read_media_range) reads one, from the left, each wholly before the
/// next: the first element refused decides, with an index from the start of the field. Within one
/// element, the `/`, the type, the subtype, then the parameters from the left, and the weight's
/// value last.
///
/// A value this format reads is a value it writes, for every option but the bound on the length:
/// a write chooses one spelling, the canonical text, which may be shorter than `min_length` or, of
/// an `Accept`, longer than `max_length`, though the text read was within them. `read_str` and
/// `write_str` always go both ways.
///
/// A format is `Copy`, `Send` and `Sync`, holds nothing of what it read, and has `const`
/// construction.
///
/// ```
/// use ltr8_http::{AcceptFormat, AcceptParserError, AcceptReason};
///
/// let accept = AcceptFormat::STANDARD.read("text/html;q=0.5;level=1, , */*;q=0")?;
/// assert_eq!(accept.ranges().len(), 2);
/// assert_eq!(accept.ranges()[0].parameter("level"), Some("1"));
/// assert_eq!(accept.ranges()[0].weight(), 500);
/// assert!(matches!(
///     AcceptFormat::STANDARD.read("text/html, a/b;q=2"),
///     Err(AcceptParserError::Syntax { reason: AcceptReason::Weight, index: 17, .. }),
/// ));
/// # Ok::<(), AcceptParserError>(())
/// ```
///
/// A format is made by its builder alone, which refuses options that admit nothing, so its fields
/// are private:
///
/// ```compile_fail,E0451
/// let _ = ltr8_http::AcceptFormat { min_length: 9, max_length: 1 };
/// ```
///
/// # What a judgement of a text allocates
///
/// A judgement of a range makes the two lists that a media type's does, as
/// [`MediaTypeFormat`](crate::MediaTypeFormat#what-a-judgement-of-a-text-allocates) states them: 12
/// bytes for each of k places, k the fewer of the `;` after the subtype's end and a quarter of the
/// octets after it, a weight among them, exactly where the length is admitted, a `/` is found, the
/// type and the subtype are names or `*` where a range admits it, and after the subtype's end there
/// are a `;` and at least four octets, whether the range is refused or not. A judgement of a field
/// makes them for each element with room, up to the first refused, each given back before the next,
/// and makes no list of ranges: a field of 8,192 code points makes 2,048 allocations at most, since
/// an element with room is at least seven octets and a comma. Of any other text it allocates
/// nothing.
///
/// The calls that judge a text are [`is_valid`](Self::is_valid), [`read_str`](Self::read_str),
/// [`try_read_str`](Self::try_read_str), [`write_str`](Self::write_str),
/// [`is_writable_str`](Self::is_writable_str), [`read`](Self::read), [`try_read`](Self::try_read),
/// [`is_valid_media_range`](Self::is_valid_media_range),
/// [`read_media_range`](Self::read_media_range) and
/// [`try_read_media_range`](Self::try_read_media_range). A read that answers a value makes its
/// allocations beside them. A write of a value and a check of one allocate nothing, but what the
/// sink grows by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AcceptFormat {
    min_length: u64,
    max_length: u64,
}

/// The options of an [`AcceptFormat`], set one at a time. A setter that is called twice keeps the
/// second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct AcceptFormatBuilder {
    min_length: Option<u64>,
    max_length: Option<u64>,
}

/// Why a text is refused, before the error is made: the error's count is made only for a read
/// that answers it.
#[derive(Debug, Clone, Copy)]
enum Fault {
    Short,
    Long,
    Syntax(AcceptReason, usize),
}

impl AcceptFormat {
    /// The format with no option set: a text of at most 1,024 code points.
    pub const STANDARD: Self = Self {
        min_length: 0,
        max_length: MAX_LENGTH,
    };

    /// Begins a format whose options are set one at a time.
    pub const fn builder() -> AcceptFormatBuilder {
        AcceptFormatBuilder {
            min_length: None,
            max_length: None,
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

    /// Reads the text, the combined value of an `Accept` field, to its ranges.
    ///
    /// A text is anything that gives its bytes, a `str` or octets that may be no UTF-8, which a
    /// range, being ASCII, refuses where they stand. A range of a larger text is read from a slice
    /// of it, with no copy, and an index counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or an element of it is no media range. A
    /// refusal for the length counts the whole text for its `count`, where the quiet forms and the
    /// checks count no further than one code point past the bound. It allocates as [What a
    /// judgement of a text allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    pub fn read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Result<Accept, AcceptParserError> {
        let text = text.as_ref();
        let mut ranges = Vec::new();
        self.judge_field(text, Some(&mut ranges))
            .map_err(|fault| self.refusal(text, fault))?;
        Ok(Accept { ranges })
    }

    /// The `Accept` that [`read`](Self::read) answers, or `None` where it refuses. It makes no
    /// error. It allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<Accept> {
        let mut ranges = Vec::new();
        self.judge_field(text.as_ref(), Some(&mut ranges)).ok()?;
        Some(Accept { ranges })
    }

    /// Reads the text and answers it as it was given, borrowed: a text that [`read`](Self::read)
    /// reads, judged by every option as `read` judges it, and refused where `read` refuses it, with
    /// the same error. It is not the canonical text, and no range is made. It allocates as [What a
    /// judgement of a text allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, AcceptParserError> {
        let text = text.as_ref();
        self.judge_field(text, None)
            .map_err(|fault| self.refusal(text, fault))?;
        Ok(judged_str(text))
    }

    /// The text that [`read_str`](Self::read_str) answers, or `None` where it refuses. It makes no
    /// error. It allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judge_field(text, None).ok()?;
        Some(judged_str(text))
    }

    /// Whether [`read`](Self::read) reads the text. It makes no range and no error. It allocates as
    /// [What a judgement of a text allocates](AcceptFormat#what-a-judgement-of-a-text-allocates)
    /// says.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judge_field(text.as_ref(), None).is_ok()
    }

    /// Reads the text as one media range and its weight: one element of an `Accept` list, read by
    /// the same code as each element [`read`](Self::read) reads, with the same reasons, and held to
    /// this format's `min_length` and `max_length`. Whitespace at either end is refused, as a
    /// field's read refuses it at the ends of the value it is handed, and a comma outside a quoted
    /// string is a character no name or token holds. The empty text is no range, `NoSlash` at 0.
    /// With [`field::list_elements`](crate::field::list_elements), it reads each element of a list
    /// a caller splits itself. It allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or it is no media range.
    pub fn read_media_range<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<MediaRange, AcceptParserError> {
        let text = text.as_ref();
        self.judge_range(text)
            .map_err(|fault| self.refusal(text, fault))
    }

    /// The range that [`read_media_range`](Self::read_media_range) answers, or `None` where it
    /// refuses. It makes no error. It allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn try_read_media_range<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<MediaRange> {
        self.judge_range(text.as_ref()).ok()
    }

    /// Whether [`read_media_range`](Self::read_media_range) reads the text. It makes no error. It
    /// allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn is_valid_media_range<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        let text = text.as_ref();
        self.length(text).is_ok() && read::scan_range(text).is_ok()
    }

    /// Appends the canonical text of the `Accept`, which [`Display`](fmt::Display) writes too, and
    /// which [`read`](Self::read) reads back to an equal value: each range's canonical text, in
    /// order, joined by `", "`, and nothing for an `Accept` of no range.
    ///
    /// # Errors
    ///
    /// The canonical text is of a length the options refuse, an [`AcceptParserError::Length`] of
    /// its count. Nothing is appended.
    pub fn write<S: Sink>(&self, sink: &mut S, accept: &Accept) -> Result<(), AcceptParserError> {
        let length = accept.written_length();
        self.writable(length)?;
        sink.reserve_bytes(length);
        accept.spell(&mut |piece| sink.append(piece));
        Ok(())
    }

    /// Appends the canonical text of the range, which [`Display`](fmt::Display) writes too, and
    /// which [`read_media_range`](Self::read_media_range) reads back to an equal range.
    ///
    /// # Errors
    ///
    /// Those of [`write`](Self::write), of the range's canonical text. Nothing is appended.
    pub fn write_media_range<S: Sink>(
        &self,
        sink: &mut S,
        range: &MediaRange,
    ) -> Result<(), AcceptParserError> {
        let length = range.written_length();
        self.writable(length)?;
        sink.reserve_bytes(length);
        range.spell(&mut |piece| sink.append(piece));
        Ok(())
    }

    /// Appends the text as it is, where [`read_str`](Self::read_str) reads it, so that a field read
    /// and written goes both ways unchanged under every option. It allocates as [What a judgement
    /// of a text allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read) of the text, its index into the text given. Nothing is
    /// appended.
    pub fn write_str<S: Sink>(&self, sink: &mut S, text: &str) -> Result<(), AcceptParserError> {
        let octets = text.as_bytes();
        self.judge_field(octets, None)
            .map_err(|fault| self.refusal(octets, fault))?;
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the `Accept`: the length of its canonical text,
    /// counted and not spelled. It allocates nothing.
    #[must_use]
    pub fn is_writable(&self, accept: &Accept) -> bool {
        self.writable(accept.written_length()).is_ok()
    }

    /// Whether [`write_media_range`](Self::write_media_range) writes the range. It allocates
    /// nothing.
    #[must_use]
    pub fn is_writable_media_range(&self, range: &MediaRange) -> bool {
        self.writable(range.written_length()).is_ok()
    }

    /// Whether [`write_str`](Self::write_str) writes the text, which is where
    /// [`is_valid`](Self::is_valid) is true. It allocates as [What a judgement of a text
    /// allocates](AcceptFormat#what-a-judgement-of-a-text-allocates) says.
    #[must_use]
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    /// The bound that a length breaks, `min_length` first, as a media type's format judges it.
    fn length(&self, text: &[u8]) -> Result<(), Fault> {
        if self.min_length > 0 && is_shorter_than_code_points_bytes(text, figure(self.min_length)) {
            return Err(Fault::Short);
        }
        if is_longer_than_code_points_bytes(text, figure(self.max_length)) {
            return Err(Fault::Long);
        }
        Ok(())
    }

    /// Judges a field: its length, then each element from the left, its index from the field's
    /// start. Each range read is kept where `into` is given.
    fn judge_field(
        &self,
        text: &[u8],
        mut into: Option<&mut Vec<MediaRange>>,
    ) -> Result<(), Fault> {
        self.length(text)?;
        let mut elements = list_elements(text);
        while let Some(element) = elements.next() {
            let from = element.start;
            let element = &text[element];
            let scanned = read::scan_range(element)
                .map_err(|(kind, index)| Fault::Syntax(kind.accept(), from + index))?;
            if let Some(ranges) = into.as_deref_mut() {
                if ranges.capacity() == 0 {
                    // The list is made at the first range read, at the size of the elements left,
                    // counted by a walk that allocates nothing, so that it is never grown.
                    ranges.reserve_exact(1 + elements.clone().count());
                }
                let weight = scanned.weight;
                ranges.push(MediaRange {
                    media: MediaType::make(element, scanned),
                    weight,
                });
            }
        }
        Ok(())
    }

    /// Judges a range read alone: its length, then the range.
    fn judge_range(&self, text: &[u8]) -> Result<MediaRange, Fault> {
        self.length(text)?;
        let scanned =
            read::scan_range(text).map_err(|(kind, index)| Fault::Syntax(kind.accept(), index))?;
        let weight = scanned.weight;
        Ok(MediaRange {
            media: MediaType::make(text, scanned),
            weight,
        })
    }

    /// The error of a text refused, its count made here and only here.
    fn refusal(&self, text: &[u8], fault: Fault) -> AcceptParserError {
        let count = || u64::try_from(code_point_length(text)).unwrap_or(u64::MAX);
        match fault {
            Fault::Short => AcceptParserError::Length {
                constraint: Constraint::MinLength,
                count: count(),
                bound: self.min_length,
            },
            Fault::Long => AcceptParserError::Length {
                constraint: Constraint::MaxLength,
                count: count(),
                bound: self.max_length,
            },
            Fault::Syntax(reason, index) => AcceptParserError::Syntax { reason, index },
        }
    }

    /// Judges the length of a canonical text to be written, `min_length` first.
    fn writable(&self, length: usize) -> Result<(), AcceptParserError> {
        let count = u64::try_from(length).unwrap_or(u64::MAX);
        let (constraint, bound) = if count < self.min_length {
            (Constraint::MinLength, self.min_length)
        } else if count > self.max_length {
            (Constraint::MaxLength, self.max_length)
        } else {
            return Ok(());
        };
        Err(AcceptParserError::Length {
            constraint,
            count,
            bound,
        })
    }
}

impl Default for AcceptFormat {
    /// [`AcceptFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

/// A figure of the options as a count of code points to judge by. Every figure a format holds is
/// at most 8,192, which every `usize` holds.
fn figure(figure: u64) -> usize {
    usize::try_from(figure).unwrap_or(usize::MAX)
}

/// The judged text as a `str`. A judged field is ASCII, so the `str` is always made.
fn judged_str(text: &[u8]) -> &str {
    str::from_utf8(text).unwrap_or("")
}

impl AcceptFormatBuilder {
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

    /// Makes the format.
    ///
    /// # Errors
    ///
    /// Options make no format where `max_length` is 0 or above 8,192, or where `min_length` is
    /// above `max_length`, set or by default. The error says which, and names the first it finds,
    /// in this order: `max_length`, `min_length`.
    pub const fn build(self) -> Result<AcceptFormat, BuildError> {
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
        Ok(AcceptFormat {
            min_length,
            max_length,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;

    /// The suite's `choice-accept-length.write-upper-bound.4`, `.5`, `.11` and `.12` state a range,
    /// and a field of that one range, whose canonical text is 8,193 code points, which no format a
    /// caller makes reads, since none is made with a greater `max_length`, and a range's canonical
    /// text is never longer than the text it is read from. A format of the crate's own, of the
    /// text's own length, reads each here, and the format of the upper bound refuses its write for
    /// `max_length`, with the text's count, and appends nothing.
    #[test]
    fn a_range_and_a_field_past_the_upper_bound_are_refused_by_the_write() {
        let unbounded = AcceptFormat {
            min_length: 0,
            max_length: 8193,
        };
        let upper = AcceptFormat::builder().max_length(8192).build().unwrap();
        let refused = Err(AcceptParserError::Length {
            constraint: Constraint::MaxLength,
            count: 8193,
            bound: 8192,
        });
        for (text, weight) in [
            (alloc::format!("a/b;c={}", "d".repeat(8187)), 1000),
            (alloc::format!("a/b;c={};q=0.5", "d".repeat(8181)), 500),
        ] {
            assert_eq!(text.chars().count(), 8193);
            let range = unbounded.read_media_range(&text).unwrap();
            let accept = unbounded.read(&text).unwrap();
            assert_eq!((range.weight(), accept.ranges().len()), (weight, 1));
            let mut sink = String::from("<");
            assert_eq!(upper.write_media_range(&mut sink, &range), refused);
            assert_eq!(upper.write(&mut sink, &accept), refused);
            assert!(!upper.is_writable_media_range(&range));
            assert!(!upper.is_writable(&accept));
            assert_eq!(sink, "<");
            unbounded.write_media_range(&mut sink, &range).unwrap();
            unbounded.write(&mut sink, &accept).unwrap();
            assert_eq!(sink, alloc::format!("<{text}{text}"));
        }
    }
}
