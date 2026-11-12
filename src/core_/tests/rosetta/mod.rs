// Rosetta conformance gate (RosettaHarnessAlignmentWorkOrder.md): the dectest,
// fptest, Intel and native corpora, through the core (dispatch) and the public
// API (wrapper). What runs is the shared data in resources/rosetta (shared.rs);
// every file's counts must equal expected.tsv (report.rs).

mod case;
mod coverage;
mod dectest;
mod dispatch;
mod fptest;
mod intel;
mod native;
mod native_corpus;
mod report;
mod run;
mod shared;
mod wrapper;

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

#[test]
fn rosetta_core_native() {
    run::native(run::CORE);
}

/// The public-API conformance gate (WrapperLayer.md §7): the same files through
/// the public `Decimal128` surface only.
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

#[test]
fn rosetta_wrapper_native() {
    run::native(run::WRAPPER);
}
