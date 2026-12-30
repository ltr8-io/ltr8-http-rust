# ltr8-http — RFC 9110, RFC 6838 and RFC 6839 media types

A Rust library that reads a media type, the value of a `Content-Type` field, strictly, and an
`Accept` field and the field grammar of RFC 9110 section 5 they are made of.

`src/read.rs` judges a media type or a media range in one pass over its octets, `src/media_type.rs`
holds `MediaType` and its canonical text, `src/format.rs` the format, its options, its reads and
writes and the judging of a length, `src/field.rs` the field grammar and the list, `src/accept.rs`
`Accept`, `MediaRange` and `AcceptFormat`, `src/sink.rs` the sealed `Sink` a write appends to,
`src/error.rs` the refusals, and `src/lib.rs` the exports. `examples/measure.rs` measures time and
memory.

`README.md` is the account a consumer reads.

This repository is the Rust port of the ltr8-http project, one library in several languages,
managed from its hub, `../ltr8-http` ([ltr8-io/ltr8-http](https://github.com/ltr8-io/ltr8-http)).
The hub holds what every port shares:

- the issues, for every port: this repository takes none and keeps no list of outstanding work;
- `conformance/` — the suite that says the ports agree;
- `docs/surface.md` — each question's name in each language;
- `docs/differences.md` — the differences that are deliberate;
- `docs/releasing.md` — the rules every release keeps.

Five rules are the project's:

- **No port is the reference.** The RFCs are. Where two ports differ is settled by reading the RFC,
  and never by what another port answers. What the hub does not answer is asked there.
- **The value's type is the language's, where it has one.** Rust has no type for a media type, so
  `MediaType` is a struct of the library's. A text is anything that gives its bytes. The library
  judges every octet itself and never calls a host function that reads more than the RFCs do.
- **A read refuses with a typed error** that carries a stable reason and an index, or the option
  broken and its figures. They are the contract between ports; the message is this port's own. No
  read panics, and no write but `write_parts` of parts that are no parts of its text.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-http#N` and never close: an issue that names ports is closed at the hub, when
  its fix is released in every port it names. No issue is opened here, and no pull request is taken
  from outside the project (`CONTRIBUTING.md`): a change is made in every port at once.
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-references.sh    # the hub's suite, at its pinned commit
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
./scripts/test-lowest.sh    # the tests, on the oldest dependencies that Cargo.toml admits
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released. The
toolchains come from the `rustup` on the runner, and no action but the checkout is used. A
toolchain is named on the command line to run another than the default: `cargo +1.85 test`. The
test of `tests/limits.rs` that refuses a text of 1 GiB makes it of zero bytes, which no read
touches.

The suite is pinned by its commit in `scripts/fetch-references.sh`, and moving it is a change like
any other. **A suite that is not fetched fails the tests**, and is never skipped. `LTR8_HUB_HTTP`
names another checkout of the hub, so that the port is tested on a change to the suite before the
pin moves; a checkout at another commit than the pin, or changed from its commit, is a fault and
skips nothing.

The suite's reader is `tests/reader/`, the reader of case format version 3 that every Rust port
shares: its files are the same bytes in each, name no library, and are copied, never edited here
alone. `tests/hub/adapter.rs` is this port's adapter, the one file of the reader that names the
library, and `tests/hub/counts.rs` the figures of a run at the pin, which the run holds exactly;
`LTR8_WRITE_COUNTS=<file> cargo test --test hub` writes them after a change. The test `hub` has a
runner of its own, which runs every test or none: a filter, `--skip`, `--exact` and `--ignored` fail
the run. So `cargo test <filter>` fails, at the target `hub`, whatever the filter matches elsewhere;
a filter is given to one target, as `cargo test --lib <filter>` or `cargo test --test <name>
<filter>`, and `--shuffle` is taken. Its tests plant wrong answers in the port's answers, in the
README and, through the hub's own tool (`conformance/tools/ltr8cases.py plant`), in a copy of the
suite, and fail unless the reader fails; and each hold of the reader, turned off by its name, is
proved by a plant that passes only then (`each_hold_turned_off_lets_a_plant_pass`). The hub's tool
runs on the Python that `LTR8_HUB_TOOLS_PYTHON` names, or `python3`, which must be 3.13 or later; an
older one fails the tests that ask it. A copy is made under the temporary directory, which `TMPDIR`
names. The tests build at `opt-level = 1`, by `[profile.test]` in `Cargo.toml`, which changes no
build that a dependent of the crate makes; the test `hub` takes about 75 seconds on two threads.

**Time and memory are measured, and no test holds a clock.** `cargo build --release --example
measure`, then `measure <what> <octets>` under `/usr/bin/time -l` (macOS) or `-v` (Linux). The
README's figures are from it, and the dearest read is `short`. A refusal for the length is by the
width of the characters, `length-ascii` to `length-4`, and the dearest refusal is
`fault-4-no-slash`, a text of the limit's code points in characters of four octets. Run it again
before the README's figures are changed.

`Cargo.lock` is committed, so that a dependency's new version breaks no build here. A change moves
it. Those who use the library resolve their own.

## A change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. A commit to a branch waits for nothing. A pull request of code
is assessed by an agent that did not write it, and the hub's manager merges it.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases.
2. **A fix's test fails without the fix.** Undo the change in a copy, run the new test, watch it
   fail.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change.
5. **Each invariant below still names the test that holds it**, and each is broken once, in a copy,
   to see that test fail.
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-http#N`, where the hub has an issue, then the co-author line.
CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together; a patch is this port's own.

1. A pull request, the release change, sets `version` in `Cargo.toml` and `Cargo.lock` to the
   release, removes `publish = false` and the comment above `version`, and adds
   `homepage = "https://ltr8.io/http/rust/"`. It heads the changelog's `## Unreleased` section with
   the version and the day, `## <version> - <day>`, and gives the README its install line,
   `ltr8-http = "<MAJOR.MINOR>"`, in place of "Nothing is released yet". The hub pin in
   `scripts/fetch-references.sh` is already the hub commit tagged `vMAJOR.MINOR.0`.
2. CI is green for the release change's merge commit on `main`, matched by its SHA, and that
   commit, and no other, is tagged `v<version>`, on the owner's word.
3. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
4. From the tagged merge commit, the owner runs `cargo publish --locked` by hand with a token of
   their own. crates.io has no pending publisher, so the first version cannot be published by a
   workflow, and nothing but publishing takes the name. Where the day crates.io gives the version
   differs from the changelog's, a pull request corrects the changelog.
5. Trusted publishing and `release.yml`, on a pushed tag `v*`, follow for the second version, as
   `docs/port-setup.md` of ltr8-io-standards lists under Rust, Release.

## Conventions

- One runtime dependency, `ltr8-unicode-units` 1.0, of the family, which the family's rule allows,
  and `serde_json` the only dev-dependency, at 1.0.30, the oldest that is tested, as the units crate
  is at 1.0.0 (`scripts/test-lowest.sh`). `#![no_std]` with `alloc`, which the units crate needs
  too, since with its default `alloc` feature, which this crate keeps, it declares
  `extern crate alloc` (ltr8-io/ltr8-unicode-units#30), and no unsafe code in the
  library, which `src/lib.rs` forbids by a line a test requires
  (`the_library_forbids_unsafe_code_by_its_own_line`). `Cargo.toml` denies it elsewhere, and
  `tests/allocations.rs` alone allows it, for an allocator that counts.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  comment says what.
- A behaviour is pinned by a test that asserts results exactly: the whole answer, not that it
  contains or is shorter than.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart, in `CLAUDE.md`, `NOTICE` and the workflow too.
  `rustfmt` wraps no comment, so the length of one is checked by hand.
- Every public type has `Debug`, which `Cargo.toml`'s lint holds.
- No octet is judged by a function of the host that reads more than the RFC: not `is_alphanumeric`,
  not `to_lowercase`, not `char` methods. ASCII's own functions only.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite runs, but the 385 of `lone_surrogates`**, which the port declares
  it lacks: no `str` of Rust's holds a lone surrogate, and no octets do. The 471 of `octets` run,
  since a read takes bytes that are no UTF-8, and so do the 164 of `QUOTED_CHARACTER` but the 20
  that are of `lone_surrogates` too, since the writer refuses a value no quoted string holds. The
  cases run and skipped, and every question asked, are held exactly to `tests/hub/counts.rs`, and
  the README's table of capabilities to the cases each marks. The run asks the port nothing of 13
  cases, each by a stated cause, and lists both causes under `NOT HELD` (`the_suite_passes`): the 6
  that state an option below 0, which no `u64` holds, so no program can give it; and the 7 whose
  `value` has a canonical text longer than 8,192 code points, which no read makes, and a value of
  this library is made only by a read. Each case is asked of every entry point its shape requires,
  which `tests/hub/adapter.rs` states and `tests/hub/counts.rs` counts exactly: every read of a
  text, its octets and a range of each, every quiet read and check, every write into a `String` and
  a `Vec<u8>`, and the read back of what is written: of `media-type` by value, by parts and by text,
  of `media-range` by value, of `accept` by value and by text, of `accept-text` by text, of
  `token-or-quoted-string` and `accept-weight` by value. The parts of a media type are those of its
  canonical text, so a write by the parts of a text as a read hands it is held by
  `a_text_is_written_by_its_parts_where_a_read_hands_them`. An index the library answers, of the
  four runs and of `list-elements`, is a byte of the slice it is given, which the adapter counts
  again in code points; a range's is held as the whole text's. A read of a range is asked within the
  surroundings the hub's README names, and `accept-text` by every read of `accept` within the same.
  A wrong answer of each entry point, a figure of a refusal, a write, a question left unasked and
  each plant of the hub's tool are found (`tests/reader/hub_tests.rs`), and so is each hold of the
  reader turned off (`each_hold_turned_off_lets_a_plant_pass`). The public functions of each value
  type are stated in the adapter, asked or unasked, and held to the source both ways; the three left
  unasked, `MediaType::parameter`, `MediaRange::parameter` and `MediaRange::matches`, are held by
  `tests/value.rs` and `tests/accept.rs`. The refusal of `write_token_or_quoted_string` is the
  `FieldSyntaxError` the reads give, and the adapter states its `QUOTED_CHARACTER` as a writer's
  reason given with a syntax refusal (`writer_syntax`).
- **The length is judged first**: a text past a limit, or short of one, is refused for that
  whatever else is wrong (`the_length_is_refused_whatever_else_is_wrong` and the suite's
  `choice-length-limit`). It counts code points, each ill-formed subpart of UTF-8 one, by
  ltr8-unicode-units, which reads no more of the text than the answer needs: none of one of more
  than four times the limit in octets (`the_length_is_counted_in_code_points`, a unit test of
  `src/format.rs`, and `a_text_of_any_size_is_refused_for_its_size_alone`, a text of 1 GiB of
  zeros, which holds the verdict for a text of that size and not that no octet was read). A text of
  at most 8,192 code points is of at most 32,768 octets, but a parameter begins only after octets
  that the read has accepted, which are ASCII and one code point each, so none begins past 8,192
  and the 16-bit places hold
  (`a_length_counts_code_points_and_not_octets`).
- **The default maximum is 1,024 code points and the upper bound 8,192**, each read at its size and
  one more, through every read (`a_media_type_of_1024_octets_is_read_and_one_more_is_refused`,
  `the_upper_bound_is_read_and_one_more_is_refused`). A range of a larger text is held to its own
  length (`a_range_is_held_to_its_own_length`).
- **A text is counted as it is written**, whitespace and quoting with it, and a character, or an
  ill-formed subpart, as one (`a_length_counts_code_points_and_not_octets`, with a character of
  each width and a subpart of each length, at each limit and one either side, and
  `a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read`).
- **Options that are not allowed or admit nothing make no format**, with the message that says
  which, and options that admit something do (`options_that_admit_nothing_make_no_format`,
  `options_that_admit_something_make_a_format`). A setter called twice keeps the second, and an
  option given as its default makes `STANDARD` (`an_option_given_twice_keeps_the_second`). The
  accessors answer the options in force, so a format built again from them is equal to it
  (`a_format_built_again_from_its_accessors_is_equal_to_it`).
- **`refuse_parameters` changes what the grammar reads**: under `true` the first parameter is
  refused for `Reason::Parameter` at its first character, after the `;` and the spaces and tabs
  that follow it, before any fault of its own and after every fault before it, and an empty
  parameter is none
  (`refuse_parameters_admits_a_media_type_with_no_parameter_and_refuses_one_where_it_begins`, the
  suite's `options.parameter` and `options.syntax-first`, and
  `options_are_judged_as_a_second_reading_judges_them`). Under it no list of parameters is made
  (`a_judgement_under_refuse_parameters_makes_no_list`).
- **The options on the media type are judged in the order `types`, `suffixes`**, after the text is
  read, and a write judges the length of the canonical text first, then a parameter under
  `refuse_parameters`, refused for `Parameter` at the first parameter of that text, and then
  them, with the places of its type and subtype in the text it would have appended
  (`the_options_on_the_media_type_are_judged_in_their_order`,
  `a_write_is_judged_by_its_length_and_then_the_options_on_the_media_type`, the suite's
  cases of an option on the value, whose value the reader writes again under them (`tests/hub`), and
  `options_are_judged_as_a_second_reading_judges_them`).
  `types` and `suffixes` compare without ASCII case, and a suffix ends a subtype after a `+` alone
  (`types_and_suffixes_compare_without_case_and_suffixes_end_a_subtype_after_a_plus`). A list is a
  set, and a caller's list is as it was (`a_list_a_caller_holds_is_unchanged_by_a_format`).
- **The faults are met in the order of the contract**: the `/`, a media range, the type by length
  and then characters, the subtype the same, then each parameter wholly before the next, its value
  before its name is found to repeat, which is before whatever follows the value (the suite's
  `first-fault`, and
  `random_texts_are_read_as_the_second_reading_reads_them`,
  `texts_that_repeat_a_name_are_read_as_the_second_reading_reads_them`,
  `every_short_text_is_read_as_the_second_reading_reads_it`).
- **Every octet is judged alone, in every place**, against the RFCs' tables written out in full
  (`every_octet_is_judged_in_every_place_as_the_rfcs_judge_it`,
  `every_octet_after_a_token_value_is_judged`,
  `every_octet_in_a_quoted_string_and_after_a_backslash_is_judged`,
  `a_backslash_at_the_end_is_a_pair_that_is_no_pair`,
  `a_restricted_name_alone_is_judged_by_the_same_rows`).
- **No octet is decoded.** An octet beyond ASCII is refused where it stands, whatever follows, and a
  character at its first octet (`an_octet_beyond_ascii_is_refused_where_it_stands_whatever_follows`,
  `octets_that_are_no_utf8_are_refused_by_every_entry_point_where_they_stand`, and the suite's
  `no-utf8`). Every entry point is asked, alone and as a range of a larger text.
- **The length of a name counts code points, each maximal subpart of ill-formed octets one, and a
  name is empty where it holds no octet**
  (`a_character_of_every_kind_counts_one_in_the_length_of_a_name`,
  `bad_octets_alone_and_at_the_end_of_a_name_of_127_characters`,
  `names_about_the_limit_are_read_as_the_second_reading_reads_them`).
- **The parameters are in ascending order of their lower case names, no name twice**, and are found
  by name in any case (`the_parameters_are_ordered_by_their_lower_case`,
  `a_parameter_is_found_among_many`, `a_media_type_is_made_of_its_parts_in_lower_case`).
- **A repeated name is found by halving**, so that no name is compared with every other
  (`a_repeated_name_is_found_by_halving_and_not_by_a_walk_of_the_names`, a unit test of
  `src/read.rs` that counts comparisons).
- **Only the value of `charset` is folded** (`only_the_charset_value_is_folded`).
- **The suffix is the text after the last `+`, possibly empty**
  (`the_suffix_is_the_text_after_the_last_plus`).
- **The canonical text reads back as the same media type, is written the same, and is never longer
  than the text it came from**; a value is a token where it is one and a quoted string where it is
  not (`the_canonical_text_quotes_what_is_no_token`, the suite's `choice-canonical-text`, and
  `random_texts_are_read_as_the_second_reading_reads_them`).
- **Two media types are equal where their type, subtype and parameters are**, with one hash
  (`two_media_types_are_equal_where_their_parts_are`). `Display` pads as a `String` does
  (`a_media_type_pads_as_a_string_does_and_debug_shows_its_parts`).
- **Every read agrees with a second reading**, which knows no line of the library: a recogniser of
  the ABNF and a machine of states, over every short text and random ones with faults at once
  (`tests/second_reading.rs`, all six tests).
- **A refusal says what it says, and holds nothing of the text**: each message and each `Debug` is
  compared whole (`a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text`,
  `a_refusal_holds_nothing_of_the_text`, `a_refusal_of_an_option_names_the_option`,
  `no_path_of_a_refusal_shows_the_text`, which reaches each reason and constraint by every read and
  looks for no character, no code point's name and no octet written out, and for a cause,
  `a_build_refusal_says_why_and_a_format_shows_its_options`). A refusal of a length carries its
  count and bound, and one by another option its places (`a_refusal_of_a_length_carries_its_bound`).
- **`Reason`, `Constraint` and `MediaTypeParserError` are `#[non_exhaustive]`**, and so are the
  three variants of `MediaTypeParserError`, which a `compile_fail` doctest on the type holds: a
  program cannot make one. No test holds the attribute on the three enums. Clippy does, under `-D
  warnings`: the last arm of the matches on a `Reason` and a `Constraint` in `tests/hub/adapter.rs`,
  and the `_` arm of `the_errors_and_their_enums_may_gain_a_member` in `tests/surface.rs`, are
  `unreachable_patterns` errors where an enum is exhaustive. A member added to
  `MediaTypeParserError` has to be `Copy`, as the type is. `BuildError`'s field is private, held by
  a `compile_fail` doctest.
- **Every setter, `build`, the builder and the accessors are `const`**, so a `static` holds a
  format that uses every option, and `Default` is `STANDARD`
  (`a_format_and_a_builder_can_be_constants`). Every public type but the values is
  `Copy`, `Eq` and `Hash` (`every_public_type_but_the_values_is_copy_eq_and_hash`), and the
  media type, `Accept` and `MediaRange` are `Clone`, `Eq`, `Hash`, `Display` and `FromStr`
  (`a_media_type_is_a_value_of_a_type_of_its_own`).
- **A value is made by a read alone, and a format by its builder alone**: the fields of
  `MediaType`, `Accept`, `MediaRange` and the two formats are private, and no value has a default,
  which `compile_fail` doctests on the five types hold. The suite states six values whose
  canonical text is 8,193 code points, which no format a caller makes reads: unit tests read them
  by a format of the crate's own, of that length, and hold their writes refused for `max_length`
  (`a_media_type_past_the_upper_bound_is_refused_by_the_write` in `src/format.rs`,
  `a_range_and_a_field_past_the_upper_bound_are_refused_by_the_write` in `src/accept.rs`).
- **Every public type is `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe`**
  (`the_types_are_send_sync_unwind_safe_and_debug`), a refusal has no `source`
  (`a_refusal_is_one_error_with_no_source`), and a read gives the library's one error and does not
  wrap it (`a_read_gives_the_media_type_or_the_error_itself`).
- **The library has one dependency, `ltr8-unicode-units`, of the family and with none of its own**
  (`the_library_has_one_dependency_and_it_is_of_the_family`), and needs no standard library: CI
  builds for `thumbv7m-none-eabi`.
- **A judgement of a text makes two lists, given back, and nothing else, where the text has room
  for a parameter; a read that answers a value makes its two allocations beside them; nothing else
  allocates.** The two lists, of where the parameters stand and of their order, so that a repeated
  name is found by halving, are 12 bytes for each of k places, k the fewer of the `;` after the
  subtype's end and a quarter of the octets after it. They are made exactly where the length is
  admitted, a `/` is found, the type and the subtype are names, and after the subtype's end there
  are a `;` and at least four octets, whether a parameter stands there or not and whether the text
  is refused or not: `a/b;;;;` and `a/b;  ;` make them. The calls are `is_valid`, `read_str`,
  `try_read_str`, `read_value`, `try_read_value`, `try_read`, `read`, `write_str`, `write_parts`,
  `is_writable_str` and `is_writable_parts`. A write of a value and a check of one allocate
  nothing, but what the sink grows by. A text makes lists of at most 6,996 bytes at a `max_length`
  of 1,024 and 56,148 at 8,192. This is the library's exception to "a check allocates nothing",
  by the manager: no check with none, which would compare each name with every other or hold 4 KB
  on the stack at every call. The README's What a judgement of a text allocates and the rustdoc of
  `MediaTypeFormat` state it (`tests/allocations.rs`, a counting allocator:
  `a_judgement_of_a_text_allocates_nothing_but_the_two_lists_of_a_text_with_room_for_a_parameter`,
  `a_read_allocates_once_for_each_thing_it_keeps_and_never_grows_one`, and the ceiling of 56 KB,
  `a_refusal_of_the_most_octets_makes_lists_of_56_kb_at_most`).
- **Every read of a format agrees**: `read`, `read_str`, `read_value`, the three quiet forms and
  `is_valid`, of a `str`, a `String`, octets and a slice of a larger text, and the value function
  is called once and never for a refusal (`every_read_of_a_text_octets_and_a_slice_answers_alike`,
  `the_value_function_is_handed_the_parts_once`, and every read of every case in `tests/hub`).
- **What a format reads it writes, to an equal media type, but where a length judges the canonical
  spelling**, and a refused write appends nothing
  (`what_a_format_reads_it_writes_but_where_min_length_judges_the_spelling`,
  `a_write_is_held_to_the_bounds_and_a_refused_one_writes_nothing`, and `tests/hub`, which writes
  every accepted case into a `String` and a `Vec<u8>`, each with room and without). `read_str` and
  `write_str`, and `read_value` and `write_parts`, go both ways under every option
  (`the_text_as_given_is_written_where_it_is_read`,
  `a_text_is_written_by_its_parts_where_a_read_hands_them`, and `tests/hub`). A write of a
  slice answers as the read of that slice, its index from the slice's start, into a sink that keeps
  what it held, and each check answers as its write
  (`a_write_of_a_slice_answers_as_its_read_and_keeps_what_its_sink_held`). A write
  of a value allocates only what its sink grows by, and a check of one nothing; a write and a check
  of a text allocate as a judgement of one does, above
  (`a_write_allocates_only_what_the_sink_grows_by`,
  `the_text_as_given_a_refusal_and_a_check_allocate_nothing`).
- **The field grammar reads ASCII alone, and counts bytes**: a `tchar` and a field's whitespace are
  the RFC's sets and no host class's (`a_tchar_and_the_whitespace_of_a_field_are_ascii_alone`), a
  run's end and start count bytes past a character beyond ASCII
  (`the_ends_of_a_run_count_bytes`), after octets that are no UTF-8 as after a character beyond
  U+FFFF (`an_index_counts_bytes_after_a_character_beyond_the_bmp_and_octets_that_are_no_utf8`),
  each refusal of a quoted string and a field value is its first
  fault from the left (`a_quoted_string_is_refused_for_its_first_fault`,
  `a_field_value_is_the_text_itself_or_refused_for_its_first_fault`), a quoted string borrows where
  it holds no `quoted-pair`, a value written quoted reads back to it, and a refused write appends
  nothing (`a_value_is_written_as_a_token_or_quoted`,
  `a_value_no_quoted_string_holds_is_refused_and_nothing_is_written`). A media type's parameter
  values are spelled by the same code (`spell_token_or_quoted` in `src/field.rs`).
- **The list is split and not judged**, a `"` opening a quoted string wherever it stands and
  whitespace beside a comma the list's (`a_list_is_split_into_its_elements`, and
  `a_backslash_at_the_end_closes_no_quoted_string_of_a_list`, a unit test of `src/field.rs`).
- **A `q` is the weight wherever it stands, read by the `qvalue` grammar and held in thousandths**,
  a second refused as a repeated parameter and a quoted one at its quote
  (`a_weight_is_read_by_the_grammar_of_a_qvalue`,
  `each_refusal_names_its_reason_and_its_index_into_the_field`). The weight a field gives a media
  type is its most specific range's, then the first's, RFC 9110's Table 5 as erratum 7138 corrects
  it (`a_field_gives_a_media_type_the_weight_of_its_most_specific_range`).
- **An `Accept` is written in its canonical text, which may be longer than the text read**, and a
  write is held to that length (`a_field_is_written_in_its_canonical_text`,
  `a_write_is_held_to_the_length_and_a_refused_one_writes_nothing`, and every write of a case of
  `accept` in `tests/hub`). Every read of a slice answers as its check, and every write of it, of
  the field and of the range it reads to, as the read of the text the write would append, into a
  sink that keeps what it held
  (`a_write_of_a_slice_answers_as_its_read_and_keeps_what_its_sink_held` in `tests/accept.rs`).
  Its list of ranges is made once, at its size, at the first range read, and its checks allocate
  nothing
  (`a_read_of_accept_makes_its_list_once_and_its_checks_allocate_nothing`,
  `the_field_grammar_allocates_only_an_unescaped_quoted_string`), but the two lists of each range
  with room for a parameter, a weight among them, as a media type's judgement makes them, up to
  the first range refused, each given back before the next: 2,048 allocations at most for a field
  of 8,192 code points. The calls are `is_valid`, `read_str`, `try_read_str`, `write_str`,
  `is_writable_str`, `read`, `try_read`, `is_valid_media_range`, `read_media_range` and
  `try_read_media_range`; the README and the rustdoc of `AcceptFormat` state it
  (`a_judgement_of_a_field_or_a_range_allocates_nothing_but_the_two_lists_of_each_with_room`).
- **The refusals of `Accept` and of the field grammar hold nothing of the text**, each message and
  `Debug` compared whole (`a_refusal_of_accept_says_what_and_where_and_nothing_of_the_text`,
  `a_refusal_of_the_field_grammar_says_what_and_where_and_nothing_of_the_text`,
  `no_refusal_of_accept_or_of_the_field_grammar_shows_the_text`). `AcceptParserError`, its
  variants, `AcceptReason`, `FieldSyntaxError` and `FieldReason` are `#[non_exhaustive]`, which
  `compile_fail` doctests hold for the two errors, and `unreachable_patterns` under clippy for the
  `_` arm of `the_errors_of_accept_and_of_the_field_grammar_may_gain_a_member`.
- **A caller binds a read and a write of a format as values, and makes its own error at the call**
  (`tests/tie.rs`, `a_caller_makes_its_own_error_holding_its_own_text`). A format shared between
  threads answers as it does alone and does not change
  (`a_format_is_shared_between_threads_and_does_not_change`).
- **The suite's reader refuses what the contract says it must fail**: an option of a name,
  a reason where a format answers whether, and an unknown member of an answer
  (`a_case_of_a_name_with_an_option_or_a_reason_fails`, `an_unknown_member_of_an_answer_fails`).
