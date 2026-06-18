// Rosetta conformance gate — the dectest + fptest corpora run against the
// implemented d128 op surface. Ports the dectest and fptest paths of the Swift
// Rosetta harness (DectestParser / FptestParser + the dispatch arms of
// RosettaDispatch + the plain/fptest paths of RosettaCompare + the
// RosettaDectestSkips entries). Corpora live under tests/resources/{dectest,
// fptest}. Intel / native corpora and their harness land in later waves.

mod case;
mod dectest;
mod dispatch;
mod fptest;
mod intel;
mod native;

#[test]
fn rosetta() {
    let out = dispatch::run_all();
    let attempted = out.passed + out.failed;
    println!(
        "rosetta (dectest+fptest+intel+native): {} passed, {} failed, {} skipped, {} unimplemented (of {} attempted)",
        out.passed, out.failed, out.skipped, out.unimplemented, attempted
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
    // implemented op surface currently clears 52820 vectors; ratchet the floor
    // just under that so a regression that drops coverage trips the gate.
    assert!(out.passed >= 52820, "too few vectors ran: {}", out.passed);
}
