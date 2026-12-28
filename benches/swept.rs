// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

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
// timing, throughput (independent ops, no dependent chain), median over REPS.
//
// Run: cargo bench --bench swept   (release; consolidate into BenchmarkResults.md)

use std::hint::black_box;
use std::str::FromStr;
use std::time::Instant;

use decimal128::Decimal128;
use rust_decimal::Decimal;

// Sweep each 4096-pair band this many times so total ops ≈ 10M (matches the
// fixed-operand harness ITERS), enough to swamp timer resolution.
const PASSES: usize = 2442; // ceil(10_000_000 / 4096)
const REPS: usize = 15;

// Median of the per-rep ns samples. Odd rep count (15) ⇒ a true single central order
// statistic (even branch = mean of two, fallback). Median (not min) is the cross-port estimator: robust to the one-sided
// right tail of scheduler/interrupt contamination without reporting an unachievable
// best case, and matches Google Benchmark's median aggregate.
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = v.len() / 2;
    if v.len() % 2 == 1 {
        v[m]
    } else {
        (v[m - 1] + v[m]) / 2.0
    }
}

// The band set feasible under each magnitude profile (BenchmarkMatrix.md §2.1;
// see decimal128-resources/swept/README.md). P-gen = all 12; P-fin folds add/sub
// into the single realistic MIX stream and drops the >19-digit XP/XD; P-max keeps
// only the wide-path bands. Add/sub alignment bands are sign-split dataset pairs
// (AddSubSignSplitWorkOrder): <band>_ss (same-sign) / <band>_os (opposite-sign),
// identical magnitudes; each runs on BOTH add and sub so every cell is one path.
// MIX stays blended by design (workload realism).
fn profile_bands(profile: &str) -> &'static [&'static str] {
    match profile {
        "P-gen" => &[
            "SQ_ss", "SQ_os", "NQ_ss", "NQ_os", "MQ_ss", "MQ_os", "OQ_ss", "OQ_os", "FQ_ss",
            "FQ_os", "CP", "WP", "XP", "CD", "WD", "XD", "ET", "PT",
        ],
        "P-fin" => &["MIX", "CP", "WP", "CD", "WD", "ET", "PT"],
        "P-max" => &[
            "SQ_ss", "SQ_os", "OQ_ss", "OQ_os", "FQ_ss", "FQ_os", "XP", "XD",
        ],
        // FMA is regime-based (3-operand self+lhs*rhs), not a magnitude profile:
        // FN (near ⇒ Barrett) and FF (far ⇒ fits-128).
        "FMA" => &["FN", "FF"],
        _ => panic!("unknown SWEPT_PROFILE {profile:?} (expect P-gen|P-fin|P-max|FMA)"),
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

// Throughput ns/op of a binary op over the whole band, median over REPS. Each
// operand is black_boxed per iter and the result overwrites a sink observed after
// the loop, so nothing folds and there is no cross-iter dependency (throughput,
// not latency). The generic op monomorphizes and inlines in release.
fn sweep<F: Fn(Decimal128, Decimal128) -> Decimal128>(
    pairs: &[(Decimal128, Decimal128)],
    op: F,
) -> f64 {
    let n = pairs.len();
    let mut samples = Vec::with_capacity(REPS);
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
        samples.push(el / (PASSES as f64 * n as f64));
    }
    median(samples)
}

// rust_decimal peer (96-bit / ~28-digit, the idiom baseline — NOT a d128 peer):
// it can only represent a result that stays compact, i.e. **P-fin add/sub** (MIX,
// ≤19-digit operands, ≤~20-digit sum). Its mul products (≤38 digits) and every
// div / wide / P-max result overflow 28 digits, so those stay d128-only. Load a
// band into rust_decimal pairs; return None if ANY operand is unrepresentable
// (that band then has no peer column).
fn load_band_rd(profile: &str, band: &str) -> Option<Vec<(Decimal, Decimal)>> {
    let path = format!(
        "{}/resources/swept/{}/{}.txt",
        env!("CARGO_MANIFEST_DIR"),
        profile,
        band
    );
    let text = std::fs::read_to_string(&path).ok()?;
    let mut out = Vec::with_capacity(4096);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let x = Decimal::from_str(it.next()?).ok()?;
        let y = Decimal::from_str(it.next()?).ok()?;
        out.push((x, y));
    }
    Some(out)
}

// Same throughput method as `sweep`, over rust_decimal.
fn sweep_rd<F: Fn(Decimal, Decimal) -> Decimal>(pairs: &[(Decimal, Decimal)], op: F) -> f64 {
    let n = pairs.len();
    let mut samples = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let mut sink = pairs[0].0;
        for &(a, b) in pairs {
            sink = op(black_box(a), black_box(b));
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
        samples.push(el / (PASSES as f64 * n as f64));
    }
    median(samples)
}

// Load one FMA band file (3 space-separated canonical strings per line: self lhs
// rhs) into Decimal128 triples for `self + lhs*rhs`. Panics on a parse miss.
fn load_band3(profile: &str, band: &str) -> Vec<(Decimal128, Decimal128, Decimal128)> {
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
        let ss = it
            .next()
            .unwrap_or_else(|| panic!("{band}: missing self in {line:?}"));
        let sl = it
            .next()
            .unwrap_or_else(|| panic!("{band}: missing lhs in {line:?}"));
        let sr = it
            .next()
            .unwrap_or_else(|| panic!("{band}: missing rhs in {line:?}"));
        let s = Decimal128::parse(ss).unwrap_or_else(|| panic!("{band}: parse self {ss:?}"));
        let l = Decimal128::parse(sl).unwrap_or_else(|| panic!("{band}: parse lhs {sl:?}"));
        let r = Decimal128::parse(sr).unwrap_or_else(|| panic!("{band}: parse rhs {sr:?}"));
        out.push((s, l, r));
    }
    out
}

// Throughput ns/op of the ternary FMA over the whole band, median over REPS. Same
// anti-fold/anti-LICM structure as `sweep`.
fn sweep3<F: Fn(Decimal128, Decimal128, Decimal128) -> Decimal128>(
    triples: &[(Decimal128, Decimal128, Decimal128)],
    op: F,
) -> f64 {
    let n = triples.len();
    let mut samples = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let mut sink = triples[0].0;
        for &(s, l, r) in triples {
            sink = op(black_box(s), black_box(l), black_box(r));
        }
        black_box(&mut sink);
        let t = Instant::now();
        for _ in 0..PASSES {
            for &(s, l, r) in triples {
                sink = op(black_box(s), black_box(l), black_box(r));
            }
        }
        let el = t.elapsed().as_nanos() as f64;
        black_box(sink);
        samples.push(el / (PASSES as f64 * n as f64));
    }
    median(samples)
}

// Emit one store row. With SWEPT_JSONL set, print a `results.rust.jsonl`-shaped
// JSON line (the op-benchmark store ingests it directly); otherwise the readable
// human row. `cat` is the band; `mode` is the swept `thru` rung.
fn emit(jsonl: bool, run: &str, imp: &str, op: &str, cat: &str, profile: &str, ns: f64) {
    if jsonl {
        println!(
            "{{\"lang\":\"rust\",\"impl\":\"{imp}\",\"op\":\"{op}\",\"cat\":\"{cat}\",\
\"profile\":\"{profile}\",\"arch\":\"arm64\",\"mode\":\"thru\",\"ns\":{ns:.2},\"run\":\"{run}\"}}"
        );
    } else {
        println!("{op} {cat:<4} {imp:<13} {ns:6.2}");
    }
}

fn main() {
    let profile = std::env::var("SWEPT_PROFILE").unwrap_or_else(|_| "P-gen".to_string());
    let bands = profile_bands(&profile);
    let jsonl = std::env::var("SWEPT_JSONL").is_ok();
    let run = std::env::var("SWEPT_RUN").unwrap_or_else(|_| "Rrsw2".to_string());

    let add = |a: Decimal128, b: Decimal128| a + b;
    let sub = |a: Decimal128, b: Decimal128| a - b;
    let mul = |a: Decimal128, b: Decimal128| a * b;
    let div = |a: Decimal128, b: Decimal128| a / b;

    if !jsonl {
        println!(
            "== decimal128-rust swept (ns/op, _tte, 4096-avg {profile}; {} pairs/band; peer = rust_decimal where representable) ==",
            4096
        );
    }

    // Each band's category (BenchmarkMatrix.md) fixes which op(s) it feeds; the
    // alignment/MIX bands feed both add and sub off one load. The rust_decimal peer
    // (28-digit) runs on the SAME operands wherever every result stays representable
    // (checked pre-pass) — mostly P-fin's compact bands; elsewhere it is d128-only.
    for &band in bands {
        // FMA bands (FN/FF) are 3-operand (self lhs rhs); handle before load_band.
        if band == "FN" || band == "FF" {
            let t = load_band3(&profile, band);
            let ns = sweep3(&t, |s, l, r| s.mul_add(l, r));
            emit(jsonl, &run, "d128", "fma", band, &profile, ns);
            continue;
        }
        let d = load_band(&profile, band);
        let rd = load_band_rd(&profile, band);
        // Store cat = band file name minus the underscore ("SQ_ss" -> "SQss").
        let cat_owned = band.replace('_', "");
        let cat = cat_owned.as_str();
        let addsub_split = ["SQ", "NQ", "MQ", "OQ", "FQ"]
            .iter()
            .any(|b| band.starts_with(b) && band.len() > 2);
        match band {
            _ if band == "MIX" || addsub_split => {
                emit(jsonl, &run, "d128", "add", cat, &profile, sweep(&d, add));
                if let Some(p) = &rd {
                    emit(
                        jsonl,
                        &run,
                        "rust_decimal",
                        "add",
                        cat,
                        &profile,
                        sweep_rd(p, |a, b| a + b),
                    );
                }
                emit(jsonl, &run, "d128", "sub", cat, &profile, sweep(&d, sub));
                if let Some(p) = &rd {
                    emit(
                        jsonl,
                        &run,
                        "rust_decimal",
                        "sub",
                        cat,
                        &profile,
                        sweep_rd(p, |a, b| a - b),
                    );
                }
            }
            "CP" | "WP" | "XP" => {
                emit(jsonl, &run, "d128", "mul", cat, &profile, sweep(&d, mul));
                // peer only when every product stays inside rust_decimal's 28 digits
                if let Some(p) = &rd {
                    if p.iter().all(|&(a, b)| a.checked_mul(b).is_some()) {
                        emit(
                            jsonl,
                            &run,
                            "rust_decimal",
                            "mul",
                            cat,
                            &profile,
                            sweep_rd(p, |a, b| a * b),
                        );
                    }
                }
            }
            "CD" | "WD" | "XD" | "ET" | "PT" => {
                emit(jsonl, &run, "d128", "div", cat, &profile, sweep(&d, div));
                if let Some(p) = &rd {
                    if p.iter().all(|&(a, b)| a.checked_div(b).is_some()) {
                        emit(
                            jsonl,
                            &run,
                            "rust_decimal",
                            "div",
                            cat,
                            &profile,
                            sweep_rd(p, |a, b| a / b),
                        );
                    }
                }
            }
            _ => unreachable!("band {band} has no op category"),
        }
    }
}
