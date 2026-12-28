// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// D48 gap lines (D48RustWorkOrder.md Phase 4 gate; Swift TestD48GapLines, C
// test_d48_gap_lines). The D48 files in resources/rosetta/native comment out each
// line the D48 configuration doesn't get right, recording the reference D48 answer:
//   // gap: <line with the correct result> | d48: <D48 result>
//   // pow-cohort: ...   // compound-1+x: ...   (punchlist bugs, same note shape)
// Rust has no D48: every transcendental function is computed in multiple precision
// as Go's math/decimal computes them (multi_precision_elementary.rs), correctly
// rounded. So on every such line Rust must give the line's own result, the correct
// one (bitwise: value and cohort), and never the D48 answer.

use std::collections::BTreeMap;

use crate::core_::*;

fn mode(name: &str) -> Round {
    match name {
        "TIES_TO_EVEN" => Round::ROUND_TIES_TO_EVEN,
        "TIES_TO_AWAY" => Round::ROUND_TIES_TO_AWAY,
        "TOWARD_ZERO" => Round::ROUND_TOWARD_ZERO,
        "TOWARD_POSITIVE" => Round::ROUND_TOWARD_POSITIVE,
        "TOWARD_NEGATIVE" => Round::ROUND_TOWARD_NEGATIVE,
        "AWAY_FROM_ZERO" => Round::ROUND_AWAY_FROM_ZERO,
        "05_UP" => Round::ROUND_05_UP,
        _ => panic!("unknown rounding {name}"),
    }
}

/// Run one native-dialect line's operation through the core `_rnd` entry.
fn evaluate(op: &str, rnd: Round, args: &[&str]) -> D128 {
    let x = d128_parse(args[0]).expect("x");
    let int = |s: &str| s.parse::<i64>().expect("n");
    match op {
        "d128_exp_ctx" => d128_exp_rnd(x, rnd),
        "d128_exp10_ctx" => d128_exp10_rnd(x, rnd),
        "d128_log_ctx" => d128_log_rnd(x, rnd),
        "d128_log10_ctx" => d128_log10_rnd(x, rnd),
        "d128_logp1_ctx" => d128_logp1_rnd(x, rnd),
        "d128_log2p1_ctx" => d128_log2p1_rnd(x, rnd),
        "d128_log10p1_ctx" => d128_log10p1_rnd(x, rnd),
        "d128_expm1_ctx" => d128_expm1_rnd(x, rnd),
        "d128_exp10m1_ctx" => d128_exp10m1_rnd(x, rnd),
        "d128_pow_ctx" => d128_pow_rnd(x, d128_parse(args[1]).expect("y"), rnd),
        "d128_pown_ctx" => d128_pown_rnd(x, int(args[1]), rnd),
        "d128_rootn_ctx" => d128_rootn_rnd(x, int(args[1]), rnd),
        "d128_compound_ctx" => d128_compound_rnd(x, int(args[1]), rnd),
        _ => panic!("unknown op {op}"),
    }
}

/// (counts per tag, differences) for one file.
fn check_file(file: &str) -> (BTreeMap<String, usize>, Vec<String>) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("resources/rosetta/native")
        .join(file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut diffs = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("// ") else {
            continue;
        };
        let (Some(colon), Some(bar)) = (rest.find(':'), rest.find(" | d48: ")) else {
            continue;
        };
        let tag = &rest[..colon];
        if !["gap", "pow-cohort", "compound-1+x"].contains(&tag) {
            continue;
        }
        let body: Vec<&str> = rest[colon + 1..bar].split_whitespace().collect();
        let arrow = body
            .iter()
            .position(|t| *t == "->")
            .unwrap_or_else(|| panic!("no '->': {line}"));
        assert!(arrow + 1 < body.len(), "bad note line: {line}");
        let want_text = body[arrow + 1];
        let got = evaluate(body[0], mode(body[1]), &body[2..arrow]);
        *counts.entry(tag.to_string()).or_default() += 1;
        let want = d128_parse(want_text).expect("the line's own result");
        if !d128_bitwiseEQ(got, want) {
            diffs.push(format!(
                "{tag}: {} | rust: {}",
                body.join(" "),
                d128_format(got, FORMAT_AUTO)
            ));
        }
    }
    (counts, diffs)
}

#[test]
fn every_recorded_d48_gap_is_correct() {
    // Swift / C (D48CWorkOrder.md Phase 4): gap 49 / 350 / 5. No pow-cohort lines: the
    // 16 rootn ones are active since RootnGeneralNWorkOrder.md, the 238 + 36 sweep /
    // stress ones since PowInexactCohortWorkOrder.md. The
    // 1,330 compound-1+x lines moved to transcendental_compound.txt
    // (CompoundD48OnePlusXWorkOrder.md CX-6), where they are active.
    // transcendental_large_n.txt: 21 gap lines, the large-n route's near-1 family
    // (PownLargeNWorkOrder.md LN-6). transcendental_rootn_sweep.txt: 54 gap lines, the
    // general-n rootn route's near-1 family (RootnGeneralNWorkOrder.md). transcendental_expm1.txt:
    // 3 gap lines, expm1's third-order residual (LogP1ExpM1WorkOrder.md §3).
    // transcendental_pow.txt: 16 gap lines, pow's huge-integer-y near-1 family
    // (PowHugeIntegerExponentWorkOrder.md Phase 0). 498 in all.
    let expected: [(&str, [(&str, usize); 3]); 7] = [
        (
            "transcendental_sweep.txt",
            [("gap", 49), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_stress.txt",
            [("gap", 350), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_pown_rootn.txt",
            [("gap", 5), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_large_n.txt",
            [("gap", 21), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_rootn_sweep.txt",
            [("gap", 54), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_expm1.txt",
            [("gap", 3), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
        (
            "transcendental_pow.txt",
            [("gap", 16), ("pow-cohort", 0), ("compound-1+x", 0)],
        ),
    ];
    let mut total = 0;
    let mut all_diffs = Vec::new();
    for (file, want) in expected {
        let (counts, diffs) = check_file(file);
        println!(
            "=== {file} recorded D48 gaps: {counts:?}, {} not correct ===",
            diffs.len()
        );
        for d in diffs.iter().take(20) {
            println!("    {d}");
        }
        for (tag, n) in want {
            assert_eq!(
                counts.get(tag).copied().unwrap_or(0),
                n,
                "{file}: {tag} line count"
            );
            total += n;
        }
        all_diffs.extend(diffs);
    }
    assert_eq!(total, 498);
    assert!(
        all_diffs.is_empty(),
        "{} lines where Rust does not give the correct result",
        all_diffs.len()
    );
}
