//! What a read allocates, counted by an allocator of the test's own. The count is of the calling
//! thread, so no other test of the process is in it.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt::Write;

use ltr8_http::{AcceptFormat, MediaTypeFormat, field};

thread_local! {
    /// The allocations, reallocations and bytes asked for, of this thread.
    static COUNT: Cell<(usize, usize, usize)> = const { Cell::new((0, 0, 0)) };
}

struct Counting;

fn add(allocations: usize, reallocations: usize, bytes: usize) {
    // A thread that is being torn down has no count, and is not one of the test's.
    let _ = COUNT.try_with(|count| {
        let (a, r, b) = count.get();
        count.set((a + allocations, r + reallocations, b + bytes));
    });
}

// SAFETY: every call is the system allocator's, and the count is of a `Cell` of the thread.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(1, 0, layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        add(0, 1, new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        add(1, 0, layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The allocations, reallocations and bytes of a call.
fn counted<T>(call: impl FnOnce() -> T) -> (T, (usize, usize, usize)) {
    COUNT.with(|count| count.set((0, 0, 0)));
    let answer = call();
    (answer, COUNT.with(Cell::get))
}

/// A read makes its value in two allocations of the sizes that it keeps, and two lists beside them,
/// where the parameters stand and in what order, each once and given back. A text with no `;`
/// allocates the value's two alone, and a refusal allocates the two lists and nothing more.
#[test]
fn a_read_allocates_once_for_each_thing_it_keeps_and_never_grows_one() {
    // The value keeps `text` and `plain`, 9 octets. Ends: type, subtype.
    let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read("TEXT/Plain"));
    answer.unwrap();
    assert_eq!(count, (2, 0, 9 + 4));
    // `a/b;c=d;e="f\"g"`: the text holds `a`, `b`, `c`, `d`, `e`, `f"g`: 8 octets, and 6 ends.
    let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read("a/b;c=d;e=\"f\\\"g\""));
    let value = answer.unwrap();
    assert_eq!(value.to_string(), "a/b;c=d;e=\"f\\\"g\"");
    // The lists are made for as many parameters as the text could hold, and never grow.
    assert_eq!(count.1, 0, "{count:?}");
    assert_eq!(count.0, 4, "{count:?}");
    // Five parameters would grow a list that was not made for them, and so would nine.
    for text in [
        "a/b;a=1;b=2;c=3;d=4;e=5",
        "a/b;a=1;b=2;c=3;d=4;e=5;f=6;g=7;h=8;i=9",
    ] {
        let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read(text));
        assert_eq!(
            answer.unwrap().parameters().len(),
            text.matches(';').count()
        );
        assert_eq!((count.0, count.1), (4, 0), "{text}: {count:?}");
    }
    let ((), count) = counted(|| assert!(MediaTypeFormat::STANDARD.is_valid("a/b")));
    assert_eq!(count, (0, 0, 0));
    let ((), count) = counted(|| assert!(MediaTypeFormat::STANDARD.is_valid("a/b;c=d;e=f")));
    assert_eq!((count.0, count.1), (2, 0));
    // A refusal allocates the list and no more, and a text of no `;` nothing.
    let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read("a/b;c=d;c=e"));
    assert!(answer.is_err());
    assert_eq!((count.0, count.1), (2, 0));
    let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read("a/b c"));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
    // A text refused for its length allocates nothing, whatever its size.
    let text = vec![b';'; 100_000];
    let (answer, count) = counted(|| MediaTypeFormat::STANDARD.read(&text));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
    let format = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let many = format!("a/b{}", ";a=b".repeat(2));
    let (answer, count) = counted(|| format.read(&many));
    assert!(answer.is_err());
    assert_eq!((count.0, count.1), (2, 0));
}

/// The most parameters that a text of the largest size holds are read with a list made once.
#[test]
fn the_list_of_parameters_is_made_once_at_any_size() {
    let format = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let names: String = (0..800).fold(String::new(), |mut all, n| {
        write!(all, ";p{n:04}=v").unwrap();
        all
    });
    let text = format!("a/b{names}");
    assert!(text.len() <= 8192);
    let (answer, count) = counted(|| format.read(&text));
    let value = answer.unwrap();
    assert_eq!(value.parameters().len(), 800);
    // The place of each parameter is 10 octets and of each in order 2, for as many as there are
    // `;`. The value keeps `a`, `b` and each name and value, and two octets of an end for each.
    let lists = 800 * (10 + 2);
    let kept = 2 + 800 * (5 + 1);
    let ends = 2 * (2 + 2 * 800);
    assert_eq!(count.2, lists + kept + ends, "{count:?}");
    assert_eq!((count.0, count.1), (4, 0), "{count:?}");
}

#[test]
fn semicolons_alone_make_lists_of_a_quarter() {
    let format = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let text = format!("a/b{}", ";".repeat(8189));
    let (answer, count) = counted(|| format.read(&text));
    answer.unwrap();
    assert_eq!(count, (4, 0, 2047 * 12 + 2 + 4));
}

/// A text of 8,192 code points may be of 32,768 octets, and the lists are made for a quarter of its
/// octets or as many as it has `;`, the fewer. The most is a text of `;` and then characters of four
/// octets, where the two are alike: 4,679 `;` and 3,510 characters. The lists are 12 octets for
/// each, about 56 KB, and the text is refused at the first character beyond ASCII. A text of 8,192
/// octets made 24.5 KB at most.
#[test]
fn a_refusal_of_the_most_octets_makes_lists_of_56_kb_at_most() {
    let format = MediaTypeFormat::builder().max_length(8192).build().unwrap();
    let mut most = 0;
    for semicolons in [4000, 4600, 4678, 4679, 4700, 5000] {
        // The code points are 8,192 where they can be, and the rest of the text is of four octets.
        let characters = 8192 - 3 - semicolons;
        let text = format!(
            "a/b{}{}",
            ";".repeat(semicolons),
            "\u{1f600}".repeat(characters)
        );
        let (answer, count) = counted(|| format.read(&text));
        let error = answer.unwrap_err();
        assert_eq!(
            format!("{error:?}"),
            format!(
                "Syntax {{ reason: ParameterName, index: Some({}) }}",
                3 + semicolons
            )
        );
        assert_eq!((count.0, count.1), (2, 0), "{semicolons}: {count:?}");
        most = most.max(count.2);
    }
    assert_eq!(most, 4679 * 12);
    assert!(most < 57_000);
}

/// Of a text with no room for a parameter, the text as given, a quiet read that refuses and the
/// checks of a write allocate nothing, and a check of a value allocates nothing.
#[test]
fn the_text_as_given_a_refusal_and_a_check_allocate_nothing() {
    let standard = MediaTypeFormat::STANDARD;
    let (answer, count) = counted(|| standard.read_str("Text/HTML"));
    assert_eq!(answer, Ok("Text/HTML"));
    assert_eq!(count, (0, 0, 0));
    let (answer, count) =
        counted(|| standard.read_value("Text/HTML", |_, slash, end| (slash, end)));
    assert_eq!(answer, Ok((4, 9)));
    assert_eq!(count, (0, 0, 0));
    let (answer, count) = counted(|| standard.try_read("a/b c"));
    assert!(answer.is_none());
    assert_eq!(count, (0, 0, 0));
    let media_type = standard.read("text/html;charset=utf-8").unwrap();
    let short = MediaTypeFormat::builder().max_length(5).build().unwrap();
    let types = MediaTypeFormat::builder()
        .types(&["image"])
        .build()
        .unwrap();
    let ((), count) = counted(|| {
        assert!(standard.is_writable(&media_type));
        assert!(!short.is_writable(&media_type));
        assert!(!types.is_writable(&media_type));
        assert!(standard.is_writable_str("a/b"));
        assert!(standard.is_writable_parts("a/b", 1, 3));
        assert!(short.write(&mut String::new(), &media_type).is_err());
        assert!(types.write(&mut Vec::new(), &media_type).is_err());
    });
    assert_eq!(count, (0, 0, 0));
}

/// A write allocates only what the sink grows by, and nothing where the sink has room.
#[test]
fn a_write_allocates_only_what_the_sink_grows_by() {
    let standard = MediaTypeFormat::STANDARD;
    let media_type = standard
        .read("Text/HTML; Charset=\"UTF-8\"; q=\"a b\"")
        .unwrap();
    let mut text = String::with_capacity(64);
    let mut octets = Vec::with_capacity(64);
    let ((), count) = counted(|| {
        standard.write(&mut text, &media_type).unwrap();
        standard.write(&mut octets, &media_type).unwrap();
        standard.write_str(&mut text, "a/b").unwrap();
        standard.write_parts(&mut octets, "a/b", 1, 3).unwrap();
    });
    assert_eq!(count, (0, 0, 0));
    assert_eq!(text, "text/html;charset=utf-8;q=\"a b\"a/b");
    assert_eq!(octets, b"text/html;charset=utf-8;q=\"a b\"a/b");
    // An empty sink grows once, to the length of the canonical text.
    let mut empty = String::new();
    let ((), count) = counted(|| standard.write(&mut empty, &media_type).unwrap());
    assert_eq!(count, (1, 0, 31));
}

/// A read of `Accept` makes its list of ranges once, at its size, and each range the two
/// allocations of a media type's value; a range with a `;` makes the two lists of where its
/// parameters stand beside them, given back, and one with none makes no list. Its checks, a
/// refusal of the first range, its text as given and its writes into a sink with room allocate
/// nothing.
#[test]
fn a_read_of_accept_makes_its_list_once_and_its_checks_allocate_nothing() {
    let standard = AcceptFormat::STANDARD;
    let (accept, count) = counted(|| standard.read("Text/HTML, , */*;q=0.5, a/b"));
    let accept = accept.unwrap();
    assert_eq!(accept.ranges().len(), 3);
    assert_eq!((count.0, count.1), (1 + 3 * 2 + 2, 0));
    let many = "a/b,".repeat(100);
    let (field, count) = counted(|| standard.read(&many));
    assert_eq!(field.unwrap().ranges().len(), 100);
    assert_eq!((count.0, count.1), (1 + 100 * 2, 0));
    let ((), count) = counted(|| {
        assert!(standard.is_valid("text/html, */*"));
        assert!(standard.is_valid_media_range("text/html"));
        assert_eq!(standard.read_str("a/b, c/d"), Ok("a/b, c/d"));
        assert!(standard.try_read("a b, c/d").is_none());
        assert!(standard.try_read_media_range("a/b c").is_none());
        assert!(standard.read("a/b c").is_err());
        assert!(standard.is_writable(&accept));
        assert!(standard.is_writable_str("a/b"));
    });
    assert_eq!(count, (0, 0, 0));
    // A refusal after a range was read has made the list and that range, and gives them back.
    let (refused, count) = counted(|| standard.try_read("a/b, c"));
    assert!(refused.is_none());
    assert_eq!((count.0, count.1), (1 + 2, 0));
    let mut text = String::with_capacity(64);
    let mut octets = Vec::with_capacity(64);
    let ((), count) = counted(|| {
        standard.write(&mut text, &accept).unwrap();
        standard
            .write_media_range(&mut octets, &accept.ranges()[1])
            .unwrap();
        standard.write_str(&mut text, ", a/b").unwrap();
    });
    assert_eq!(count, (0, 0, 0));
    assert_eq!(text, "text/html, */*;q=0.5, a/b, a/b");
    assert_eq!(octets, b"*/*;q=0.5");
}

/// The field grammar's questions allocate nothing, but a quoted string that holds a `quoted-pair`,
/// whose text is made once.
#[test]
fn the_field_grammar_allocates_only_an_unescaped_quoted_string() {
    let ((), count) = counted(|| {
        assert!(field::is_token("max-age"));
        assert_eq!(field::token_end("ab c") + field::ows_start("a  "), 3);
        assert_eq!(field::list_elements("a, \"b,c\", , d").count(), 3);
        assert_eq!(field::read_quoted_string("\"a b\"").as_deref(), Ok("a b"));
        assert!(field::is_quoted_string("\"a\\\"b\""));
        assert!(field::read_quoted_string("\"a").is_err());
        assert_eq!(field::read_field_value("a b"), Ok("a b"));
        assert!(!field::is_field_value(" a"));
        assert!(field::is_writable_token_or_quoted_string("a b"));
    });
    assert_eq!(count, (0, 0, 0));
    let (read, count) = counted(|| field::read_quoted_string("\"a\\\"b\""));
    assert_eq!(read.as_deref(), Ok("a\"b"));
    assert_eq!((count.0, count.1), (1, 0));
    let mut sink = String::with_capacity(16);
    let ((), count) = counted(|| field::write_token_or_quoted_string(&mut sink, "a\"b").unwrap());
    assert_eq!(count, (0, 0, 0));
    assert_eq!(sink, "\"a\\\"b\"");
}

/// Every call that judges a text, of a text with no room for a parameter after its subtype's end,
/// a `;` and four octets, allocates nothing, and of one with room the two lists of where the
/// parameters stand and of their order, each once and given back, 12 bytes for each place, whether
/// a parameter stands there or not and whether the answer is true or false. A read that answers a
/// media type makes its two allocations beside them. A write and a check of a value allocate
/// nothing. A text of 1,024 code points makes lists of 6,996 bytes at most.
#[test]
fn a_judgement_of_a_text_allocates_nothing_but_the_two_lists_of_a_text_with_room_for_a_parameter() {
    let standard = MediaTypeFormat::STANDARD;
    let mut text_sink = String::with_capacity(64);
    let mut octet_sink = Vec::with_capacity(64);
    for (text, valid, bytes) in [
        ("a/b", true, 0),
        ("a/b c", false, 0),
        ("a/\u{1F600}", false, 0),
        ("a/b;c", false, 0),
        ("a b;c=d", false, 0),
        ("a/b;c=d", true, 12),
        ("a/b;;;;", true, 12),
        ("a/b;  ;", true, 12),
        ("a/b;c=d;e=f", true, 24),
        ("a/b;c=d;C=f", false, 24),
        ("a/b;c=d;e", false, 12),
    ] {
        let lists = if bytes == 0 { (0, 0, 0) } else { (2, 0, bytes) };
        let calls: [(&str, &dyn Fn() -> bool); 7] = [
            ("is_valid", &|| standard.is_valid(text)),
            ("read_str", &|| standard.read_str(text).is_ok()),
            ("try_read_str", &|| standard.try_read_str(text).is_some()),
            ("read_value", &|| {
                standard.read_value(text, |_, _, _| ()).is_ok()
            }),
            ("try_read_value", &|| {
                standard.try_read_value(text, |_, _, _| ()).is_some()
            }),
            ("is_writable_str", &|| standard.is_writable_str(text)),
            ("is_writable_parts", &|| {
                standard.is_writable_parts(text, 1, 3)
            }),
        ];
        for (name, call) in calls {
            let (answer, count) = counted(call);
            assert_eq!(answer, valid, "{name} {text:?}");
            assert_eq!(count, lists, "{name} {text:?}");
        }
        let (answer, count) = counted(|| standard.write_str(&mut text_sink, text));
        assert_eq!(
            (answer.is_ok(), count),
            (valid, lists),
            "write_str {text:?}"
        );
        let (answer, count) = counted(|| standard.write_str(&mut octet_sink, text));
        assert_eq!(
            (answer.is_ok(), count),
            (valid, lists),
            "write_str {text:?}"
        );
        if text.find('/') == Some(1) {
            // The text's own parts: the subtype ends at the first `;`, space or tab, or the end.
            let end = text[2..]
                .find([';', ' ', '\t'])
                .map_or(text.len(), |at| at + 2);
            let (answer, count) = counted(|| standard.write_parts(&mut octet_sink, text, 1, end));
            assert_eq!(
                (answer.is_ok(), count),
                (valid, lists),
                "write_parts {text:?}"
            );
        }
        let (answer, count) = counted(|| standard.try_read(text));
        if valid {
            let media_type = answer.unwrap();
            assert_eq!((count.0, count.1), (lists.0 + 2, 0), "try_read {text:?}");
            let ((), count) = counted(|| {
                assert!(standard.is_writable(&media_type));
                standard.write(&mut text_sink, &media_type).unwrap();
            });
            assert_eq!(count, (0, 0, 0), "{text:?}");
        } else {
            assert_eq!(count, lists, "try_read {text:?}");
            let (answer, count) = counted(|| standard.read(text));
            assert!(answer.is_err());
            assert_eq!(count, lists, "read {text:?}");
        }
        text_sink.clear();
        octet_sink.clear();
    }
    // The most of a text of 1,024 code points: 583 `;` and 438 characters of four octets.
    let mut most = 0;
    for semicolons in [500, 582, 583, 584, 700] {
        let text = format!(
            "a/b{}{}",
            ";".repeat(semicolons),
            "\u{1f600}".repeat(1024 - 3 - semicolons)
        );
        let ((), count) = counted(|| assert!(!standard.is_valid(&text)));
        assert_eq!((count.0, count.1), (2, 0));
        most = most.max(count.2);
    }
    assert_eq!(most, 6_996);
}

/// Under `refuse_parameters` no parameter is kept, so a judgement of a text makes no list, of a
/// text with room for a parameter or without, read or refused. A read that answers a media type
/// makes its two allocations alone, and a refused write of a value nothing.
#[test]
fn a_judgement_under_refuse_parameters_makes_no_list() {
    let refusing = MediaTypeFormat::builder()
        .refuse_parameters(true)
        .build()
        .unwrap();
    let mut sink = String::with_capacity(64);
    for (text, valid) in [
        ("a/b", true),
        ("a/b;;;;", true),
        ("a/b;  ;", true),
        ("a/b;c=d", false),
        ("a/b;;;;c=d;e=f", false),
        ("a/b;c=d;C=f", false),
    ] {
        let calls: [(&str, &dyn Fn() -> bool); 8] = [
            ("is_valid", &|| refusing.is_valid(text)),
            ("read_str", &|| refusing.read_str(text).is_ok()),
            ("try_read_str", &|| refusing.try_read_str(text).is_some()),
            ("read_value", &|| {
                refusing.read_value(text, |_, _, _| ()).is_ok()
            }),
            ("try_read_value", &|| {
                refusing.try_read_value(text, |_, _, _| ()).is_some()
            }),
            ("is_writable_str", &|| refusing.is_writable_str(text)),
            ("is_writable_parts", &|| {
                refusing.is_writable_parts(text, 1, 3)
            }),
            ("read", &|| refusing.read(text).is_ok()),
        ];
        for (name, call) in calls {
            let (answer, count) = counted(call);
            assert_eq!(answer, valid, "{name} {text:?}");
            if name != "read" || !valid {
                assert_eq!(count, (0, 0, 0), "{name} {text:?}");
            }
        }
        let (answer, count) = counted(|| refusing.write_str(&mut sink, text));
        assert_eq!((answer.is_ok(), count), (valid, (0, 0, 0)), "{text:?}");
        let (answer, count) = counted(|| refusing.try_read(text));
        assert_eq!(answer.is_some(), valid, "{text:?}");
        assert_eq!(count.0, if valid { 2 } else { 0 }, "{text:?}");
    }
    let media_type = MediaTypeFormat::STANDARD.read("a/b;c=d").unwrap();
    let (answer, count) = counted(|| refusing.write(&mut sink, &media_type));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
}

/// Every call of `AcceptFormat` that judges a text makes no error and no list of ranges, and of a
/// field with no element that has room for a parameter after its subtype's end, a `;` and four
/// octets, a weight among them, allocates nothing; each element with room, up to the first refused,
/// makes the two lists of where its parameters stand and of their order, once and given back, 12
/// bytes for each place, whether the answer is true or false. A write and a check of a value
/// allocate nothing. A field of 8,192 code points of the shortest such elements makes 2,048.
#[test]
fn a_judgement_of_a_field_or_a_range_allocates_nothing_but_the_two_lists_of_each_with_room() {
    let standard = AcceptFormat::STANDARD;
    let accept = standard.read("a/b;c=d, e/f").unwrap();
    let narrow = AcceptFormat::builder().max_length(5).build().unwrap();
    let mut text_sink = String::with_capacity(64);
    let mut octet_sink = Vec::with_capacity(64);
    for (text, valid, lists, bytes) in [
        ("a/b, c/d", true, 0, 0),
        ("a/b, c", false, 0, 0),
        ("a/b;c, d/e", false, 0, 0),
        ("a/b, c/d;q=1", true, 2, 12),
        ("a/b;;;;, e/f", true, 2, 12),
        ("a/b;c=d, e/f", true, 2, 12),
        ("a/b;c=d;C=e", false, 2, 24),
        ("a/b;c=d, e/f;g=h", true, 4, 24),
        ("a/b;c=d, e", false, 2, 12),
        ("a/b;c=d;C=e, f/g;h=i", false, 2, 24),
    ] {
        let lists = if lists == 0 {
            (0, 0, 0)
        } else {
            (lists, 0, bytes)
        };
        let calls: [(&str, &dyn Fn() -> bool); 4] = [
            ("is_valid", &|| standard.is_valid(text)),
            ("read_str", &|| standard.read_str(text).is_ok()),
            ("try_read_str", &|| standard.try_read_str(text).is_some()),
            ("is_writable_str", &|| standard.is_writable_str(text)),
        ];
        for (name, call) in calls {
            let (answer, count) = counted(call);
            assert_eq!(answer, valid, "{name} {text:?}");
            assert_eq!(count, lists, "{name} {text:?}");
        }
        let (answer, count) = counted(|| standard.write_str(&mut text_sink, text));
        assert_eq!(
            (answer.is_ok(), count),
            (valid, lists),
            "write_str {text:?}"
        );
        let (answer, count) = counted(|| standard.write_str(&mut octet_sink, text));
        assert_eq!(
            (answer.is_ok(), count),
            (valid, lists),
            "write_str {text:?}"
        );
        text_sink.clear();
        octet_sink.clear();
    }
    for (text, valid, bytes) in [
        ("a/b", true, 0),
        ("a/b;c", false, 0),
        ("a/b;c=d", true, 12),
        ("*/*;;;;", true, 12),
        ("a/b;c=d;C=e", false, 24),
    ] {
        let lists = if bytes == 0 { (0, 0, 0) } else { (2, 0, bytes) };
        let (answer, count) = counted(|| standard.is_valid_media_range(text));
        assert_eq!(
            (answer, count),
            (valid, lists),
            "is_valid_media_range {text:?}"
        );
        if !valid {
            let (answer, count) = counted(|| standard.try_read_media_range(text));
            assert_eq!((answer.is_some(), count), (false, lists), "{text:?}");
            let (answer, count) = counted(|| standard.read_media_range(text));
            assert_eq!((answer.is_ok(), count), (false, lists), "{text:?}");
        }
    }
    let ((), count) = counted(|| {
        assert!(standard.is_writable(&accept));
        assert!(!narrow.is_writable(&accept));
        assert!(standard.is_writable_media_range(&accept.ranges()[0]));
        assert!(!narrow.is_writable_media_range(&accept.ranges()[0]));
        standard.write(&mut text_sink, &accept).unwrap();
        standard
            .write_media_range(&mut octet_sink, &accept.ranges()[0])
            .unwrap();
    });
    assert_eq!(count, (0, 0, 0));
    // An element with room is at least `a/b;;;;`, seven octets, and a comma.
    let wide = AcceptFormat::builder().max_length(8192).build().unwrap();
    let field = ["a/b;;;;"; 1024].join(",");
    assert_eq!(field.len(), 8191);
    let (answer, count) = counted(|| wide.is_valid(&field));
    assert!(answer);
    assert_eq!(count, (2048, 0, 12_288));
}
