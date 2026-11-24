// Rosetta parity through the PUBLIC `Decimal128` API (the wrapper variant,
// WrapperLayer.md §7). Same corpora and files as the core runner (the shared
// data, minus this port's wrapper exclusions), but every case is driven through
// public methods and compared by rendered string + `DecimalFlags`. Green here
// means the wrapper faithfully transduces the validated core, with every file's
// counts exactly as resources/rosetta/expected.tsv says. A native file the
// wrapper can't run needs a `rust:wrapper` line in native.exclude, with its
// reason.

use super::run;

#[test]
fn rosetta_wrapper_dectest() {
    run::source(run::WRAPPER, "dectest");
}

#[test]
fn rosetta_wrapper_fptest() {
    run::source(run::WRAPPER, "fptest");
}

#[test]
fn rosetta_wrapper_intel() {
    run::source(run::WRAPPER, "intel");
}

/// The Cairo vectors (8.9M cases): opt-in (CairoVectorsWorkOrder.md D-3); see
/// rosetta_core_cairo.
#[test]
#[ignore = "Cairo vectors: opt-in, ROSETTA_CAIRO=1 cargo test -- --ignored"]
fn rosetta_wrapper_cairo() {
    run::source(run::WRAPPER, "cairo");
}

/// The native files run are exactly expected.tsv's native rows.
#[test]
fn rosetta_wrapper_native_selection() {
    run::native_selection(run::WRAPPER);
}

/// Every native file, each checked against its own row.
#[test]
fn rosetta_wrapper_native() {
    run::native(run::WRAPPER);
}
