// Wave-I tests for the deferred core ops the shared Rosetta corpus does NOT
// reach: the Int64/UInt64 conversions (value + invalidOperation/inexact flags),
// the fitsInt64/fitsUInt64 range predicates, and quantumInt. The value-sanity
// for round-to-integral, nextUp/Down, min/max (all forms), totalOrder{,Mag},
// divideInteger, and the remainder ops was consolidated away — those ops are
// covered exhaustively by the dectest + native corpora.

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
fn quantum_int() {
    assert_eq!(d128_quantumInt_ctxnull(p("1.00"), None), -2);
    assert_eq!(d128_quantumInt_ctxnull(p("1E5"), None), 5);
    let ctx = Context::new();
    assert_eq!(d128_quantumInt_ctxnull(p("Infinity"), Some(&ctx)), i64::MIN);
    assert!(ctx.isSet(Exception754::INVALID_OPERATION));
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
