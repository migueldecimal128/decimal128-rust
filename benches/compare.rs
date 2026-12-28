// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Self-contained microbenchmark: decimal128-rust across the add/sub alignment
// bands (BenchmarkMatrix.md §3.1 — SQ/NQ/OQ/FQ) plus mul/div, and a head-to-head
// vs the `rust_decimal` crate on the P-fin cases it can represent.
//
// Manual std::time timing (no Criterion). Fixed representative operands per band
// (best-case, branch-predicted — like the Go harness), black_boxed each iter so
// nothing folds. Operators map to the flag-free `_tte` rung (public API).
//
// rust_decimal is the *idiom baseline*, NOT a decimal128 peer: 96-bit mantissa
// (~28 digits), scale 0-28, no Inf/NaN. So OQ/FQ and 34-digit operands are
// decimal128-only; the cross comparison uses small P-fin operands both represent.
//
// Run: cargo bench --bench compare   (release; consolidate into BenchmarkResults.md)

use core::str::FromStr;
use std::hint::black_box;
use std::time::Instant;

use decimal128::Decimal128;
use rust_decimal::Decimal;

const ITERS: u64 = 10_000_000;
const REPS: usize = 5;

fn d(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap_or_else(|| panic!("decimal128 parse failed: {s}"))
}
fn rd(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap_or_else(|e| panic!("rust_decimal parse failed: {s}: {e}"))
}

// Throughput ns/op of a binary operator on fixed Copy inputs; min over REPS.
macro_rules! nsop {
    ($a:expr, $b:expr, $op:tt) => {{
        let a = $a;
        let b = $b;
        let mut best = f64::MAX;
        for _ in 0..REPS {
            let mut acc = black_box(a) $op black_box(b); // warmup
            black_box(&mut acc);
            let t = Instant::now();
            for _ in 0..ITERS {
                acc = black_box(a) $op black_box(b);
            }
            let el = t.elapsed().as_nanos() as f64;
            black_box(acc);
            let v = el / ITERS as f64;
            if v < best {
                best = v;
            }
        }
        best
    }};
}

// Throughput ns/op of the ternary FMA (self + lhs*rhs) on fixed Copy inputs;
// min over REPS. Black-boxes the addend `s` each iter (matching how nsop!
// black-boxes one operand) so nothing folds.
macro_rules! nsfma {
    ($self:expr, $lhs:expr, $rhs:expr) => {{
        let s = $self;
        let l = $lhs;
        let r = $rhs;
        let mut best = f64::MAX;
        for _ in 0..REPS {
            let mut acc = black_box(s).mul_add(l, r); // warmup
            black_box(&mut acc);
            let t = Instant::now();
            for _ in 0..ITERS {
                acc = black_box(s).mul_add(l, r);
            }
            let el = t.elapsed().as_nanos() as f64;
            black_box(acc);
            let v = el / ITERS as f64;
            if v < best {
                best = v;
            }
        }
        best
    }};
}

fn main() {
    // ---- Part A: decimal128-rust across the bands (standalone) --------------
    // 34-digit operands for OQ/mul/div; small for SQ/NQ; far exps for FQ.
    let sqa = d("123456.789");
    let sqb = d("987654.321");
    let nqa = d("12345.678");
    let nqb = d("9876.54321");
    let oqa = d("1234567890123456789012345678901234"); // 34 digits, exp 0
    let oqb = d("9876543210987654321098765432109876E-4"); // 34 digits, exp -4
    let fqa = d("1.23456789E+30");
    let fqb = d("9.87654321E-30");
    let a34 = d("12345.67890123456789012345678901234");
    let b34 = d("98765.43210987654321098765432109876");

    println!("== decimal128-rust standalone (ns/op, _tte path) ==");
    println!("add SQ   {:6.2}", nsop!(sqa, sqb, +));
    println!("add NQ   {:6.2}", nsop!(nqa, nqb, +));
    println!("add OQ   {:6.2}", nsop!(oqa, oqb, +));
    println!("add FQ   {:6.2}", nsop!(fqa, fqb, +));
    println!("sub SQ   {:6.2}", nsop!(sqa, sqb, -));
    println!("sub NQ   {:6.2}", nsop!(nqa, nqb, -));
    println!("sub OQ   {:6.2}", nsop!(oqa, oqb, -));
    println!("sub FQ   {:6.2}", nsop!(fqa, fqb, -));
    println!("mul (34) {:6.2}", nsop!(a34, b34, *));
    println!("div (34) {:6.2}", nsop!(a34, b34, /));
    // PT measurement: non-PT small divisor vs power-of-ten divisor (two encodings).
    println!("div CD   {:6.2}", nsop!(a34, d("98.76"), /)); // non-PT general small divisor
    println!("div PT   {:6.2}", nsop!(a34, d("1000"), /)); // power of ten, Cy=1000 (m=3 + strip)
    println!("div PT1  {:6.2}", nsop!(a34, d("1E3"), /)); // power of ten, Cy=1 (m=0, trivial)

    // FMA (self + lhs*rhs, _tte rung): gen = wide Barrett q256res, wide = fits-128
    // fast path (large-exp addend), near = small align gap.
    println!("fma gen  {:6.2}", nsfma!(d("2.5"), a34, b34));
    println!("fma wide {:6.2}", nsfma!(d("1E20"), a34, b34));
    println!(
        "fma near {:6.2}",
        nsfma!(a34, d("12345.678"), d("9876.54321"))
    );

    // ---- Part B: decimal128-rust vs rust_decimal (P-fin compact, both represent) ----
    // rust_decimal (96-bit / ~28 digits / scale 0-28, no Inf/NaN) can only hold the
    // COMPACT financial regime, so this head-to-head covers SQ/NQ add+sub, CP multiply,
    // and compact divide (CD non-terminating + PT power-of-ten). OQ/FQ/WP/XP/WD/XD use
    // 34-digit or |exp|>28 operands rust_decimal cannot represent — decimal128-only (Part A).
    let sx = "123456.789"; // SQ-like (9 digits, scale 3)
    let sy = "987654.321";
    let nx = "12345.678"; // NQ-like (8 digits, scale 3); mul product ~16 digits
    let ny = "9876.54321";

    macro_rules! h2h {
        ($lbl:expr, $dv:expr, $rv:expr) => {{
            let dv = $dv;
            let rv = $rv;
            println!("{:8} {:7.2}      {:7.2}      {:.2}x", $lbl, dv, rv, rv / dv);
        }};
    }

    println!();
    println!("== decimal128-rust vs rust_decimal (P-fin compact, ns/op; ratio = rd/d128) ==");
    println!("op band   d128    rust_decimal   ratio");
    h2h!("add SQ", nsop!(d(sx), d(sy), +), nsop!(rd(sx), rd(sy), +));
    h2h!("sub SQ", nsop!(d(sx), d(sy), -), nsop!(rd(sx), rd(sy), -));
    h2h!("add NQ", nsop!(d(nx), d(ny), +), nsop!(rd(nx), rd(ny), +));
    h2h!("sub NQ", nsop!(d(nx), d(ny), -), nsop!(rd(nx), rd(ny), -));
    h2h!("mul CP", nsop!(d(nx), d(ny), *), nsop!(rd(nx), rd(ny), *));
    h2h!("div CD", nsop!(d(nx), d(ny), /), nsop!(rd(nx), rd(ny), /));
    h2h!(
        "div PT",
        nsop!(d(nx), d("1000"), /),
        nsop!(rd(nx), rd("1000"), /)
    );
}
