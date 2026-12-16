//! Measures reads at a size: `measure <what> <octets>`, where `what` is one of the names below. Run
//! it in release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for the peak memory.
//! Each text is of about `octets` bytes, which the parser is given as its limit, so 8,192 is the
//! greatest length of a media type.
//!
//! - `many`, `one`, `quoted`, `escaped`: a text read. Many is distinct parameters of three letters
//!   each, one is a single parameter whose value is the whole text, quoted is a quoted value of
//!   letters, escaped is a quoted value of `\"` over and over.
//! - `short`: the dearest text of its size for the search for a repeated name: every name of one
//!   character and as many of two as fit, in descending order, so that each name is put in front of
//!   all that stand before it. `fault-short`: the same, with a `/` at the last octet where a `;`
//!   belongs.
//! - `typical`: `text/html; charset=utf-8`, which is what most fields hold.
//! - `valid-many`: the same as many, asked whether and nothing more.
//! - `fault-quote`: the last of many parameters has a quoted value that is never closed, at the
//!   last octet; `fault-duplicate`: the last parameter repeats the first, so that each name is
//!   compared with those before it; `fault-separator`: a character where a `;` belongs, at the last
//!   octet; `fault-octet`: the last octet is one that no UTF-8 holds.
//! - `size-zero`: `octets` bytes of zero, more than the default limit, refused for their size
//!   alone. They are never touched.
//! - `length-ascii`, `length-2`, `length-3`, `length-4`: a text of `octets` code points and one more,
//!   of characters of one, two, three or four octets, refused for its length. A text of four-octet
//!   characters is of more than four times the limit in octets, so its octets settle the answer.
//! - `fault-4-no-slash`, `fault-3-no-slash`, `fault-4-quote`: a text of exactly `octets` code points
//!   of characters of four or three octets, which the count reads whole and the read then refuses
//!   for its form: no `/`, or a four-octet character in a quoted value.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use ltr8_http::{MediaType, MediaTypeParser, MediaTypeParserError};

/// The `n`th name: three lower-case letters, so that no two are one without regard to case.
fn name(n: usize) -> String {
    let letter = |k: usize| char::from(b'a' + (k % 26) as u8);
    [n / 676, n / 26, n].iter().map(|&k| letter(k)).collect()
}

/// Distinct parameters of three letters and a one-letter value, `;abc=v`, that fill `octets` as
/// far as they go.
fn many(octets: usize) -> String {
    let mut text = String::from("a/b");
    let mut n = 0;
    while text.len() + 6 <= octets {
        text.push_str(&format!(";{}=v", name(n)));
        n += 1;
    }
    text
}

/// Every name of one character, and as many of two as fill `octets`, in descending order, each
/// with a one-letter value. The characters are the lower-case ones that a name may hold, so no two
/// names are one without regard to case.
fn short(octets: usize) -> String {
    let alphabet: Vec<char> = "0123456789abcdefghijklmnopqrstuvwxyz!#$%&'*+-.^_`|~"
        .chars()
        .collect();
    let mut names: Vec<String> = alphabet.iter().map(char::to_string).collect();
    let mut two: Vec<String> = alphabet
        .iter()
        .flat_map(|a| alphabet.iter().map(move |b| format!("{a}{b}")))
        .collect();
    two.sort();
    two.reverse();
    let ones = 4 * names.len();
    let fit = (octets.saturating_sub(3 + ones)) / 5;
    names.extend(two.into_iter().take(fit));
    names.sort();
    names.reverse();
    let mut text = String::from("a/b");
    for name in names {
        text.push_str(&format!(";{name}=v"));
    }
    text
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, what, octets] = &args[..] else {
        panic!("measure <what> <octets>");
    };
    let octets: usize = octets.parse().expect("a number");
    // A refusal for size is asked of the default limit and a text of any size.
    let parser = if what == "size-zero" {
        MediaTypeParser::builder()
    } else {
        MediaTypeParser::builder().max_length(octets)
    }
    .build()
    .expect("a parser");
    let (answer, nanos, size) = match what.as_str() {
        "many" | "valid-many" => {
            let text = many(octets);
            if what.starts_with("valid") {
                run(
                    text.len(),
                    20,
                    || parser.is_valid(&text),
                    |a| format!("{a}"),
                )
            } else {
                run(text.len(), 20, || parser.parse(&text), shown)
            }
        }
        "short" | "fault-short" => {
            let mut text = short(if what == "short" { octets } else { octets - 1 });
            if what == "fault-short" {
                text.push('/');
                run(
                    text.len(),
                    20,
                    || parser.parse(&text),
                    |a| format!("{:?}", a.as_ref().expect_err("refused")),
                )
            } else {
                run(text.len(), 20, || parser.parse(&text), shown)
            }
        }
        "typical" => {
            let text = "text/html; charset=utf-8";
            run(text.len(), 2_000, || parser.parse(text), shown)
        }
        "one" => {
            let text = format!("a/b;c={}", "x".repeat(octets - 8));
            run(text.len(), 20, || parser.parse(&text), shown)
        }
        "quoted" => {
            let text = format!("a/b;c=\"{}\"", "x".repeat(octets - 9));
            run(text.len(), 20, || parser.parse(&text), shown)
        }
        "escaped" => {
            let text = format!("a/b;c=\"{}\"", "\\\"".repeat((octets - 9) / 2));
            run(text.len(), 20, || parser.parse(&text), shown)
        }
        "fault-quote" | "fault-duplicate" | "fault-separator" | "fault-octet" => {
            let mut text = many(octets - 6);
            match what.as_str() {
                "fault-quote" => text.push_str(";z=\""),
                "fault-duplicate" => text.push_str(";aaa=v"),
                "fault-separator" => text.push_str(";z=v/"),
                _ => text.push_str(";z=v"),
            }
            let mut text = text.into_bytes();
            if what == "fault-octet" {
                // The last octet is no UTF-8, where octets beyond ASCII are refused.
                text.push(0xFF);
            }
            run(
                text.len(),
                20,
                || parser.parse(&text),
                |a| format!("{:?}", a.as_ref().expect_err("refused")),
            )
        }
        "length-ascii" | "length-2" | "length-3" | "length-4" => {
            let unit = match what.as_str() {
                "length-ascii" => "a",
                "length-2" => "\u{e9}",
                "length-3" => "\u{20ac}",
                _ => "\u{1f600}",
            };
            let text = unit.repeat(octets + 1);
            run(
                text.len(),
                2_000,
                || parser.parse(&text),
                |a| format!("{:?}", a.as_ref().expect_err("refused")),
            )
        }
        "fault-4-no-slash" | "fault-3-no-slash" | "fault-4-quote" => {
            let text = match what.as_str() {
                "fault-4-no-slash" => "\u{1f600}".repeat(octets),
                "fault-3-no-slash" => "\u{20ac}".repeat(octets),
                _ => format!("a/b;x=\"{}", "\u{1f600}".repeat(octets - 7)),
            };
            run(
                text.len(),
                200,
                || parser.parse(&text),
                |a| format!("{:?}", a.as_ref().expect_err("refused")),
            )
        }
        "size-zero" => {
            let text = vec![0u8; octets];
            run(
                text.len(),
                2_000_000,
                || parser.parse(&text),
                |a| format!("{:?}", a.as_ref().expect_err("refused")),
            )
        }
        other => panic!("{other} is no measure"),
    };
    println!(
        "{what} {octets} octets, a text of {size} bytes: {answer}, {nanos:.1} ns, {:.3} ns a byte",
        nanos / size as f64
    );
}

fn shown(answer: &Result<MediaType, MediaTypeParserError>) -> String {
    match answer {
        Ok(media_type) => format!("{} parameters read", media_type.parameters().len()),
        Err(error) => format!("{error:?}"),
    }
}

/// The time of one call, the best of five runs of `turns` calls each. The answer is shown after
/// the clock has stopped, and is of the last call.
fn run<T>(
    size: usize,
    turns: u32,
    mut call: impl FnMut() -> T,
    show: impl Fn(&T) -> String,
) -> (String, f64, usize) {
    let mut best = f64::MAX;
    let mut last = None;
    for _ in 0..5 {
        // The last answer of the run before is dropped before this one starts, so that only one
        // answer is held when the memory is read.
        last = None;
        let start = Instant::now();
        for turn in 0..turns {
            let answer = black_box(call());
            if turn + 1 == turns {
                last = Some(answer);
            }
        }
        best = best.min(start.elapsed().as_nanos() as f64 / f64::from(turns));
    }
    (show(&last.expect("a call")), best, size)
}
