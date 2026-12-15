//! What a read allocates, counted by an allocator of the test's own. The count is of the calling
//! thread, so no other test of the process is in it.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::fmt::Write;

use ltr8_http::{MediaType, MediaTypeParser};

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
    let (answer, count) = counted(|| MediaType::parse("TEXT/Plain"));
    answer.unwrap();
    assert_eq!(count, (2, 0, 9 + 4));
    // `a/b;c=d;e="f\"g"`: the text holds `a`, `b`, `c`, `d`, `e`, `f"g`: 8 octets, and 6 ends.
    let (answer, count) = counted(|| MediaType::parse("a/b;c=d;e=\"f\\\"g\""));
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
        let (answer, count) = counted(|| MediaType::parse(text));
        assert_eq!(
            answer.unwrap().parameters().len(),
            text.matches(';').count()
        );
        assert_eq!((count.0, count.1), (4, 0), "{text}: {count:?}");
    }
    let ((), count) = counted(|| assert!(MediaType::is_valid("a/b")));
    assert_eq!(count, (0, 0, 0));
    let ((), count) = counted(|| assert!(MediaType::is_valid("a/b;c=d;e=f")));
    assert_eq!((count.0, count.1), (2, 0));
    // A refusal allocates the list and no more, and a text of no `;` nothing.
    let (answer, count) = counted(|| MediaType::parse("a/b;c=d;c=e"));
    assert!(answer.is_err());
    assert_eq!((count.0, count.1), (2, 0));
    let (answer, count) = counted(|| MediaType::parse("a/b c"));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
    // A text refused for its length allocates nothing, whatever its size.
    let text = vec![b';'; 100_000];
    let (answer, count) = counted(|| MediaType::parse(&text));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let many = format!("a/b{}", ";a=b".repeat(2));
    let (answer, count) = counted(|| parser.parse(&many));
    assert!(answer.is_err());
    assert_eq!((count.0, count.1), (2, 0));
}

/// The most parameters that a text of the largest size holds are read with a list made once.
#[test]
fn the_list_of_parameters_is_made_once_at_any_size() {
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let names: String = (0..800).fold(String::new(), |mut all, n| {
        write!(all, ";p{n:04}=v").unwrap();
        all
    });
    let text = format!("a/b{names}");
    assert!(text.len() <= 8192);
    let (answer, count) = counted(|| parser.parse(&text));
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
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let text = format!("a/b{}", ";".repeat(8189));
    let (answer, count) = counted(|| parser.parse(&text));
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
    let parser = MediaTypeParser::builder().max_length(8192).build().unwrap();
    let mut most = 0;
    for semicolons in [4000, 4600, 4678, 4679, 4700, 5000] {
        // The code points are 8,192 where they can be, and the rest of the text is of four octets.
        let characters = 8192 - 3 - semicolons;
        let text = format!(
            "a/b{}{}",
            ";".repeat(semicolons),
            "\u{1f600}".repeat(characters)
        );
        let (answer, count) = counted(|| parser.parse(&text));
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
