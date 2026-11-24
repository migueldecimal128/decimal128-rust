// Rosetta — the core runner (RosettaHarnessAlignmentWorkOrder.md). One test per
// source; each runs every file the shared data selects (files.index, or
// native.index minus native.exclude), prints the ROSETTA report lines, and
// checks every file's counts against resources/rosetta/expected.tsv. Green = no
// failures and every count exactly as expected.

use super::run;

#[test]
fn rosetta_core_dectest() {
    run::source(run::CORE, "dectest");
}

#[test]
fn rosetta_core_fptest() {
    run::source(run::CORE, "fptest");
}

#[test]
fn rosetta_core_intel() {
    run::source(run::CORE, "intel");
}

/// The Cairo vectors (8.9M cases): opt-in (CairoVectorsWorkOrder.md D-3). Rust
/// has no run-time conditional ignore, so the test is `#[ignore]`d (reported
/// ignored, never passed); run it with `ROSETTA_CAIRO=1 cargo test -- --ignored
/// rosetta_core_cairo`, as the CI cairo job does.
#[test]
#[ignore = "Cairo vectors: opt-in, ROSETTA_CAIRO=1 cargo test -- --ignored"]
fn rosetta_core_cairo() {
    run::source(run::CORE, "cairo");
}

/// The native files run are exactly expected.tsv's native rows.
#[test]
fn rosetta_core_native_selection() {
    run::native_selection(run::CORE);
}

/// Every native file (Rust's test harness has no parameterized tests, so one
/// test runs them all, each checked against its own row).
#[test]
fn rosetta_core_native() {
    run::native(run::CORE);
}
