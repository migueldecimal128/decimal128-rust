// Wave-I tests for the deferred core ops. The dectest Rosetta gate already
// exercises round-to-integral (tointegralx), nextUp/Down, min/max *Number forms,
// compareTotal{,Mag}, sameQuantum, scaleB, logB, quantize, divideInteger, and
// the remainder ops across thousands of vectors. This file covers the surface
// the dectest corpus does NOT reach: the Int64 conversions, the NaN-propagating
// (non-Number) min/max forms, isTotallyOrderedMag, quantumInt, and the quiet
// spec-name round-to-integral forwarders.

use crate::core_::*;

fn p(s: &str) -> D128 {
    d128_parse(s).unwrap()
}

#[test]
fn convert_to_int64() {
    // towardZero truncates toward zero.
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("3.9"), None), 3);
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("-3.9"), None), -3);
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("100"), None), 100);
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("0"), None), 0);
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("12E2"), None), 1200);

    // tiesToEven rounds halves to the even neighbour.
    assert_eq!(d128_toInt64TiesToEven_ctxnull(p("2.5"), None), 2);
    assert_eq!(d128_toInt64TiesToEven_ctxnull(p("3.5"), None), 4);
    assert_eq!(d128_toInt64TiesToEven_ctxnull(p("-2.5"), None), -2);

    // directed roundings.
    assert_eq!(d128_toInt64TowardPositive_ctxnull(p("1.1"), None), 2);
    assert_eq!(d128_toInt64TowardNegative_ctxnull(p("1.9"), None), 1);
    assert_eq!(d128_toInt64TiesToAway_ctxnull(p("2.5"), None), 3);

    // Out-of-range / non-finite -> i64::MIN sentinel + invalid flag.
    let ctx = Context::new();
    assert_eq!(
        d128_toInt64TowardZero_ctxnull(p("1E40"), Some(&ctx)),
        i64::MIN
    );
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
    assert_eq!(d128_toInt64TowardZero_ctxnull(p("NaN"), None), i64::MIN);
    assert_eq!(
        d128_toInt64TowardZero_ctxnull(p("Infinity"), None),
        i64::MIN
    );

    // SignalInexact form raises inexact when digits are discarded.
    let ctx2 = Context::new();
    assert_eq!(
        d128_toInt64TowardZeroSignalInexact_ctxnull(p("3.9"), Some(&ctx2)),
        3
    );
    assert!(ctx2.isSet(Exception754::INEXACT));
    let ctx3 = Context::new();
    assert_eq!(
        d128_toInt64TowardZeroSignalInexact_ctxnull(p("4"), Some(&ctx3)),
        4
    );
    assert!(!ctx3.isSet(Exception754::INEXACT));
}

#[test]
fn round_to_integral_quiet() {
    // Quiet spec-name forwarders: no flags, sign preserved, qExp normalized.
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTowardPositive(p("1.1")),
        p("2")
    ));
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTowardNegative(p("1.9")),
        p("1")
    ));
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTowardZero(p("-1.9")),
        p("-1")
    ));
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTiesToEven(p("2.5")),
        p("2")
    ));
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTiesToAway(p("2.5")),
        p("3")
    ));
    // Already integral and non-finite return unchanged.
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTiesToEven(p("123")),
        p("123")
    ));
    assert!(d128_bitwiseEQ(
        d128_roundToIntegralTiesToEven(p("Infinity")),
        p("Infinity")
    ));
}

#[test]
fn min_max_propagate_forms() {
    // Non-Number forms propagate NaN (quieted).
    assert!(d128_isNAN(d128_maximum(p("2"), p("NaN"))));
    assert!(d128_isNAN(d128_minimum(p("NaN"), p("3"))));
    // Plain numeric min/max.
    assert!(d128_bitwiseEQ(d128_minimum(p("2"), p("3")), p("2")));
    assert!(d128_bitwiseEQ(d128_maximum(p("2"), p("3")), p("3")));
    // Magnitude forms: tie broken by signed value (|-5| > |3| -> -5 is the max).
    assert!(d128_bitwiseEQ(
        d128_maximumMagnitude(p("-5"), p("3")),
        p("-5")
    ));
    assert!(d128_bitwiseEQ(
        d128_minimumMagnitude(p("-5"), p("3")),
        p("3")
    ));
    // Number forms treat NaN as a missing operand.
    assert!(d128_bitwiseEQ(d128_maximumNumber(p("2"), p("NaN")), p("2")));
    assert!(d128_bitwiseEQ(d128_minimumNumber(p("NaN"), p("3")), p("3")));
    // ctx form records invalid on a signaling NaN.
    let ctx = Context::new();
    let r = d128_maximumNumber_ctx(p("sNaN"), p("3"), &ctx);
    assert!(d128_bitwiseEQ(r, p("3")));
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
}

#[test]
fn total_order_mag() {
    assert!(d128_isTotallyOrderedMag(p("1"), p("-2")));
    assert!(!d128_isTotallyOrderedMag(p("-2"), p("1")));
    // Equal magnitude, distinct cohort: the smaller exponent sorts first, so
    // 1.00 (qExp -2) precedes 1.0 (qExp -1).
    assert!(d128_isTotallyOrderedMag(p("1.00"), p("1.0")));
    assert!(!d128_isTotallyOrderedMag(p("1.0"), p("1.00")));
    // Signed total order: -3 sorts before +3.
    assert!(d128_isTotallyOrdered(p("-3"), p("3")));
    assert!(!d128_isTotallyOrdered(p("3"), p("-3")));
}

#[test]
fn quantum_int() {
    assert_eq!(d128_quantumInt_ctxnull(p("1.00"), None), -2);
    assert_eq!(d128_quantumInt_ctxnull(p("1E5"), None), 5);
    let ctx = Context::new();
    assert_eq!(d128_quantumInt_ctxnull(p("Infinity"), Some(&ctx)), i64::MIN);
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
}

#[test]
fn next_up_down_edges() {
    // Across signed zero and infinities.
    assert!(d128_isNAN(d128_nextUp_ctxnull(p("NaN"), None)));
    assert!(d128_bitwiseEQ(
        d128_nextUp_ctxnull(p("Infinity"), None),
        p("Infinity")
    ));
    assert!(d128_bitwiseEQ(
        d128_nextDown_ctxnull(p("-Infinity"), None),
        p("-Infinity")
    ));
    // nextUp then nextDown returns to the original value (in a possibly
    // different cohort, since nextUp promotes to full precision) — numeric, not
    // bitwise, equality.
    let x = p("1");
    assert!(d128_isEqual(
        d128_nextDown_ctxnull(d128_nextUp_ctxnull(x, None), None),
        x
    ));
}

#[test]
fn divide_integer_and_remainder() {
    assert!(d128_bitwiseEQ(d128_divideInteger(p("7"), p("2")), p("3")));
    assert!(d128_bitwiseEQ(d128_remainderTrunc(p("7"), p("2")), p("1")));
    assert!(d128_bitwiseEQ(d128_remainderNear(p("7"), p("2")), p("-1")));
    assert!(d128_bitwiseEQ(d128_remainderNear(p("10"), p("3")), p("1")));
}

#[test]
fn fits_int64_boundary() {
    // In range: interior, signed zeros, small fractionals, tiny magnitude,
    // and the exact Int64 endpoints.
    assert!(d128_fitsInt64(p("0")));
    assert!(d128_fitsInt64(p("-0")));
    assert!(d128_fitsInt64(p("1")));
    assert!(d128_fitsInt64(p("-1")));
    assert!(d128_fitsInt64(p("3.7")));
    assert!(d128_fitsInt64(p("-3.7")));
    assert!(d128_fitsInt64(p("1E-10")));
    assert!(d128_fitsInt64(p("9223372036854775807"))); // i64::MAX
    assert!(d128_fitsInt64(p("-9223372036854775808"))); // i64::MIN

    // Out of range: just past each endpoint, a value strictly between MAX and
    // MAX+1 (rounding-independent guarantee rejects it), UInt64.max, huge,
    // and every non-finite.
    assert!(!d128_fitsInt64(p("9223372036854775808"))); // i64::MAX + 1
    assert!(!d128_fitsInt64(p("-9223372036854775809"))); // i64::MIN - 1
    assert!(!d128_fitsInt64(p("9223372036854775807.5")));
    assert!(!d128_fitsInt64(p("18446744073709551615"))); // u64::MAX
    assert!(!d128_fitsInt64(p("1E100")));
    assert!(!d128_fitsInt64(p("NaN")));
    assert!(!d128_fitsInt64(p("Infinity")));
    assert!(!d128_fitsInt64(p("-Infinity")));
}

#[test]
fn fits_uint64_boundary() {
    // In range: zero, negative zero (converts to 0 — MUST fit), positive
    // interior/fractional, and the whole positive Int64 range up to u64::MAX.
    assert!(d128_fitsUInt64(p("0")));
    assert!(d128_fitsUInt64(p("-0"))); // -0 fits (converts to 0)
    assert!(d128_fitsUInt64(p("1")));
    assert!(d128_fitsUInt64(p("3.7")));
    assert!(d128_fitsUInt64(p("9223372036854775808"))); // > i64::MAX, < u64::MAX
    assert!(d128_fitsUInt64(p("18446744073709551615"))); // u64::MAX

    // Out of range: any negative nonzero (including a small fractional),
    // just past u64::MAX, a value between MAX and MAX+1, and non-finites.
    assert!(!d128_fitsUInt64(p("-1")));
    assert!(!d128_fitsUInt64(p("-0.3"))); // negative nonzero MUST NOT fit
    assert!(!d128_fitsUInt64(p("18446744073709551616"))); // u64::MAX + 1
    assert!(!d128_fitsUInt64(p("18446744073709551615.5")));
    assert!(!d128_fitsUInt64(p("NaN")));
    assert!(!d128_fitsUInt64(p("Infinity")));
}

#[test]
fn convert_to_uint64_toward_zero() {
    // VALID: truncate toward zero; no invalidOperation raised.
    let ctx = Context::new();
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("0"), Some(&ctx)), 0);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("-0"), Some(&ctx)), 0);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("1"), Some(&ctx)), 1);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("3.7"), Some(&ctx)), 3);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("-0.3"), Some(&ctx)), 0);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("255"), Some(&ctx)), 255);
    assert_eq!(d128_toUInt64TowardZero_ctxnull(p("1E3"), Some(&ctx)), 1000);
    assert_eq!(
        d128_toUInt64TowardZero_ctxnull(p("9223372036854775807"), Some(&ctx)),
        9223372036854775807 // i64::MAX
    );
    assert_eq!(
        d128_toUInt64TowardZero_ctxnull(p("9223372036854775808"), Some(&ctx)),
        9223372036854775808 // > i64::MAX
    );
    assert_eq!(
        d128_toUInt64TowardZero_ctxnull(p("10000000000000000000"), Some(&ctx)),
        10000000000000000000 // 1e19
    );
    assert_eq!(
        d128_toUInt64TowardZero_ctxnull(p("18446744073709551615"), Some(&ctx)),
        u64::MAX
    );
    assert_eq!(
        d128_toUInt64TowardZero_ctxnull(p("18446744073709551615.9"), Some(&ctx)),
        u64::MAX
    );
    // No valid case raised invalidOperation.
    assert!(!ctx.isSet(Exception754::INVALID_OPERATION));

    // INVALID: negative nonzero, overflow, and non-finites -> 0 + invalidOperation.
    for s in [
        "-1",
        "-3.7",
        "18446744073709551616", // u64::MAX + 1
        "1E20",
        "1E100",
        "NaN",
        "Infinity",
        "-Infinity",
    ] {
        let bad = Context::new();
        assert_eq!(d128_toUInt64TowardZero_ctxnull(p(s), Some(&bad)), 0, "{s}");
        assert!(bad.isSet(Exception754::INVALID_OPERATION), "{s}");
    }
}
