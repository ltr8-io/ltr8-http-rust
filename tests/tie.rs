//! A caller that binds a field's type to one read and one write of a configured format, as a
//! schema's serializer does: the facets of a type make one format, and each type the field may be
//! is bound to a read of the shape `(&str) -> Result<V, E>` and a write of the shape
//! `(&mut String, &V) -> Result<(), E>`, found by the type and by no name. A caller's own type is
//! bound through the value function and the write of parts. It uses the public surface alone.

use ltr8_http::{
    Accept, AcceptFormat, AcceptParserError, AcceptReason, BuildError, MediaRange, MediaType,
    MediaTypeFormat, MediaTypeParserError,
};

/// The facets a schema gives a media type's type, as a serializer holds them.
#[derive(Clone, Copy)]
struct Facets {
    types: Option<&'static [&'static str]>,
    max_length: Option<u64>,
}

impl Facets {
    fn format(self) -> Result<MediaTypeFormat<'static>, BuildError> {
        let mut builder = MediaTypeFormat::builder();
        if let Some(types) = self.types {
            builder = builder.types(types);
        }
        if let Some(max) = self.max_length {
            builder = builder.max_length(max);
        }
        builder.build()
    }
}

/// A caller's error, made at the call from the library's and the text the caller gave.
#[derive(Debug, PartialEq)]
struct FieldError {
    text: Option<String>,
    error: MediaTypeParserError,
}

type Read<V> = Box<dyn Fn(&str) -> Result<V, FieldError>>;
type Write<V> = Box<dyn Fn(&mut String, &V) -> Result<(), FieldError>>;

/// A field's read and write of one type.
struct Binding<V> {
    read: Read<V>,
    write: Write<V>,
}

/// What a field's type is bound by: the one read and the one write of a format for that type.
trait Bound: Sized + 'static {
    fn bind(format: MediaTypeFormat<'static>) -> Binding<Self>;
}

impl Bound for MediaType {
    fn bind(format: MediaTypeFormat<'static>) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format.read(text).map_err(|error| FieldError {
                    text: Some(text.to_owned()),
                    error,
                })
            }),
            write: Box::new(move |sink, media_type| {
                format
                    .write(sink, media_type)
                    .map_err(|error| FieldError { text: None, error })
            }),
        }
    }
}

impl Bound for String {
    fn bind(format: MediaTypeFormat<'static>) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_str(text)
                    .map(str::to_owned)
                    .map_err(|error| FieldError {
                        text: Some(text.to_owned()),
                        error,
                    })
            }),
            write: Box::new(move |sink, text| {
                format.write_str(sink, text).map_err(|error| FieldError {
                    text: Some(text.clone()),
                    error,
                })
            }),
        }
    }
}

/// A caller's own type: the text as given, with where its type and subtype end.
#[derive(Debug, Clone, PartialEq)]
struct Spelled {
    text: String,
    slash: usize,
    subtype_end: usize,
}

impl Spelled {
    fn type_(&self) -> &str {
        &self.text[..self.slash]
    }
}

impl Bound for Spelled {
    fn bind(format: MediaTypeFormat<'static>) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_value(text, |given, slash, subtype_end| Spelled {
                        text: given.to_owned(),
                        slash,
                        subtype_end,
                    })
                    .map_err(|error| FieldError {
                        text: Some(text.to_owned()),
                        error,
                    })
            }),
            write: Box::new(move |sink, spelled| {
                format
                    .write_parts(sink, &spelled.text, spelled.slash, spelled.subtype_end)
                    .map_err(|error| FieldError {
                        text: Some(spelled.text.clone()),
                        error,
                    })
            }),
        }
    }
}

fn round_trip<V: Bound + PartialEq + core::fmt::Debug>(facets: Facets, text: &str, value: &V) {
    let binding = V::bind(facets.format().unwrap());
    assert_eq!((binding.read)(text).as_ref(), Ok(value));
    let mut written = String::new();
    (binding.write)(&mut written, value).unwrap();
    assert_eq!((binding.read)(&written).as_ref(), Ok(value), "{written}");
}

#[test]
fn each_type_is_bound_to_one_read_and_one_write_of_a_format() {
    let texts = Facets {
        types: Some(&["text", "image"]),
        max_length: Some(64),
    };
    let any = Facets {
        types: None,
        max_length: None,
    };
    let given = "Text/HTML ; charset=\"UTF-8\"";
    let media_type = MediaTypeFormat::STANDARD.read(given).unwrap();
    let spelled = Spelled {
        text: given.to_owned(),
        slash: 4,
        subtype_end: 9,
    };
    round_trip(texts, given, &media_type);
    round_trip(texts, given, &String::from(given));
    round_trip(texts, given, &spelled);
    assert_eq!(spelled.type_(), "Text");
    round_trip(
        any,
        "a/b+json",
        &MediaTypeFormat::STANDARD.read("A/B+JSON").unwrap(),
    );
    round_trip(any, "a/b+json", &String::from("a/b+json"));
}

#[test]
fn a_bound_read_answers_the_callers_error_holding_its_text() {
    let binding = Spelled::bind(
        Facets {
            types: Some(&["image"]),
            max_length: Some(12),
        }
        .format()
        .unwrap(),
    );
    let refused = (binding.read)("text/plain").unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("text/plain"));
    assert!(matches!(
        refused.error,
        MediaTypeParserError::Constraint {
            slash: 4,
            subtype_end: 10,
            ..
        }
    ));
    let refused = (binding.read)("image/svg+xml;a=b").unwrap_err();
    assert!(matches!(
        refused.error,
        MediaTypeParserError::Length {
            count: 17,
            bound: 12,
            ..
        }
    ));
    let mut sink = String::new();
    let too_long = Spelled {
        text: "image/svg+xml".to_owned(),
        slash: 5,
        subtype_end: 13,
    };
    let refused = (binding.write)(&mut sink, &too_long).unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("image/svg+xml"));
    assert!(sink.is_empty());
    let binding = MediaType::bind(
        Facets {
            types: Some(&["image"]),
            max_length: None,
        }
        .format()
        .unwrap(),
    );
    let refused = (binding.write)(&mut sink, &"text/plain".parse().unwrap()).unwrap_err();
    assert_eq!(refused.text, None);
    assert!(sink.is_empty());
}

/// A caller's error of `Accept`, made at the call as `FieldError` is of a media type.
#[derive(Debug, PartialEq)]
struct AcceptError {
    text: Option<String>,
    error: AcceptParserError,
}

type ReadAccept<V> = Box<dyn Fn(&str) -> Result<V, AcceptError>>;
type WriteAccept<V> = Box<dyn Fn(&mut String, &V) -> Result<(), AcceptError>>;

/// The one read and the one write of an `AcceptFormat` for each type it answers: the field, a
/// range alone, and the text as given.
trait BoundAccept: Sized + 'static {
    fn bind(format: AcceptFormat) -> (ReadAccept<Self>, WriteAccept<Self>);
}

fn mine(text: Option<&str>) -> impl Fn(AcceptParserError) -> AcceptError + '_ {
    move |error| AcceptError {
        text: text.map(str::to_owned),
        error,
    }
}

impl BoundAccept for Accept {
    fn bind(format: AcceptFormat) -> (ReadAccept<Self>, WriteAccept<Self>) {
        (
            Box::new(move |text| format.read(text).map_err(mine(Some(text)))),
            Box::new(move |sink, accept| format.write(sink, accept).map_err(mine(None))),
        )
    }
}

impl BoundAccept for MediaRange {
    fn bind(format: AcceptFormat) -> (ReadAccept<Self>, WriteAccept<Self>) {
        (
            Box::new(move |text| format.read_media_range(text).map_err(mine(Some(text)))),
            Box::new(move |sink, range| format.write_media_range(sink, range).map_err(mine(None))),
        )
    }
}

impl BoundAccept for String {
    fn bind(format: AcceptFormat) -> (ReadAccept<Self>, WriteAccept<Self>) {
        (
            Box::new(move |text| {
                format
                    .read_str(text)
                    .map(str::to_owned)
                    .map_err(mine(Some(text)))
            }),
            Box::new(move |sink, text| format.write_str(sink, text).map_err(mine(Some(text)))),
        )
    }
}

fn round_trip_accept<V: BoundAccept + PartialEq + core::fmt::Debug>(
    format: AcceptFormat,
    text: &str,
    value: &V,
) {
    let (read, write) = V::bind(format);
    assert_eq!(read(text).as_ref(), Ok(value));
    let mut written = String::new();
    write(&mut written, value).unwrap();
    assert_eq!(read(&written).as_ref(), Ok(value), "{written}");
}

#[test]
fn each_type_of_accept_is_bound_to_one_read_and_one_write_of_a_format() {
    let format = AcceptFormat::builder().max_length(64).build().unwrap();
    let given = "text/html;q=0.9, */*;q=0.1";
    round_trip_accept(format, given, &AcceptFormat::STANDARD.read(given).unwrap());
    round_trip_accept(format, given, &String::from(given));
    round_trip_accept(
        format,
        "Text/*;Q=0.50",
        &AcceptFormat::STANDARD
            .read_media_range("text/*;q=0.5")
            .unwrap(),
    );
    let (read, _) = Accept::bind(format);
    let refused = read("text/html;q=2").unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("text/html;q=2"));
    assert!(matches!(
        refused.error,
        AcceptParserError::Syntax {
            reason: AcceptReason::Weight,
            index: 12,
            ..
        }
    ));
}
