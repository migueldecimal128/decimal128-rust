// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Transcendental microbenchmark (D48RustWorkOrder.md R-12; Swift
// Decimal128Transc, C benchmark/transc): exp, exp10, log, log10, pow, pown n > 0,
// pown n < 0, compound (CompoundD48OnePlusXWorkOrder.md) and logp1 / log2p1 / log10p1 /
// expm1 / exp10m1 (LogP1ExpM1WorkOrder.md), each over its 64-input pool from the
// transcendental benchmark pools (resources/d48/bench_pool.txt, named for the D48 work
// that created them), ties-to-even (the flag-free `_tte`
// rung through the wrapper). Same pools and method as Swift, C and zig
// bench/transcendental.zig, so the ns/op line up across ports: each rep cycles
// the whole pool (realistic branch history), the rep count is calibrated to
// ~30 ms, and the headline is the minimum of 7 reps.
//
// The op-benchmark suite doesn't cover the §9.2 functions (BenchmarkMatrix.md),
// so this is where their cost is measured.
//
// Run: cargo bench --bench transc

use std::hint::black_box;
use std::time::Instant;

use decimal128::Decimal128;

const REPS: usize = 7;
const POOL_SIZE: usize = 64;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Exp,
    Exp10,
    Log,
    Log10,
    Pow,
    PownPos,
    PownNeg,
    Compound,
    Logp1,
    Log2p1,
    Log10p1,
    Expm1,
    Exp10m1,
}

const OPS: [(Op, &str); 13] = [
    (Op::Exp, "exp"),
    (Op::Exp10, "exp10"),
    (Op::Log, "log"),
    (Op::Log10, "log10"),
    (Op::Pow, "pow"),
    (Op::PownPos, "pown_pos"),
    (Op::PownNeg, "pown_neg"),
    (Op::Compound, "compound"),
    (Op::Logp1, "logp1"),
    (Op::Log2p1, "log2p1"),
    (Op::Log10p1, "log10p1"),
    (Op::Expm1, "expm1"),
    (Op::Exp10m1, "exp10m1"),
];

#[derive(Clone, Copy)]
struct Arg {
    x: Decimal128,
    y: Decimal128,
    n: i64,
}

fn parse(s: &str, line: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap_or_else(|| panic!("bad operand: {line}"))
}

/// The pool for one op: its `op x [y|n]` lines in file order.
fn load_pool(op: Op, name: &str, text: &str) -> Vec<Arg> {
    let mut pool = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split(' ').collect();
        if f[0] != name {
            continue;
        }
        let x = parse(f[1], line);
        let mut y = x;
        let mut n = 0;
        if f.len() > 2 {
            if op == Op::Pow {
                y = parse(f[2], line);
            } else {
                n = f[2]
                    .parse::<i64>()
                    .unwrap_or_else(|_| panic!("bad n: {line}"));
            }
        }
        pool.push(Arg { x, y, n });
    }
    assert!(
        pool.len() == POOL_SIZE,
        "{name}: {} inputs, want {POOL_SIZE}",
        pool.len()
    );
    pool
}

#[inline(always)]
fn apply(op: Op, a: Arg) -> Decimal128 {
    match op {
        Op::Exp => a.x.exp(),
        Op::Exp10 => a.x.exp10(),
        Op::Log => a.x.log(),
        Op::Log10 => a.x.log10(),
        Op::Pow => a.x.pow(a.y),
        Op::PownPos | Op::PownNeg => a.x.pown(a.n),
        Op::Compound => a.x.compound(a.n),
        Op::Logp1 => a.x.logp1(),
        Op::Log2p1 => a.x.log2p1(),
        Op::Log10p1 => a.x.log10p1(),
        Op::Expm1 => a.x.expm1(),
        Op::Exp10m1 => a.x.exp10m1(),
    }
}

/// Wall time of `passes` cycles over the whole pool, in ns.
fn pass(op: Op, pool: &[Arg], passes: usize) -> f64 {
    let p = black_box(pool);
    let start = Instant::now();
    for _ in 0..passes {
        for a in p {
            black_box(apply(op, black_box(*a)));
        }
    }
    start.elapsed().as_nanos() as f64
}

fn ns_per_op(op: Op, pool: &[Arg]) -> f64 {
    let mut passes = 1;
    while pass(op, pool, passes) < 2_000_000.0 {
        passes *= 2;
    }
    let per_pass = pass(op, pool, passes) / (passes as f64);
    let target = ((30_000_000.0 / per_pass) as usize).max(1);
    let mut best = f64::MAX;
    for _ in 0..REPS {
        best = best.min(pass(op, pool, target) / ((target * POOL_SIZE) as f64));
    }
    best
}

fn main() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/d48/bench_pool.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "cannot read {} ({e}); run `git submodule update --init`",
            path.display()
        )
    });
    println!("op           ns/op");
    for (op, name) in OPS {
        let ns = ns_per_op(op, &load_pool(op, name, &text));
        println!("{name:<9}{ns:>10.1}");
    }
}
