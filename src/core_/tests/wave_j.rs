// Wave-J tests for the math phase. The dectest Rosetta gate validates exp / ln /
// log10 across the precision-34 corpus; this file covers their special cases and
// the pow / pown / rootn / compound surface, which the dectest corpus does NOT
// exercise (no dq* files). Integer-exponent pow/pown/compound and power-of-two
// rootn are exact; the transcendental pow path is checked via round-to-integral.

use crate::core_::*;

fn p(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

fn rint(x: D128) -> D128 {
    d128_roundToIntegralTiesToEven(x)
}

#[test]
fn exp_special() {
    assert!(d128_bitwiseEQ(d128_exp_tte(p("0")), d128_fromInt64(1))); // exp(0) = 1
    assert!(d128_isZER(d128_exp_tte(p("-Infinity")))); // exp(−∞) = +0
    assert!(!d128_isNegative(d128_exp_tte(p("-Infinity"))));
    assert!(d128_bitwiseEQ(d128_exp_tte(p("Infinity")), p("Infinity"))); // exp(+∞)=+∞
    assert!(d128_isNAN(d128_exp_tte(p("NaN"))));
    // exp then ln round-trips to the argument (1 and 5).
    assert!(d128_isEqual(
        rint(d128_ln_tte(d128_exp_tte(p("1")))),
        d128_fromInt64(1)
    ));
    assert!(d128_isEqual(
        rint(d128_ln_tte(d128_exp_tte(p("5")))),
        d128_fromInt64(5)
    ));
}

#[test]
fn ln_log10_special() {
    assert!(d128_isZER(d128_ln_tte(p("1")))); // ln(1) = 0
    // ln(0) = −∞ with divisionByZero.
    let ctx = Context::new();
    assert!(d128_bitwiseEQ(d128_ln_ctx(p("0"), &ctx), p("-Infinity")));
    assert!(ctx.isSet(Exception754::DIVISION_BY_ZERO));
    // ln of a negative → NaN + invalid.
    let ctx2 = Context::new();
    assert!(d128_isNAN(d128_ln_ctx(p("-5"), &ctx2)));
    assert!(ctx2.isSet(Exception754::INVALID_OPERATION));
    assert!(d128_bitwiseEQ(d128_ln_tte(p("Infinity")), p("Infinity")));

    // log10 powers of ten are exact (fast path), no inexact flag.
    let ctx3 = Context::new();
    assert!(d128_bitwiseEQ(
        d128_log10_ctx(p("1000"), &ctx3),
        d128_fromInt64(3)
    ));
    assert!(!ctx3.isSet(Exception754::INEXACT));
    assert!(d128_bitwiseEQ(d128_log10_tte(p("100")), d128_fromInt64(2)));
    assert!(d128_isZER(d128_log10_tte(p("1"))));
    assert!(d128_isNAN(d128_log10_tte(p("-1"))));
    // exp10 then log10 round-trips.
    assert!(d128_isEqual(
        rint(d128_log10_tte(d128_exp10_tte(p("2")))),
        d128_fromInt64(2)
    ));
}

#[test]
fn pown_exact() {
    assert!(d128_bitwiseEQ(
        d128_pown_tte(p("2"), 10),
        d128_fromInt64(1024)
    ));
    assert!(d128_bitwiseEQ(d128_pown_tte(p("2"), 2), d128_fromInt64(4)));
    assert!(d128_bitwiseEQ(d128_pown_tte(p("2"), 1), p("2")));
    assert!(d128_bitwiseEQ(d128_pown_tte(p("7"), 0), d128_fromInt64(1)));
    assert!(d128_bitwiseEQ(d128_pown_tte(p("3"), 3), d128_fromInt64(27)));
    assert!(d128_bitwiseEQ(
        d128_pown_tte(p("-2"), 3),
        d128_fromInt64(-8)
    ));
    assert!(d128_bitwiseEQ(d128_pown_tte(p("-2"), 2), d128_fromInt64(4)));
    assert!(d128_bitwiseEQ(
        d128_pown_tte(p("10"), 3),
        d128_fromInt64(1000)
    ));
    assert!(d128_isEqual(d128_pown_tte(p("2"), -1), p("0.5")));
    assert!(d128_isEqual(d128_pown_tte(p("2"), -2), p("0.25")));
    // ±0 base.
    assert!(d128_isZER(d128_pown_tte(p("0"), 3)));
    let ctx = Context::new();
    assert!(d128_bitwiseEQ(
        d128_pown_ctx(p("0"), -1, &ctx),
        p("Infinity")
    ));
    assert!(ctx.isSet(Exception754::DIVISION_BY_ZERO));
}

#[test]
fn pow_cases() {
    // Integer exponent routes to pown (exact).
    assert!(d128_bitwiseEQ(
        d128_pow_tte(p("2"), p("10")),
        d128_fromInt64(1024)
    ));
    assert!(d128_bitwiseEQ(
        d128_pow_tte(p("2"), p("3")),
        d128_fromInt64(8)
    ));
    assert!(d128_bitwiseEQ(
        d128_pow_tte(p("5"), p("0")),
        d128_fromInt64(1)
    )); // x^0 = 1
    // Non-integer exponent (transcendental path): value is correct to rounding.
    assert!(d128_isEqual(
        rint(d128_pow_tte(p("9"), p("0.5"))),
        d128_fromInt64(3)
    ));
    assert!(d128_isEqual(
        rint(d128_pow_tte(p("4"), p("0.5"))),
        d128_fromInt64(2)
    ));
    assert!(d128_isEqual(
        rint(d128_pow_tte(p("100"), p("0.5"))),
        d128_fromInt64(10)
    ));
    // Special classes.
    assert!(d128_bitwiseEQ(d128_pow_tte(p("0"), p("3")), p("0"))); // pow(0,3)=0
    assert!(d128_bitwiseEQ(
        d128_pow_tte(p("2"), p("Infinity")),
        p("Infinity")
    ));
    // pow of a negative base with non-integer exponent → invalid.
    let ctx = Context::new();
    assert!(d128_isNAN(d128_pow_ctx(p("-2"), p("0.5"), &ctx)));
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
}

#[test]
fn rootn_cases() {
    // Power-of-two n: repeated correctly-rounded sqrt — exact for perfect powers.
    assert!(d128_bitwiseEQ(
        d128_rootn_tte(p("16"), 4),
        d128_fromInt64(2)
    ));
    assert!(d128_bitwiseEQ(
        d128_rootn_tte(p("256"), 8),
        d128_fromInt64(2)
    ));
    assert!(d128_bitwiseEQ(
        d128_rootn_tte(p("81"), 2),
        d128_fromInt64(9)
    ));
    assert!(d128_isEqual(d128_rootn_tte(p("16"), -4), p("0.5")));
    assert!(d128_isEqual(d128_rootn_tte(p("2"), -1), p("0.5")));
    // Odd n via the general path: cube root of a perfect cube, sign restored.
    assert!(d128_isEqual(
        rint(d128_rootn_tte(p("27"), 3)),
        d128_fromInt64(3)
    ));
    assert!(d128_isEqual(
        rint(d128_rootn_tte(p("-8"), 3)),
        d128_fromInt64(-2)
    ));
    // Special classes.
    let ctx = Context::new();
    assert!(d128_isNAN(d128_rootn_ctx(p("4"), 0, &ctx))); // n == 0 invalid
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
    let ctx2 = Context::new();
    assert!(d128_isNAN(d128_rootn_ctx(p("-4"), 2, &ctx2))); // even root of negative
    assert!(ctx2.isSet(Exception754::INVALID_OPERATION));
}

#[test]
fn compound_cases() {
    // (1+x)^n via pown — exact for terminating decimals.
    assert!(d128_isEqual(d128_compound_tte(p("0.05"), 2), p("1.1025")));
    assert!(d128_isEqual(d128_compound_tte(p("0.1"), 3), p("1.331")));
    assert!(d128_bitwiseEQ(
        d128_compound_tte(p("0"), 5),
        d128_fromInt64(1)
    )); // (1+0)^n = 1
    // x = -1 exactly: n > 0 → +0; n < 0 → +∞ (divByZero).
    assert!(d128_isZER(d128_compound_tte(p("-1"), 3)));
    let ctx = Context::new();
    assert!(d128_bitwiseEQ(
        d128_compound_ctx(p("-1"), -2, &ctx),
        p("Infinity")
    ));
    assert!(ctx.isSet(Exception754::DIVISION_BY_ZERO));
    // x < -1 → invalid.
    let ctx2 = Context::new();
    assert!(d128_isNAN(d128_compound_ctx(p("-2"), 3, &ctx2)));
    assert!(ctx2.isSet(Exception754::INVALID_OPERATION));
}
