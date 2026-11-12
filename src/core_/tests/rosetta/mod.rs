// Rosetta conformance gate — the dectest + fptest corpora run against the
// implemented d128 op surface. Ports the dectest and fptest paths of the Swift
// Rosetta harness (DectestParser / FptestParser + the dispatch arms of
// RosettaDispatch + the plain/fptest paths of RosettaCompare + the
// RosettaDectestSkips entries). Corpora live under tests/resources/{dectest,
// fptest}. Intel / native corpora and their harness land in later waves.

mod case;
mod coverage;
mod dectest;
mod dispatch;
mod fptest;
mod intel;
mod native;
mod native_corpus;
mod wrapper;

#[test]
fn rosetta() {
    let out = dispatch::run_all();
    let attempted = out.passed + out.failed;
    println!(
        "rosetta (dectest+fptest+intel+native): {} passed, {} failed, {} skipped (of {} attempted)",
        out.passed, out.failed, out.skipped, attempted
    );
    if out.failed != 0 {
        let shown = out.failures.join("\n----\n");
        panic!(
            "{} vectors failed (showing up to {}):\n{shown}",
            out.failed,
            out.failures.len()
        );
    }
    // Guard against a silent no-op (wrong corpus path, empty parse). The
    // implemented op surface currently clears 87978 vectors (incl. the full
    // directed to_uint64 family and, since the D48 switch, the four D48 native
    // files); a regression that drops coverage trips the gate. 152,256 since
    // RosettaCoveragePartitionWorkOrder.md Phase 2 (Intel C99-named ops,
    // from_string, dectest class/canonical).
    assert!(out.passed >= 152_256, "too few vectors ran: {}", out.passed);
}

/// The public-API conformance gate (WrapperLayer.md §7): the dectest + fptest +
/// Intel corpora driven through the public `Decimal128` surface only.
#[test]
fn wrapper_rosetta() {
    let out = wrapper::run_all_wrapper();
    let attempted = out.passed + out.failed;
    println!(
        "wrapper rosetta (public API): {} passed, {} failed, {} skipped (of {} attempted)",
        out.passed, out.failed, out.skipped, attempted
    );
    for (reason, n) in &out.skip_reasons {
        println!("    skip {n}x  {reason}");
    }
    if out.failed != 0 {
        let shown = out.failures.join("\n----\n");
        panic!(
            "{} wrapper vectors failed (showing up to {}):\n{shown}",
            out.failed,
            out.failures.len()
        );
    }
    // Public-API Rosetta coverage floor; the directed to_uint64 family (driven
    // through `ctx.to_uint64[_signaling_inexact]`) lifts this to 53,947, and the
    // native toexp/toraw format lines to 54,334, and the D48 switch's four
    // native files to 83,131, and RosettaCoveragePartitionWorkOrder.md Phase 2
    // to 147,409.
    assert!(out.passed >= 147_409, "too few vectors ran: {}", out.passed);
}
