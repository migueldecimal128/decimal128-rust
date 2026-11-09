// pown / rootn at the i64 edges of n (D48RustWorkOrder.md R-9). Rust's n is
// i64, so n = i64::MIN must follow the rules -- overflow, full underflow, +-1 at
// the preferred exponent, the rootn chain -- with no panic in debug and no
// wrapped arithmetic in release. D38 crashed here (Phase 0b: `-n` in pownFNZ).
// Expected values are written out from the rules; the rootn values are Python
// decimal at 120 digits, rounded to 34 in each mode. No corpus lines: the
// 32-bit-n ports (C, Java, Kotlin, C#) can't read them.

use crate::core_::*;

const MODES: [(&str, Round); 5] = [
    ("TIES_TO_EVEN", Round::ROUND_TIES_TO_EVEN),
    ("TIES_TO_AWAY", Round::ROUND_TIES_TO_AWAY),
    ("TOWARD_ZERO", Round::ROUND_TOWARD_ZERO),
    ("TOWARD_POSITIVE", Round::ROUND_TOWARD_POSITIVE),
    ("TOWARD_NEGATIVE", Round::ROUND_TOWARD_NEGATIVE),
];

const MAX_FINITE: &str = "9.999999999999999999999999999999999E+6144";

fn d(s: &str) -> D128 {
    d128_parse(s).unwrap_or_else(|| panic!("bad literal {s}"))
}

/// Overflow by mode for a result of the given sign.
fn overflow(neg: bool, mode: &str) -> D128 {
    let toward_inf = match mode {
        "TIES_TO_EVEN" | "TIES_TO_AWAY" => true,
        "TOWARD_ZERO" => false,
        "TOWARD_POSITIVE" => !neg,
        _ => neg,
    };
    let s = if toward_inf {
        "Infinity".to_string()
    } else {
        MAX_FINITE.to_string()
    };
    d(&format!("{}{s}", if neg { "-" } else { "" }))
}

/// Full underflow by mode for a result of the given sign.
fn underflow(neg: bool, mode: &str) -> D128 {
    let away = match mode {
        "TOWARD_POSITIVE" => !neg,
        "TOWARD_NEGATIVE" => neg,
        _ => false,
    };
    d(&format!(
        "{}{}E-6176",
        if neg { "-" } else { "" },
        if away { 1 } else { 0 }
    ))
}

fn check(c: &mut Vec<String>, what: &str, got: D128, want: D128) {
    if !d128_bitwiseEQ(got, want) {
        c.push(format!(
            "{what}: got {}, want {}",
            d128_format(got, FORMAT_AUTO),
            d128_format(want, FORMAT_AUTO)
        ));
    }
}

#[test]
fn pown_at_the_i64_edges() {
    let mut bad = Vec::new();
    for (mode, rnd) in MODES {
        // n = i64::MIN (even, negative), i64::MIN + 1 (odd, negative), i64::MAX
        // (odd, positive).
        for (x, neg_base) in [("2", false), ("-2", true), ("0.5", false), ("-0.5", true)] {
            let big = !x.trim_start_matches('-').starts_with('0'); // |x| > 1
            let xd = d(x);
            let n_min = d128_pown_rnd(xd, i64::MIN, rnd);
            let n_min1 = d128_pown_rnd(xd, i64::MIN + 1, rnd);
            let n_max = d128_pown_rnd(xd, i64::MAX, rnd);
            // |x| > 1: x^(negative) underflows, x^(positive) overflows; |x| < 1
            // the other way round. Odd n keeps a negative base's sign.
            let (neg_want_min, neg_want_odd) = (false, neg_base);
            if big {
                check(
                    &mut bad,
                    &format!("pown({x}, MIN) {mode}"),
                    n_min,
                    underflow(neg_want_min, mode),
                );
                check(
                    &mut bad,
                    &format!("pown({x}, MIN+1) {mode}"),
                    n_min1,
                    underflow(neg_want_odd, mode),
                );
                check(
                    &mut bad,
                    &format!("pown({x}, MAX) {mode}"),
                    n_max,
                    overflow(neg_want_odd, mode),
                );
            } else {
                check(
                    &mut bad,
                    &format!("pown({x}, MIN) {mode}"),
                    n_min,
                    overflow(neg_want_min, mode),
                );
                check(
                    &mut bad,
                    &format!("pown({x}, MIN+1) {mode}"),
                    n_min1,
                    overflow(neg_want_odd, mode),
                );
                check(
                    &mut bad,
                    &format!("pown({x}, MAX) {mode}"),
                    n_max,
                    underflow(neg_want_odd, mode),
                );
            }
        }
        // |x| = 1: +-1 at the preferred exponent n*Q(x), clamped to [-33, 0].
        check(
            &mut bad,
            &format!("pown(1, MIN) {mode}"),
            d128_pown_rnd(d("1"), i64::MIN, rnd),
            d("1"),
        );
        check(
            &mut bad,
            &format!("pown(1.00, MIN) {mode}"),
            d128_pown_rnd(d("1.00"), i64::MIN, rnd),
            d("1"),
        );
        check(
            &mut bad,
            &format!("pown(1.00, MAX) {mode}"),
            d128_pown_rnd(d("1.00"), i64::MAX, rnd),
            d("1.000000000000000000000000000000000"),
        );
        check(
            &mut bad,
            &format!("pown(-1, MIN) {mode}"),
            d128_pown_rnd(d("-1"), i64::MIN, rnd),
            d("1"),
        );
        check(
            &mut bad,
            &format!("pown(-1, MIN+1) {mode}"),
            d128_pown_rnd(d("-1"), i64::MIN + 1, rnd),
            d("-1"),
        );
        // |x| = 10: exact power of ten out of range.
        check(
            &mut bad,
            &format!("pown(10, MIN) {mode}"),
            d128_pown_rnd(d("10"), i64::MIN, rnd),
            underflow(false, mode),
        );
        check(
            &mut bad,
            &format!("pown(10, MAX) {mode}"),
            d128_pown_rnd(d("10"), i64::MAX, rnd),
            overflow(false, mode),
        );
        // Exact negative powers with a huge |n| are not exact (2^|n| is too wide):
        // pown(0.5, i64::MIN) = 2^(2^63) overflows (checked above), pown(5, ..) underflows.
        check(
            &mut bad,
            &format!("pown(5, MIN) {mode}"),
            d128_pown_rnd(d("5"), i64::MIN, rnd),
            underflow(false, mode),
        );
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn pown_at_the_i64_edges_signals_flags() {
    let ctx = Context::with_rounding(Round::ROUND_TIES_TO_EVEN);
    let r = d128_pown_ctx(d("2"), i64::MIN, &ctx);
    assert!(d128_isZER(r));
    assert!(ctx.isSet(Exception754::UNDERFLOW) && ctx.isSet(Exception754::INEXACT));
    let ctx = Context::with_rounding(Round::ROUND_TIES_TO_EVEN);
    let r = d128_pown_ctx(d("2"), i64::MAX, &ctx);
    assert!(d128_isINF(r));
    assert!(ctx.isSet(Exception754::OVERFLOW) && ctx.isSet(Exception754::INEXACT));
}

#[test]
fn rootn_at_i64_min() {
    // x^(-1/2^63): 63 square roots then 1/z, in D48, rounded once.
    let want: [(&str, [&str; 5]); 4] = [
        (
            "2",
            [
                "0.9999999999999999999248488320984705",
                "0.9999999999999999999248488320984705",
                "0.9999999999999999999248488320984705",
                "0.9999999999999999999248488320984706",
                "0.9999999999999999999248488320984705",
            ],
        ),
        (
            "0.5",
            [
                "1.000000000000000000075151167901529",
                "1.000000000000000000075151167901529",
                "1.000000000000000000075151167901529",
                "1.000000000000000000075151167901530",
                "1.000000000000000000075151167901529",
            ],
        ),
        (
            "100",
            [
                "0.9999999999999999995007064479686237",
                "0.9999999999999999995007064479686237",
                "0.9999999999999999995007064479686236",
                "0.9999999999999999995007064479686237",
                "0.9999999999999999995007064479686236",
            ],
        ),
        (
            "3",
            [
                "0.9999999999999999998808882169906763",
                "0.9999999999999999998808882169906763",
                "0.9999999999999999998808882169906763",
                "0.9999999999999999998808882169906764",
                "0.9999999999999999998808882169906763",
            ],
        ),
    ];
    let mut bad = Vec::new();
    for (x, by_mode) in want {
        for (i, (mode, rnd)) in MODES.iter().enumerate() {
            check(
                &mut bad,
                &format!("rootn({x}, MIN) {mode}"),
                d128_rootn_rnd(d(x), i64::MIN, *rnd),
                d(by_mode[i]),
            );
        }
    }
    for (mode, rnd) in MODES {
        // 1^(anything) = 1, through the exact rule (preferred exponent -0 = 0).
        check(
            &mut bad,
            &format!("rootn(1, MIN) {mode}"),
            d128_rootn_rnd(d("1"), i64::MIN, rnd),
            d("1"),
        );
        // Even root of a negative: invalid (NaN), as for any even n.
        let r = d128_rootn_rnd(d("-2"), i64::MIN, rnd);
        if !d128_isNAN(r) {
            bad.push(format!("rootn(-2, MIN) {mode}: not NaN"));
        }
        // An odd n of extreme size takes the pow path: |x|^(1/n) stays next to 1.
        let r = d128_rootn_rnd(d("2"), i64::MAX, rnd);
        let lo = d("1");
        let hi = d("1.000000000000000001");
        if !(d128_isFNZ(r) && (cmpMagFnzFnz(r, lo) >= 0) && (cmpMagFnzFnz(r, hi) <= 0)) {
            bad.push(format!(
                "rootn(2, MAX) {mode}: {}",
                d128_format(r, FORMAT_AUTO)
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} failures:\n{}",
        bad.len(),
        bad.join("\n")
    );
}
