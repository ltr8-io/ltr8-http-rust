//! The grammar of a media type and of a media range: one pass over the octets of a text, in the
//! order the hub's contract judges them. No octet is decoded. Each is judged alone, and a character
//! that is more than one octet is refused at its first. The field grammar's rules, of a token, of
//! whitespace and of a quoted string, are `field`'s, which both read by.

use alloc::vec::Vec;

use ltr8_unicode_units::is_longer_than_code_points_bytes;

use crate::error::{AcceptReason, Reason};
use crate::field::{QuoteFault, is_token_octet, ows_end_from, quoted_end};

/// Why a media type or a media range is refused: the reasons of both, which each maps to its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    NoSlash,
    MediaRange,
    TypeLength,
    TypeCharacter,
    SubtypeLength,
    SubtypeCharacter,
    TrailingWhitespace,
    Separator,
    Parameter,
    ParameterName,
    UnclosedQuote,
    QuotedPair,
    QuotedCharacter,
    NoValue,
    DuplicateParameter,
    Weight,
}

impl Kind {
    /// The media type's reason, and its index where it has one: `NoSlash` has none.
    pub(crate) fn media_type(self, index: usize) -> (Reason, Option<usize>) {
        let reason = match self {
            Self::NoSlash => return (Reason::NoSlash, None),
            Self::MediaRange => Reason::MediaRange,
            Self::TypeLength => Reason::TypeLength,
            Self::TypeCharacter => Reason::TypeCharacter,
            Self::SubtypeLength => Reason::SubtypeLength,
            Self::SubtypeCharacter => Reason::SubtypeCharacter,
            Self::TrailingWhitespace => Reason::TrailingWhitespace,
            Self::Separator => Reason::Separator,
            Self::Parameter => Reason::Parameter,
            Self::ParameterName => Reason::ParameterName,
            Self::UnclosedQuote => Reason::UnclosedQuote,
            Self::QuotedPair => Reason::QuotedPair,
            Self::QuotedCharacter => Reason::QuotedCharacter,
            Self::NoValue => Reason::NoValue,
            // A media type has no weight: its `q` is a parameter like any other.
            Self::DuplicateParameter | Self::Weight => Reason::DuplicateParameter,
        };
        (reason, Some(index))
    }

    /// The media range's reason. A range has no `MediaRange`: its `*` is read.
    pub(crate) fn accept(self) -> AcceptReason {
        match self {
            Self::NoSlash => AcceptReason::NoSlash,
            Self::TypeLength => AcceptReason::TypeLength,
            Self::TypeCharacter | Self::MediaRange => AcceptReason::TypeCharacter,
            Self::SubtypeLength => AcceptReason::SubtypeLength,
            Self::SubtypeCharacter => AcceptReason::SubtypeCharacter,
            Self::TrailingWhitespace => AcceptReason::TrailingWhitespace,
            // A range is read under no option, so none is refused for a parameter.
            Self::Separator | Self::Parameter => AcceptReason::Separator,
            Self::ParameterName => AcceptReason::ParameterName,
            Self::UnclosedQuote => AcceptReason::UnclosedQuote,
            Self::QuotedPair => AcceptReason::QuotedPair,
            Self::QuotedCharacter => AcceptReason::QuotedCharacter,
            Self::NoValue => AcceptReason::NoValue,
            Self::DuplicateParameter => AcceptReason::DuplicateParameter,
            Self::Weight => AcceptReason::Weight,
        }
    }
}

/// A refusal: its kind, and its index, in bytes from the start of the text scanned.
pub(crate) type Fault = (Kind, usize);

/// The longest type or subtype, in characters, which RFC 6838 section 4.2 gives.
pub(crate) const NAME_MAX: usize = 127;

/// The weight of a range with no `q`, and the greatest: 1, in thousandths.
pub(crate) const ONE: u16 = 1000;

/// RFC 6838 section 4.2's `restricted-name-chars`, which the first character of a name is a
/// narrower set of.
const fn is_name_octet(octet: u8) -> bool {
    octet.is_ascii_alphanumeric()
        || matches!(
            octet,
            b'!' | b'#' | b'$' | b'&' | b'-' | b'^' | b'_' | b'.' | b'+'
        )
}

/// What a name is refused for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NameFault {
    Length,
    /// The octet's place in the name.
    Character(usize),
}

/// Whether the octets are RFC 6838 section 4.2's `restricted-name`. Every octet of one is ASCII,
/// so the length in characters is the length in octets.
pub(crate) const fn is_restricted_name(name: &[u8]) -> bool {
    if name.is_empty() || name.len() > NAME_MAX || !name[0].is_ascii_alphanumeric() {
        return false;
    }
    let mut at = 1;
    while at < name.len() {
        if !is_name_octet(name[at]) {
            return false;
        }
        at += 1;
    }
    true
}

/// Judges the octets as a `restricted-name`: the length first, then each octet from the left.
///
/// The name is empty where it holds no octet. The longest it may be counts code points, as
/// ltr8-unicode-units counts them: each well-formed character is one, and each maximal subpart of an
/// ill-formed sequence is one, whether or not the octets are UTF-8. A name of at most 127 octets
/// holds at most 127 code points, so only a longer one is counted. 127 letters and then 0xBF are
/// 128 code points, and 126 letters and 0xBF are 127 and refused for their last octet.
pub(crate) fn judge_name(name: &[u8]) -> Result<(), NameFault> {
    if name.is_empty()
        || (name.len() > NAME_MAX && is_longer_than_code_points_bytes(name, NAME_MAX))
    {
        return Err(NameFault::Length);
    }
    for (at, &octet) in name.iter().enumerate() {
        let allowed = if at == 0 {
            octet.is_ascii_alphanumeric()
        } else {
            is_name_octet(octet)
        };
        if !allowed {
            return Err(NameFault::Character(at));
        }
    }
    Ok(())
}

/// A parameter, as where its name and its value stand in the text. A position fits 16 bits: a text
/// is judged first to be of at most 8,192 code points, which are at most 32,768 octets.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Param {
    pub name: (u16, u16),
    /// The value without its quotes, where it was quoted.
    pub value: (u16, u16),
    /// Whether the value holds a `quoted-pair`, whose `\` is not part of the value.
    pub escaped: bool,
}

impl Param {
    pub fn name<'t>(&self, text: &'t [u8]) -> &'t [u8] {
        &text[usize::from(self.name.0)..usize::from(self.name.1)]
    }

    pub fn value<'t>(&self, text: &'t [u8]) -> &'t [u8] {
        &text[usize::from(self.value.0)..usize::from(self.value.1)]
    }
}

/// What a text that is a media type or a media range is made of, as places in it.
#[derive(Debug)]
pub(crate) struct Scanned {
    /// The `/`.
    pub slash: usize,
    /// Where the subtype ends: at a `;`, a space, a tab or the end of the text.
    pub subtype_end: usize,
    /// The parameters in the order of the text, none of them empty, and of a range none its weight.
    pub params: Vec<Param>,
    /// The places in `params` of the parameters in ascending order of their lower case names.
    pub order: Vec<u16>,
    /// A range's weight, in thousandths: 1,000 where it has no `q`, and of a media type always.
    pub weight: u16,
}

impl Scanned {
    pub fn type_<'t>(&self, text: &'t [u8]) -> &'t [u8] {
        &text[..self.slash]
    }

    pub fn subtype<'t>(&self, text: &'t [u8]) -> &'t [u8] {
        &text[self.slash + 1..self.subtype_end]
    }
}

/// Where a position is, as a `Param` holds it.
fn place(at: usize) -> u16 {
    debug_assert!(u16::try_from(at).is_ok());
    at as u16
}

/// Orders two names as their lower case is ordered, which is how a media type orders its
/// parameters.
pub(crate) fn lower_cmp(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    #[cfg(test)]
    tests::COMPARISONS.with(|count| count.set(count.get() + 1));
    a.iter()
        .map(u8::to_ascii_lowercase)
        .cmp(b.iter().map(u8::to_ascii_lowercase))
}

/// Reads the text as a media type. Its length the caller has judged to be at most 8,192 code
/// points, which are at most 32,768 octets, so every place fits 16 bits. The faults are found in
/// this order: the `/`, a media range, the type, the subtype, then the parameters from the left,
/// each one wholly before the next. Under `refuse_parameters` the first parameter is refused at its
/// first character, before any fault of its own.
pub(crate) fn scan(text: &[u8], refuse_parameters: bool) -> Result<Scanned, Fault> {
    assert!(
        text.len() <= usize::from(u16::MAX),
        "the length is judged before the text is read"
    );
    let slash = text
        .iter()
        .position(|&octet| octet == b'/')
        .ok_or((Kind::NoSlash, 0))?;
    let subtype_start = slash + 1;
    let subtype_end = subtype_end(text, subtype_start);
    if &text[..slash] == b"*" {
        return Err((Kind::MediaRange, 0));
    }
    if &text[subtype_start..subtype_end] == b"*" {
        return Err((Kind::MediaRange, subtype_start));
    }
    judge_type(text, slash)?;
    judge_subtype(text, slash, subtype_end)?;
    let (params, order, _) = parameters(text, subtype_end, false, refuse_parameters)?;
    Ok(Scanned {
        slash,
        subtype_end,
        params,
        order,
        weight: ONE,
    })
}

/// Reads the text as one media range and its weight, an element of `Accept` read alone, whose
/// length the caller has judged as `scan`'s. It is judged as a media type is, in the same order
/// and by the same code, but that a `*` is read where the range's grammar admits it, a `q` is the
/// weight and no parameter, and the weight's value is judged last, after every parameter.
pub(crate) fn scan_range(text: &[u8]) -> Result<Scanned, Fault> {
    assert!(
        text.len() <= usize::from(u16::MAX),
        "the length is judged before the text is read"
    );
    let slash = text
        .iter()
        .position(|&octet| octet == b'/')
        .ok_or((Kind::NoSlash, 0))?;
    let subtype_end = subtype_end(text, slash + 1);
    let any_subtype = &text[slash + 1..subtype_end] == b"*";
    // A `*` type stands only before a `*` subtype: `*/html` is no range, and its `*` is no type's
    // character.
    let any_type = any_subtype && &text[..slash] == b"*";
    if !any_type {
        judge_type(text, slash)?;
    }
    if !any_subtype {
        judge_subtype(text, slash, subtype_end)?;
    }
    let (params, order, weight) = parameters(text, subtype_end, true, false)?;
    let weight = match weight {
        None => ONE,
        Some((from, to)) => qvalue(&text[from..to]).map_err(|at| (Kind::Weight, from + at))?,
    };
    Ok(Scanned {
        slash,
        subtype_end,
        params,
        order,
        weight,
    })
}

/// Where the subtype that begins at `start` ends: the first `;`, space or tab, or the end.
fn subtype_end(text: &[u8], start: usize) -> usize {
    text[start..]
        .iter()
        .position(|&octet| matches!(octet, b';' | b' ' | b'\t'))
        .map_or(text.len(), |at| start + at)
}

fn judge_type(text: &[u8], slash: usize) -> Result<(), Fault> {
    match judge_name(&text[..slash]) {
        Ok(()) => Ok(()),
        Err(NameFault::Length) => Err((Kind::TypeLength, 0)),
        Err(NameFault::Character(at)) => Err((Kind::TypeCharacter, at)),
    }
}

fn judge_subtype(text: &[u8], slash: usize, subtype_end: usize) -> Result<(), Fault> {
    let start = slash + 1;
    match judge_name(&text[start..subtype_end]) {
        Ok(()) => Ok(()),
        Err(NameFault::Length) => Err((Kind::SubtypeLength, start)),
        Err(NameFault::Character(at)) => Err((Kind::SubtypeCharacter, start + at)),
    }
}

/// RFC 9110 section 12.4.2's `qvalue`, `( "0" [ "." 0*3DIGIT ] ) / ( "1" [ "." 0*3("0") ] )`, in
/// thousandths, read by its grammar and by no parser of a number; or the place in the value of the
/// first octet the grammar does not admit where it stands, the one past the third decimal digit
/// included. Three decimal places are all a `qvalue` has, so the thousandths hold each exactly.
pub(crate) fn qvalue(value: &[u8]) -> Result<u16, usize> {
    let ones = match value.first() {
        Some(b'0') => 0,
        Some(b'1') => ONE,
        _ => return Err(0),
    };
    match value.get(1) {
        None => return Ok(ones),
        Some(b'.') => {}
        Some(_) => return Err(1),
    }
    let greatest = if ones == ONE { b'0' } else { b'9' };
    let mut weight = ones;
    let mut place = 100;
    for (at, &digit) in value.iter().enumerate().skip(2) {
        if place == 0 || !(b'0'..=greatest).contains(&digit) {
            return Err(at);
        }
        weight += u16::from(digit - b'0') * place;
        place /= 10;
    }
    Ok(weight)
}

/// `*( OWS ";" OWS [ parameter ] )` from `at`, which is where the subtype ends, or under
/// `refuse` `*( OWS ";" OWS )`, whose first character of a parameter is refused. Of a range, a
/// parameter named `q` in any case is its weight: its value, quotes and all, is answered apart and
/// judged by the caller, and a second one is a repeated name.
#[allow(clippy::type_complexity)]
fn parameters(
    text: &[u8],
    mut at: usize,
    range: bool,
    refuse: bool,
) -> Result<(Vec<Param>, Vec<u16>, Option<(usize, usize)>), Fault> {
    // A parameter is at least four octets, `;a=b`, and begins at a `;`. So no text holds more than
    // either number, and the list is made once. Under `refuse` no parameter is kept, and a list of
    // no place allocates nothing.
    let semicolons = if refuse {
        0
    } else {
        text[at..].iter().filter(|&&octet| octet == b';').count()
    };
    let most = semicolons.min((text.len() - at) / 4);
    let mut params: Vec<Param> = Vec::with_capacity(most);
    // The names so far, in order, so that a name is found among them by halving and the order of
    // the value is made as the names are read.
    let mut order: Vec<u16> = Vec::with_capacity(most);
    let mut weight = None;
    loop {
        let before = at;
        at = ows_end_from(text, at);
        if at == text.len() {
            return if at > before {
                Err((Kind::TrailingWhitespace, before))
            } else {
                Ok((params, order, weight))
            };
        }
        if text[at] != b';' {
            return Err((Kind::Separator, at));
        }
        at = ows_end_from(text, at + 1);
        if at == text.len() {
            return Ok((params, order, weight));
        }
        if text[at] == b';' {
            continue;
        }
        if refuse {
            return Err((Kind::Parameter, at));
        }
        let name_start = at;
        while at < text.len() && is_token_octet(text[at]) {
            at += 1;
        }
        let name_end = at;
        if name_end == name_start || name_end == text.len() || text[name_end] != b'=' {
            return Err((Kind::ParameterName, name_end));
        }
        at += 1;
        if at == text.len() {
            return Err((Kind::NoValue, at));
        }
        let value_start = at;
        let (value, escaped) = if text[at] == b'"' {
            let (end, escaped) = quoted_end(text, at).map_err(|(fault, index)| {
                let kind = match fault {
                    QuoteFault::Unclosed => Kind::UnclosedQuote,
                    QuoteFault::Pair => Kind::QuotedPair,
                    QuoteFault::Character => Kind::QuotedCharacter,
                };
                (kind, index)
            })?;
            let value = (place(at + 1), place(end - 1));
            at = end;
            (value, escaped)
        } else {
            while at < text.len() && is_token_octet(text[at]) {
                at += 1;
            }
            if at == value_start {
                return Err((Kind::NoValue, at));
            }
            ((place(value_start), place(at)), false)
        };
        let name = &text[name_start..name_end];
        if range && name.eq_ignore_ascii_case(b"q") {
            if weight.is_some() {
                return Err((Kind::DuplicateParameter, name_start));
            }
            weight = Some((value_start, at));
            continue;
        }
        let found = order
            .binary_search_by(|&earlier| lower_cmp(params[usize::from(earlier)].name(text), name));
        let slot = match found {
            Ok(_) => return Err((Kind::DuplicateParameter, name_start)),
            Err(slot) => slot,
        };
        order.insert(slot, place(params.len()));
        params.push(Param {
            name: (place(name_start), place(name_end)),
            value,
            escaped,
        });
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use core::cell::Cell;
    use core::fmt::Write;

    use super::*;

    std::thread_local! {
        /// The names compared by this thread, which only a test counts.
        pub(super) static COMPARISONS: Cell<usize> = const { Cell::new(0) };
    }

    /// A name is found among those before it by halving, so a text of the most parameters there
    /// are compares each name with about as many names as the digits of the count of them, and
    /// no name with every other. A clock would pass a quadratic search on a quick machine.
    #[test]
    fn a_repeated_name_is_found_by_halving_and_not_by_a_walk_of_the_names() {
        let mut text = String::from("a/b");
        for n in 0..1300 {
            let letter = |k: usize| char::from(b'a' + (k % 26) as u8);
            write!(
                text,
                ";{}{}{}=v",
                letter(n / 676),
                letter(n / 26),
                letter(n)
            )
            .unwrap();
        }
        assert!(text.len() <= 8192);
        COMPARISONS.with(|count| count.set(0));
        let scanned = scan(text.as_bytes(), false).unwrap();
        assert_eq!(scanned.params.len(), 1300);
        let comparisons = COMPARISONS.with(Cell::get);
        // Each of 1,300 names is compared at most 11 times, and 1,300 times 11 is 14,300. A walk
        // would make 844,350.
        assert!(comparisons <= 14_300, "{comparisons}");
        assert!(comparisons >= 1_300, "{comparisons}");
        // The order is the names' own.
        let names: Vec<&[u8]> = scanned
            .order
            .iter()
            .map(|&at| scanned.params[usize::from(at)].name(text.as_bytes()))
            .collect();
        assert!(names.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
