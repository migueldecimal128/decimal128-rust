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

    println!("== decimal128-rust standalone (arm64, ns/op, _tte path) ==");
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
    // PROTOTYPE PT measurement: non-PT small divisor vs power-of-ten divisor (two encodings).
    println!("div CD   {:6.2}", nsop!(a34, d("98.76"), /)); // non-PT general small divisor
    println!("div PT   {:6.2}", nsop!(a34, d("1000"), /));  // power of ten, Cy=1000 (m=3 + strip)
    println!("div PT1  {:6.2}", nsop!(a34, d("1E3"), /));   // power of ten, Cy=1 (m=0, trivial)

    // ---- Part B: decimal128-rust vs rust_decimal (P-fin, both represent) ----
    // Small operands (<= ~9 digits, small scale): inside rust_decimal's range.
    let (px, py) = ("123456.789", "987654.321"); // add: SQ-like
    let (mx, my) = ("12345.678", "9876.54321"); //  mul: product ~16 digits
    let (dx, dy) = ("12345.678", "9876.54321"); //  div

    let d_add = nsop!(d(px), d(py), +);
    let r_add = nsop!(rd(px), rd(py), +);
    let d_mul = nsop!(d(mx), d(my), *);
    let r_mul = nsop!(rd(mx), rd(my), *);
    let d_div = nsop!(d(dx), d(dy), /);
    let r_div = nsop!(rd(dx), rd(dy), /);

    println!();
    println!("== decimal128-rust vs rust_decimal (P-fin, ns/op; ratio = rd/d128) ==");
    println!("op    d128    rust_decimal   ratio");
    println!(
        "add  {:6.2}      {:7.2}      {:.2}x",
        d_add,
        r_add,
        r_add / d_add
    );
    println!(
        "mul  {:6.2}      {:7.2}      {:.2}x",
        d_mul,
        r_mul,
        r_mul / d_mul
    );
    println!(
        "div  {:6.2}      {:7.2}      {:.2}x",
        d_div,
        r_div,
        r_div / d_div
    );
}
