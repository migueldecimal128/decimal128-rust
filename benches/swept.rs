// Cross-port SWEPT microbenchmark: decimal128-rust averaged over a 4096-input
// operand distribution per op/band (bare `thru`), the headline methodology
// (BenchmarkMatrix.md; www swept cross-port work order). Complements the
// fixed-operand best-case rows in `compare.rs`.
//
// Operands come from the shared string corpus decimal128-resources/swept/<profile>/
// (mounted at <crate>/resources), parsed ONCE outside the timed loop with the
// port's own conformant parser — the SAME strings every port sweeps, so the
// numbers run over byte-identical operands (and identical to what the C bench
// sweeps, since both draw from the same deterministic generators). A band is a
// relation between the two operands: SQ/NQ/OQ/FQ (and P-fin's MIX) feed add AND
// sub, CP/WP/XP feed mul, CD/WD/XD/ET/PT feed div.
//
// The magnitude profile (BenchmarkMatrix.md §2.1) is chosen by the SWEPT_PROFILE
// env var — P-gen (default, all 12 bands), P-fin (financial 64-bit: MIX + CP/WP +
// CD/WD/ET/PT), or P-max (wide-path stress: SQ/OQ/FQ + XP + XD). Each profile
// gates which bands are feasible, so the runner iterates only that profile's set.
//
// Operators map to the flag-free `_tte` rung (Add/Sub/Mul/Div impls) — invariant
// (c): time a comparable API rung for the d128-only number. Manual std::time
// timing, throughput (independent ops, no dependent chain), min over REPS.
//
// Run: cargo bench --bench swept   (release; consolidate into BenchmarkResults.md)

use std::hint::black_box;
use std::time::Instant;

use decimal128::Decimal128;

// Sweep each 4096-pair band this many times so total ops ≈ 10M (matches the
// fixed-operand harness ITERS), enough to swamp timer resolution.
const PASSES: usize = 2442; // ceil(10_000_000 / 4096)
const REPS: usize = 5;

// The band set feasible under each magnitude profile (BenchmarkMatrix.md §2.1;
// see decimal128-resources/swept/README.md). P-gen = all 12; P-fin folds add/sub
// into the single realistic MIX stream and drops the >19-digit XP/XD; P-max keeps
// only the wide-path bands.
fn profile_bands(profile: &str) -> &'static [&'static str] {
    match profile {
        "P-gen" => &[
            "SQ", "NQ", "OQ", "FQ", "CP", "WP", "XP", "CD", "WD", "XD", "ET", "PT",
        ],
        "P-fin" => &["MIX", "CP", "WP", "CD", "WD", "ET", "PT"],
        "P-max" => &["SQ", "OQ", "FQ", "XP", "XD"],
        _ => panic!("unknown SWEPT_PROFILE {profile:?} (expect P-gen|P-fin|P-max)"),
    }
}

// Load one band file: <crate>/resources/swept/<profile>/<band>.txt, parsing each
// line's two space-separated canonical strings into a Decimal128 pair. Panics on
// a parse miss so a format regression surfaces loudly.
fn load_band(profile: &str, band: &str) -> Vec<(Decimal128, Decimal128)> {
    let path = format!(
        "{}/resources/swept/{}/{}.txt",
        env!("CARGO_MANIFEST_DIR"),
        profile,
        band
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let mut out = Vec::with_capacity(4096);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let sx = it
            .next()
            .unwrap_or_else(|| panic!("{band}: missing x in {line:?}"));
        let sy = it
            .next()
            .unwrap_or_else(|| panic!("{band}: missing y in {line:?}"));
        let x = Decimal128::parse(sx).unwrap_or_else(|| panic!("{band}: parse x {sx:?}"));
        let y = Decimal128::parse(sy).unwrap_or_else(|| panic!("{band}: parse y {sy:?}"));
        out.push((x, y));
    }
    out
}

// Throughput ns/op of a binary op over the whole band, min over REPS. Each
// operand is black_boxed per iter and the result overwrites a sink observed after
// the loop, so nothing folds and there is no cross-iter dependency (throughput,
// not latency). The generic op monomorphizes and inlines in release.
fn sweep<F: Fn(Decimal128, Decimal128) -> Decimal128>(
    pairs: &[(Decimal128, Decimal128)],
    op: F,
) -> f64 {
    let n = pairs.len();
    let mut best = f64::MAX;
    for _ in 0..REPS {
        let mut sink = pairs[0].0;
        for &(a, b) in pairs {
            sink = op(black_box(a), black_box(b)); // warmup pass
        }
        black_box(&mut sink);
        let t = Instant::now();
        for _ in 0..PASSES {
            for &(a, b) in pairs {
                sink = op(black_box(a), black_box(b));
            }
        }
        let el = t.elapsed().as_nanos() as f64;
        black_box(sink);
        let v = el / (PASSES as f64 * n as f64);
        if v < best {
            best = v;
        }
    }
    best
}

fn main() {
    let profile = std::env::var("SWEPT_PROFILE").unwrap_or_else(|_| "P-gen".to_string());
    let bands = profile_bands(&profile);

    let add = |a: Decimal128, b: Decimal128| a + b;
    let sub = |a: Decimal128, b: Decimal128| a - b;
    let mul = |a: Decimal128, b: Decimal128| a * b;
    let div = |a: Decimal128, b: Decimal128| a / b;

    println!(
        "== decimal128-rust swept (ns/op, _tte, 4096-avg {profile}; {} pairs/band) ==",
        4096
    );

    // Each band's category (BenchmarkMatrix.md) fixes which op(s) it feeds; the
    // alignment/MIX bands feed both add and sub off one load.
    for &band in bands {
        let d = load_band(&profile, band);
        match band {
            "SQ" | "NQ" | "OQ" | "FQ" | "MIX" => {
                println!("add {band:<4} {:6.2}", sweep(&d, add));
                println!("sub {band:<4} {:6.2}", sweep(&d, sub));
            }
            "CP" | "WP" | "XP" => println!("mul {band:<4} {:6.2}", sweep(&d, mul)),
            "CD" | "WD" | "XD" | "ET" | "PT" => println!("div {band:<4} {:6.2}", sweep(&d, div)),
            _ => unreachable!("band {band} has no op category"),
        }
    }
}
