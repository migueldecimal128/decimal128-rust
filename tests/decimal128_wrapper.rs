// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exercises the public wrapper surface end-to-end, through the public crate API
// only — the API a real consumer sees, sitting on top of the validated core.
// The Rust idioms (operator traits, `Default`, `Display`, `TryFrom`, `PartialOrd`)
// are checked inside the test for the behavior they carry.

use decimal128::{
    Decimal128, DecimalClass, DecimalComparison, DecimalContext, DecimalFlags, DecimalStyle,
    Rounding,
};

fn d(n: i64) -> Decimal128 {
    Decimal128::from(n)
}

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

#[test]
fn construct_from_int() {
    assert_eq!(d(42).to_string(), "42");
    assert_eq!(d(-7).to_string(), "-7");
    assert!(d(0).is_zero());
    // Mixed integer widths construct equal values; Default is zero.
    assert!(Decimal128::from(7i32) == Decimal128::from(7u64));
    assert!(Decimal128::from(0u32) == Decimal128::ZERO);
    assert!(Decimal128::default() == Decimal128::ZERO);
}

#[test]
fn parse_valid_and_invalid() {
    assert_eq!(
        Decimal128::parse("3.14").map(|v| v.to_string()),
        Some("3.14".to_string())
    );
    assert!(Decimal128::parse("-1E+10").is_some());
    assert!(Decimal128::parse("not a number").is_none());
    assert!(Decimal128::parse("NaN").unwrap().is_nan());
    assert_eq!(Decimal128::parse("Infinity"), Some(Decimal128::INFINITY));
    assert!(Decimal128::parse("-0").unwrap().is_sign_negative());
}

#[test]
fn construction_from_value_and_string() {
    let a = d(100);
    let b = p("2.5");
    assert!(a == Decimal128::from(100i64));
    assert_eq!(b.to_string(), "2.5");
}

#[test]
fn arithmetic() {
    let x = p("0.1");
    let y = p("0.2");
    // The headline decimal property: 0.1 + 0.2 is exactly 0.3.
    assert_eq!((x + y).to_string(), "0.3");
    assert!(d(6) * d(7) == d(42));
    assert!(d(10) - d(3) == d(7));
    assert!(d(1) / d(4) == p("0.25"));
    assert!(-d(5) == d(-5));
    // `%` binds to the truncating remainder (fmod).
    assert!(d(7) % d(2) == d(7).remainder_trunc(d(2)));
}

#[test]
fn accumulation() {
    let mut acc = d(0);
    acc += d(5);
    acc -= d(2);
    acc *= d(4);
    assert!(acc == d(12));
    acc /= d(3);
    assert!(acc == d(4));
}

#[test]
fn comparing_and_sorting() {
    let mut v = [d(3), d(1), d(2), d(-5), d(10)];
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(v, [d(-5), d(1), d(2), d(3), d(10)]);
    assert!(d(1) < d(2));
    assert!(d(2) <= d(2));
    assert!(Decimal128::INFINITY > d(0));
    assert!(-Decimal128::INFINITY < d(0));
    assert!(Decimal128::ZERO == d(0));
}

#[test]
fn ieee_equality_semantics() {
    // +0 == -0, and NaN != NaN, matching f64.
    assert!(d(0) == -d(0));
    let nan = Decimal128::NAN;
    assert!(nan != nan);
    assert!(nan.partial_cmp(&d(1)).is_none());
    // Every ordering operator is false against NaN (bound first: clippy
    // dislikes `!` applied directly to a partial-ord comparison).
    let (lt, gt, ge) = (nan < d(1), nan > d(1), nan >= d(1));
    assert!(!lt && !gt && !ge);
}

#[test]
fn sign_and_magnitude() {
    assert_eq!((-d(3)).to_string(), "-3");
    assert!(d(-9).abs() == d(9));
    let mut v = d(4);
    v.negate();
    assert!(v == d(-4));
}

#[test]
fn classification() {
    assert!(Decimal128::INFINITY.is_infinite());
    assert!((-Decimal128::INFINITY).is_infinite());
    assert!(Decimal128::NAN.is_nan());
    assert!(Decimal128::SIGNALING_NAN.is_signaling_nan());
    assert!(d(0).is_finite());
    assert!(d(-1).is_sign_negative());
    assert!(d(1).is_sign_positive());
    assert!((-Decimal128::ZERO).is_sign_negative()); // bit-level, like f64
}

#[test]
fn exactly_from_binary_integer() {
    assert_eq!(Decimal128::from_i128_exactly(123456789), Some(d(123456789)));
    assert_eq!(Decimal128::from_i128_exactly(-42), Some(d(-42)));
    // 34 nines: exactly representable.
    assert_eq!(
        Decimal128::from_u128_exactly(10u128.pow(34) - 1),
        Decimal128::parse("9999999999999999999999999999999999")
    );
    // 35 nines exceeds decimal128's 34 significant digits.
    assert!(Decimal128::from_u128_exactly(10u128.pow(35) - 1).is_none());
    assert!(Decimal128::from_i128_exactly(i128::MAX).is_none());
}

#[test]
fn rounding_mode_bridge() {
    let third = Rounding::TowardZero.divide(d(1), d(3));
    // Toward-zero keeps the last digit a 3, never rounding the tail up.
    assert!(third.to_string().ends_with('3'));

    let up = Rounding::TowardPositive.divide(d(1), d(3));
    assert!(up.to_string().ends_with('4'));

    assert_eq!(Rounding::default(), Rounding::TiesToEven);
}

#[test]
fn format_styles() {
    let v = p("1500");
    assert_eq!(v.string(DecimalStyle::Automatic), "1500");
    assert_eq!(v.string(DecimalStyle::Exponential), "1.500E+3");
    assert_eq!(v.string(DecimalStyle::CoefficientExponent), "1500E+0");
    assert_eq!(v.string(DecimalStyle::IntelLibbid), "+1500E+0");
    assert_eq!(p("-0.050").string(DecimalStyle::IntelLibbid), "-50E-3");
    assert_eq!(p("-Infinity").string(DecimalStyle::IntelLibbid), "-Inf");
    assert_eq!(p("NaN12").string(DecimalStyle::IntelLibbid), "+NaN");
    assert_eq!(p("-sNaN").string(DecimalStyle::IntelLibbid), "-SNaN");
    // Engineering keeps a value within plain range as-is (it only forces an
    // exponent — a multiple of 3 — once out of plain range).
    assert_eq!(v.string(DecimalStyle::Engineering), "1500");

    let w = p("0.00001234");
    assert_eq!(w.string(DecimalStyle::Exponential), "1.234E-5");
    // Display is the automatic style.
    assert_eq!(w.to_string(), "0.00001234");
    assert_eq!(DecimalStyle::default(), DecimalStyle::Automatic);
    assert_eq!(format!("{}", Decimal128::NAN), "NaN");
    assert_eq!(format!("{}", Decimal128::INFINITY), "Infinity");
}

#[test]
fn decimal_flags_bit_layout() {
    // Raw bit positions are load-bearing: they must equal the core's
    // Exception754 ordering so a snapshot crosses as a bare integer. The raw
    // value is private; Debug shows it.
    assert_eq!(
        format!("{:?}", DecimalFlags::INVALID_OPERATION),
        "DecimalFlags(1)"
    );
    assert_eq!(
        format!("{:?}", DecimalFlags::DIVISION_BY_ZERO),
        "DecimalFlags(2)"
    );
    assert_eq!(format!("{:?}", DecimalFlags::OVERFLOW), "DecimalFlags(4)");
    assert_eq!(format!("{:?}", DecimalFlags::UNDERFLOW), "DecimalFlags(8)");
    assert_eq!(format!("{:?}", DecimalFlags::INEXACT), "DecimalFlags(16)");
}

#[test]
fn decimal_flags_set_algebra() {
    let mut f = DecimalFlags::INEXACT.union(DecimalFlags::OVERFLOW);
    assert!(f.contains(DecimalFlags::OVERFLOW));
    assert!(!f.contains(DecimalFlags::UNDERFLOW));
    assert!(f.contains(DecimalFlags::NONE)); // the empty set is always contained
    assert_eq!(
        f.intersection(DecimalFlags::OVERFLOW),
        DecimalFlags::OVERFLOW
    );
    assert_eq!(f.subtracting(DecimalFlags::OVERFLOW), DecimalFlags::INEXACT);
    f = f.union(DecimalFlags::UNDERFLOW);
    assert!(f.contains(DecimalFlags::UNDERFLOW));
    assert!(DecimalFlags::NONE.is_empty());
    assert!(DecimalFlags::default().is_empty());
}

#[test]
fn context_accumulates_and_clears_flags() {
    let ctx = DecimalContext::new();
    assert!(ctx.raised_flags().is_empty());

    // 1/3 is inexact.
    let _ = ctx.divide(d(1), d(3));
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));

    ctx.clear_flags();
    assert!(ctx.raised_flags().is_empty());

    // An exact operation raises nothing.
    let _ = ctx.add(d(2), d(2));
    assert!(ctx.raised_flags().is_empty());
}

#[test]
fn context_signals_division_by_zero() {
    let ctx = DecimalContext::new();
    let result = ctx.divide(d(1), d(0));
    assert!(result.is_infinite());
    assert!(ctx.raised_flags().contains(DecimalFlags::DIVISION_BY_ZERO));
}

#[test]
fn context_rounding_directs() {
    // Same operation, two directions, through a context.
    let down = DecimalContext::with_rounding(Rounding::TowardZero);
    let up = DecimalContext::with_rounding(Rounding::TowardPositive);
    let a = down.divide(d(2), d(3));
    let b = up.divide(d(2), d(3));
    assert!(a.to_string().ends_with('6')); // 0.666…6 truncated
    assert!(b.to_string().ends_with('7')); // rounded up
    assert!(down.raised_flags().contains(DecimalFlags::INEXACT));

    // The direction is readable and settable.
    let mut ctx = DecimalContext::new();
    assert_eq!(ctx.rounding(), Rounding::TiesToEven);
    ctx.set_rounding(Rounding::TowardZero);
    assert_eq!(ctx.rounding(), Rounding::TowardZero);
}

// MARK: - Broadened op coverage

#[test]
fn square_root_and_fma() {
    assert!(d(144).sqrt() == d(12));
    assert!(d(9).sqrt() == d(3));
    // 1 + 2*3 with a single rounding (std operand order: self*a + b).
    assert!(d(2).mul_add(d(3), d(1)) == d(7));

    let ctx = DecimalContext::new();
    let _ = ctx.sqrt(d(2)); // √2 is inexact
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));
}

#[test]
fn transcendentals() {
    assert!(d(0).exp() == d(1)); // e^0 = 1
    assert!(d(2).exp10() == d(100)); // 10^2 = 100
    assert!(d(1).log() == d(0)); // ln 1 = 0
    assert!(p("1000").log10() == d(3)); // log10 1000 = 3
}

#[test]
fn remainders() {
    // Truncating: quotient toward zero (5/3 -> 1, rem 2).
    assert!(d(5).remainder_trunc(d(3)) == d(2));
    // IEEE nearest: quotient to nearest even (5/3 -> 2, rem -1).
    assert!(d(5).remainder_near(d(3)) == d(-1));
}

#[test]
fn round_to_integral() {
    assert!(p("2.5").round_ties_even() == d(2)); // ties to even
    assert!(p("3.5").round_ties_even() == d(4)); // ties to even
    assert!(Rounding::TowardZero.round_to_integral(p("2.5")) == d(2));
    assert!(Rounding::TowardPositive.round_to_integral(p("2.5")) == d(3));

    let ctx = DecimalContext::new();
    let _ = ctx.round_to_integral(p("2.5"));
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));
}

#[test]
fn adjacent_values() {
    assert!(d(1).next_up() > d(1));
    assert!(d(1).next_down() < d(1));
}

#[test]
fn scale_and_quantum() {
    assert!(d(5).scale_b(2) == d(500));
    let v = p("2.5");
    assert_eq!(v.quantized_to(p("0.1")).to_string(), "2.5");
    assert_eq!(v.quantized_to(d(1)).to_string(), "2"); // to integer, ties to even
    assert!(v.has_same_quantum(p("0.1")));
    assert!(!v.has_same_quantum(d(1)));
}

#[test]
fn min_max() {
    assert!(Decimal128::minimum(d(2), d(5)) == d(2));
    assert!(Decimal128::maximum(d(2), d(5)) == d(5));
    assert!(Decimal128::minimum_magnitude(d(-3), d(2)) == d(2));
    assert!(Decimal128::maximum_magnitude(d(-3), d(2)) == d(-3));
    // NaN propagates (IEEE 754-2019 minimum/maximum).
    assert!(Decimal128::minimum(Decimal128::NAN, d(5)).is_nan());
}

#[test]
fn finer_classification() {
    assert!(d(1).is_normal());
    assert!(!d(0).is_normal());
    assert!(d(1).is_canonical());
    assert!(!d(1).is_subnormal());
    assert!(p("1E-6176").is_subnormal());
}

#[test]
fn total_order_and_copy_sign() {
    assert!(d(1).is_totally_ordered_below_or_equal_to(d(2)));
    assert!(!d(2).is_totally_ordered_below_or_equal_to(d(1)));
    // NaN is greatest in total order.
    assert!(d(1).is_totally_ordered_below_or_equal_to(Decimal128::NAN));

    assert!(Decimal128::from_sign_magnitude(d(-1), d(5)) == d(-5));
    assert!(Decimal128::from_sign_magnitude(d(1), d(-5)) == d(5));
}

#[test]
fn three_way_compare() {
    assert_eq!(d(1).compare_partial(d(2)), DecimalComparison::Ascending);
    assert_eq!(d(2).compare_partial(d(2)), DecimalComparison::Equal);
    assert_eq!(d(3).compare_partial(d(2)), DecimalComparison::Descending);
    assert_eq!(
        Decimal128::NAN.compare_partial(d(1)),
        DecimalComparison::Unordered
    );
    // Cohorts compare numerically equal under the IEEE compare.
    assert_eq!(
        p("1.0").compare_partial(p("1.00")),
        DecimalComparison::Equal
    );
}

#[test]
fn compare_signals_on_nan() {
    // Quiet compare: a *quiet* NaN does not signal; a signaling NaN does.
    let q = DecimalContext::new();
    let _ = q.compare_partial(Decimal128::NAN, d(1));
    assert!(q.raised_flags().is_empty());

    let s = DecimalContext::new();
    let _ = s.compare_partial(Decimal128::SIGNALING_NAN, d(1));
    assert!(s.raised_flags().contains(DecimalFlags::INVALID_OPERATION));

    // Signaling compare: even a quiet NaN signals.
    let sig = DecimalContext::new();
    let r = sig.compare_partial_signaling(Decimal128::NAN, d(1));
    assert_eq!(r, DecimalComparison::Unordered);
    assert!(sig.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
}

#[test]
fn total_ordering_three_way() {
    assert_eq!(d(1).total_cmp(d(2)), DecimalComparison::Ascending);
    assert_eq!(d(2).total_cmp(d(2)), DecimalComparison::Equal);
    // Distinct cohorts are NOT equal under total order (it never returns
    // Unordered, and it distinguishes 1.0 from 1.00).
    assert_ne!(p("1.0").total_cmp(p("1.00")), DecimalComparison::Equal);
    // Magnitude total order ignores sign.
    assert_eq!(
        d(-5).total_magnitude_ordering(d(5)),
        DecimalComparison::Equal
    );
}

#[test]
fn ieee_predicates() {
    assert!(d(1).is_equal(d(1)));
    assert!(d(1).is_less(d(2)));
    assert!(d(2).is_less_than_or_equal_to(d(2)));
    assert!(Decimal128::NAN.is_unordered(d(1)));
    assert!(!d(1).is_unordered(d(2)));
    // NaN is unequal and not less-than anything.
    assert!(!Decimal128::NAN.is_equal(Decimal128::NAN));
    assert!(!Decimal128::NAN.is_less(d(1)));
}

#[test]
fn integer_division_and_remainder() {
    assert!(d(7).integer_divided_by(d(2)) == d(3));
    let ctx = DecimalContext::new();
    let r = ctx.remainder_near(d(7), d(0));
    assert!(r.is_nan());
    assert!(ctx.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
}

#[test]
fn min_max_number_ignores_nan() {
    // "Number" forms return the number when one operand is NaN…
    assert!(Decimal128::maximum_number(Decimal128::NAN, d(5)) == d(5));
    assert!(Decimal128::minimum_number(d(2), Decimal128::NAN) == d(2));
    // …whereas the propagating forms yield NaN.
    assert!(Decimal128::maximum(Decimal128::NAN, d(5)).is_nan());
}

#[test]
fn context_parse_ieee() {
    // Valid, in-precision: exact, no flags.
    let ctx = DecimalContext::new();
    assert_eq!(ctx.parse_or_nan("3.14").to_string(), "3.14");
    assert!(ctx.raised_flags().is_empty());

    // Over-precision literal (35 digits) is rounded → inexact.
    let ctx_round = DecimalContext::new();
    let v = ctx_round.parse_or_nan("1.0000000000000000000000000000000005");
    assert!(v.is_finite());
    assert!(ctx_round.raised_flags().contains(DecimalFlags::INEXACT));

    // Malformed input → quiet NaN + invalidOperation (never None/trap).
    let ctx_bad = DecimalContext::new();
    assert!(ctx_bad.parse_or_nan("not a number").is_nan());
    assert!(
        ctx_bad
            .raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );

    // Rounding direction governs the over-precision rounding.
    let up = DecimalContext::with_rounding(Rounding::TowardPositive);
    let r = up.parse_or_nan("1.0000000000000000000000000000000001");
    assert!(r.to_string().ends_with('1')); // rounded up at the 34th digit
}

#[test]
fn class_and_quantum_exponent() {
    assert_eq!(d(1).classify(), DecimalClass::PositiveNormal);
    assert_eq!(d(-1).classify(), DecimalClass::NegativeNormal);
    assert_eq!(d(0).classify(), DecimalClass::PositiveZero);
    assert_eq!((-d(0)).classify(), DecimalClass::NegativeZero);
    assert_eq!(
        Decimal128::INFINITY.classify(),
        DecimalClass::PositiveInfinity
    );
    assert_eq!(Decimal128::NAN.classify(), DecimalClass::QuietNaN);
    assert_eq!(
        Decimal128::SIGNALING_NAN.classify(),
        DecimalClass::SignalingNaN
    );
    assert_eq!(p("1E-6176").classify(), DecimalClass::PositiveSubnormal);

    // Quantum exponent = the value's decimal (stored) exponent.
    assert_eq!(p("1.00").quantum_exponent(), -2);
    assert_eq!(p("1E5").quantum_exponent(), 5);
    // NaN is an invalid quantum query.
    let ctx = DecimalContext::new();
    let _ = ctx.quantum_exponent(Decimal128::NAN);
    assert!(ctx.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
}

#[test]
fn to_int64_conversions() {
    let three_seven = p("3.7");
    let two_five = p("2.5");

    // (a) Range guard: rounding-independent, range only (not integrality).
    assert!(three_seven.fits_i64());
    assert!(three_seven.fits_u64());
    assert!((-three_seven).fits_i64());
    assert!(!(-three_seven).fits_u64()); // negative nonzero
    assert!(!p("1E100").fits_i64());
    assert!(!Decimal128::NAN.fits_i64());

    // (b) Fallible-exact (TryFrom): succeeds only for exact integers in range.
    assert_eq!(i64::try_from(d(3)), Ok(3));
    assert_eq!(i64::try_from(d(-3)), Ok(-3));
    assert_eq!(u64::try_from(d(3)), Ok(3));
    assert!(i64::try_from(three_seven).is_err()); // fractional → Err
    assert!(u64::try_from(d(-3)).is_err()); // negative → Err
    assert!(i64::try_from(p("1E100")).is_err()); // out of range → Err
    assert!(i64::try_from(Decimal128::NAN).is_err()); // NaN → Err

    // (c) Directed forms round a fraction (unchanged).
    assert_eq!(Rounding::TiesToEven.to_int64(three_seven), 4);
    assert_eq!(Rounding::TiesToEven.to_int64(two_five), 2); // ties to even
    assert_eq!(Rounding::TowardPositive.to_int64(two_five), 3);

    // signal-inexact variant records a discarded fraction…
    let ctx = DecimalContext::new();
    let _ = ctx.to_int64_signaling_inexact(three_seven);
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));
    // …but an exact value raises nothing.
    let ctx_exact = DecimalContext::new();
    let _ = ctx_exact.to_int64_signaling_inexact(d(5));
    assert!(ctx_exact.raised_flags().is_empty());

    // Out-of-range is an invalid conversion.
    let ctx_range = DecimalContext::new();
    let _ = ctx_range.to_int64(p("1E100"));
    assert!(
        ctx_range
            .raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
}

#[test]
fn bid_dpd_interchange() {
    // Both encodings round-trip losslessly, preserving value AND cohort.
    for s in [
        "3.14",
        "-1E+10",
        "0",
        "-0",
        "1.00",
        "Infinity",
        "-Infinity",
        "NaN",
    ] {
        let v = p(s);
        let raw = v.string(DecimalStyle::CoefficientExponent);
        assert_eq!(
            Decimal128::from_bid128(v.to_bid128()).string(DecimalStyle::CoefficientExponent),
            raw
        );
        assert_eq!(
            Decimal128::from_dpd128(v.to_dpd128()).string(DecimalStyle::CoefficientExponent),
            raw
        );
    }
    // Cohort survives the round trip (1.00 stays 1.00, not 1).
    assert_eq!(
        Decimal128::from_dpd128(p("1.00").to_dpd128()).to_string(),
        "1.00"
    );
    // The two encodings of the same value decode equal.
    assert!(Decimal128::from_bid128(d(42).to_bid128()) == d(42));
}

#[test]
fn strip_trailing_zeros_and_log_b() {
    assert_eq!(p("1.200").stripping_trailing_zeros().to_string(), "1.2");
    assert!(p("1000").log_b() == d(3)); // adjusted exponent

    let ctx = DecimalContext::new();
    let r = ctx.log_b(d(0));
    assert!(r.is_infinite() && r.is_sign_negative()); // logB(0) = -∞
    assert!(ctx.raised_flags().contains(DecimalFlags::DIVISION_BY_ZERO));
}
