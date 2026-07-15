// Public-API tests for the wrapper layer. These touch only the public surface,
// so they live in `tests/` (a separate integration crate) — the idiomatic Rust
// home for public-API tests. Grows phase by phase; Phase 1 covers the supporting
// types (Rounding / DecimalStyle / DecimalFlags / DecimalComparison / DecimalClass /
// DecimalContext).

use decimal128::{
    Decimal128, DecimalClass, DecimalComparison, DecimalContext, DecimalFlags, DecimalStyle,
    Finance, Rounding,
};

fn d(n: i64) -> Decimal128 {
    Decimal128::from(n)
}

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

/// Tolerance comparison for the inexact finance functions (Finance.md §8).
fn approx(a: Decimal128, b: Decimal128, tol: &str) -> bool {
    (a - b).abs() < p(tol)
}

#[test]
fn integer_construction_and_operators() {
    assert!(d(2) + d(3) == d(5));
    assert!(d(10) - d(4) == d(6));
    assert!(d(6) * d(7) == d(42));
    assert!(d(20) / d(4) == d(5));
    assert!(-d(5) == d(-5));
    // `%` binds to truncating remainder (fmod).
    assert!(d(7) % d(2) == d(7).remainder_trunc(d(2)));

    let mut acc = d(1);
    acc += d(2);
    acc *= d(10);
    acc -= d(5);
    assert!(acc == d(25));

    // Mixed integer widths construct equal values.
    assert!(Decimal128::from(7i32) == Decimal128::from(7u64));
    assert!(Decimal128::from(0u32) == Decimal128::ZERO);
    assert!(Decimal128::default() == Decimal128::ZERO);
}

#[test]
fn ieee_equality_and_ordering() {
    // +0 == -0.
    let neg_zero = -Decimal128::ZERO;
    assert!(neg_zero == Decimal128::ZERO);

    // NaN is unequal to everything, including itself, and unordered.
    let nan = Decimal128::NAN;
    assert!(nan != nan);
    assert!(nan != d(1));
    assert!(nan.partial_cmp(&d(1)).is_none());
    // Every ordering operator is false against NaN (bind first: clippy dislikes
    // `!` applied directly to a partial-ord comparison).
    let (lt, gt, ge) = (nan < d(1), nan > d(1), nan >= d(1));
    assert!(!lt && !gt && !ge);

    // Ordering of finite values.
    assert!(d(-3) < d(2));
    assert!(d(2) <= d(2));
    assert!(Decimal128::INFINITY > d(0));
    assert!(-Decimal128::INFINITY < d(0));
}

#[test]
fn arithmetic_methods() {
    // fma (std operand order): self*a + b.
    assert!(d(4).mul_add(d(2), d(3)) == d(11));
    // remainder variants.
    assert!(d(7).remainder_trunc(d(2)) == d(1));
    assert!(d(7).remainder_near(d(2)) == d(-1)); // nearest: 7 = 4*2 - 1
    assert!(d(7).integer_divided_by(d(2)) == d(3));
    // scale / quantize.
    assert!(d(5).scaled_by_power_of_10(3) == d(5000));
    assert!(d(5000).scaled_by_power_of_10(-3) == d(5));
    assert!(d(5).quantized_to(d(1)) == d(5));
    // strip is value-preserving.
    assert!(d(100).stripping_trailing_zeros() == d(100));
}

#[test]
fn rounding_and_context_forms() {
    // 1.5 built without a literal (parse is a later phase).
    let one_point_five = d(15).scaled_by_power_of_10(-1);
    assert!(one_point_five.round_ties_even() == d(2)); // bare = ties-to-even
    assert!(Rounding::TowardZero.round_to_integral(one_point_five) == d(1));
    assert!(Rounding::TowardPositive.round_to_integral(one_point_five) == d(2));

    // Directed rounding of 1/3 differs by direction (modifier-as-receiver).
    let down = Rounding::TowardZero.divide(d(1), d(3));
    let up = Rounding::TowardPositive.divide(d(1), d(3));
    assert!(down != up);

    // The context form accumulates flags.
    let ctx = DecimalContext::new();
    let _third = ctx.divide(d(1), d(3));
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));
    ctx.clear_flags();
    let _exact = ctx.divide(d(6), d(3)); // 2, exact
    assert!(ctx.raised_flags().is_empty());

    // Division by zero records the flag and yields infinity.
    let ctx2 = DecimalContext::new();
    let inf = ctx2.divide(d(5), d(0));
    assert!(inf == Decimal128::INFINITY);
    assert!(ctx2.raised_flags().contains(DecimalFlags::DIVISION_BY_ZERO));
}

#[test]
fn math_methods() {
    assert!(d(144).sqrt() == d(12));
    assert!(d(1000).log10() == d(3)); // exact power of ten
    assert!(d(2).exp10() == d(100)); // 10^2
    assert!(d(2).powf(d(10)) == d(1024)); // integer exponent -> exact
    // exp / ln round-trip through round-to-integral.
    assert!(d(5).exp().ln().round_ties_even() == d(5));
    assert!(d(1).exp().ln().round_ties_even() == d(1));
}

#[test]
fn classification_and_sign() {
    assert!(Decimal128::NAN.is_nan());
    assert!(Decimal128::SIGNALING_NAN.is_signaling_nan());
    assert!(Decimal128::INFINITY.is_infinite());
    assert!(Decimal128::ZERO.is_zero());
    assert!(d(5).is_finite() && d(5).is_normal());
    assert!(!d(5).is_nan() && !d(5).is_infinite());

    assert!((-d(5)).is_sign_negative());
    assert!(d(5).is_sign_positive());
    assert!((-Decimal128::ZERO).is_sign_negative()); // bit-level, like f64

    assert_eq!(d(5).classify(), DecimalClass::PositiveNormal);
    assert_eq!((-d(5)).classify(), DecimalClass::NegativeNormal);
    assert_eq!(Decimal128::NAN.classify(), DecimalClass::QuietNaN);
    assert_eq!(
        Decimal128::INFINITY.classify(),
        DecimalClass::PositiveInfinity
    );

    // magnitude / negate are bit-level.
    assert_eq!((-d(5)).abs(), d(5));
    let mut x = d(5);
    x.negate();
    assert_eq!(x, d(-5));
}

#[test]
fn quantum_and_conversion() {
    assert!(d(5).has_same_quantum(d(7))); // both qExp 0
    let five_tenths = d(50).scaled_by_power_of_10(-1); // value 5, qExp -1
    assert!(!d(5).has_same_quantum(five_tenths));
    assert_eq!(d(5).quantum_exponent(), 0);
    assert_eq!(five_tenths.quantum_exponent(), -1);

    // Directed conversions live on Rounding (the bare silent form is removed;
    // see `int64_conversions` for the fits + fallible-exact model).
    let one_point_five = d(15).scaled_by_power_of_10(-1);
    assert_eq!(Rounding::TiesToEven.to_int64(one_point_five), 2);
    assert_eq!(Rounding::TowardZero.to_int64(one_point_five), 1);

    // The context's signaling-inexact form raises inexact (rounds by ctx).
    let ctx = DecimalContext::with_rounding(Rounding::TowardZero);
    assert_eq!(ctx.to_int64_signaling_inexact(one_point_five), 1);
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));

    // NaN -> sentinel + invalid.
    let ctx2 = DecimalContext::new();
    let _ = ctx2.to_int64(Decimal128::NAN);
    assert!(
        ctx2.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
}

// The §4.8 integer-conversion model: (a) range guards, (b) fallible-exact
// TryFrom, (c) directed forms. Mirrors the Swift reference `toInt64Conversions`.
#[test]
fn int64_conversions() {
    let three_seven = d(37).scaled_by_power_of_10(-1); // 3.7

    // (a) Range guards — range only, integrality NOT checked (3.7 fits).
    assert!(three_seven.fits_i64());
    assert!(three_seven.fits_u64());
    assert!((-three_seven).fits_i64());
    assert!(!(-three_seven).fits_u64()); // negative nonzero
    assert!(p("-0").fits_u64()); // -0 converts to 0
    assert!(!p("1E100").fits_i64()); // out of range
    assert!(!Decimal128::NAN.fits_i64());
    assert!(!Decimal128::INFINITY.fits_i64());

    // (b) Fallible-exact TryFrom — integer only when exact & in range.
    assert_eq!(i64::try_from(d(3)), Ok(3));
    assert_eq!(i64::try_from(d(-3)), Ok(-3));
    assert_eq!(u64::try_from(d(3)), Ok(3));
    assert_eq!(u64::try_from(p("-0")), Ok(0)); // -0 -> 0
    assert!(i64::try_from(three_seven).is_err()); // fractional -> Err
    assert!(u64::try_from(d(-3)).is_err()); // negative -> Err
    assert!(i64::try_from(p("1E100")).is_err()); // out of range -> Err
    assert!(i64::try_from(Decimal128::NAN).is_err()); // NaN -> Err
    assert!(i64::try_from(Decimal128::INFINITY).is_err()); // infinity -> Err
    // Boundary integers convert exactly.
    assert_eq!(i64::try_from(p("9223372036854775807")), Ok(i64::MAX));
    assert_eq!(i64::try_from(p("-9223372036854775808")), Ok(i64::MIN));
    assert_eq!(u64::try_from(p("18446744073709551615")), Ok(u64::MAX));

    // (c) Directed forms still round (unchanged).
    let one_point_five = d(15).scaled_by_power_of_10(-1);
    assert_eq!(Rounding::TiesToEven.to_int64(one_point_five), 2);
    assert_eq!(Rounding::TowardZero.to_int64(one_point_five), 1);
}

#[test]
fn min_max() {
    assert_eq!(Decimal128::minimum(d(2), d(3)), d(2));
    assert_eq!(Decimal128::maximum(d(2), d(3)), d(3));
    // Magnitude tie broken by signed value.
    assert_eq!(Decimal128::maximum_magnitude(-d(5), d(3)), -d(5));
    assert_eq!(Decimal128::minimum_magnitude(-d(5), d(3)), d(3));
    // Propagate vs Number on a NaN operand.
    assert!(Decimal128::minimum(d(5), Decimal128::NAN).is_nan());
    assert_eq!(Decimal128::minimum_number(d(5), Decimal128::NAN), d(5));
    assert_eq!(Decimal128::maximum_number(Decimal128::NAN, d(3)), d(3));
}

#[test]
fn comparison_and_predicates() {
    assert_eq!(d(2).compare_partial(d(3)), DecimalComparison::Ascending);
    assert_eq!(d(3).compare_partial(d(3)), DecimalComparison::Equal);
    assert_eq!(d(5).compare_partial(d(3)), DecimalComparison::Descending);
    assert_eq!(
        Decimal128::NAN.compare_partial(d(1)),
        DecimalComparison::Unordered
    );

    // Numerically equal, distinct cohort: total order ranks the smaller exponent
    // first (1.00 < 1.0) while the numeric compare is Equal.
    let one_point_zero = d(10).scaled_by_power_of_10(-1); // 1.0
    let one_point_zero_zero = d(100).scaled_by_power_of_10(-2); // 1.00
    assert_eq!(
        one_point_zero.compare_partial(one_point_zero_zero),
        DecimalComparison::Equal
    );
    assert_eq!(
        one_point_zero_zero.total_cmp(one_point_zero),
        DecimalComparison::Ascending
    );
    assert!(one_point_zero_zero.is_totally_ordered_below_or_equal_to(one_point_zero));

    assert!(d(2).is_less(d(3)));
    assert!(d(2).is_less_than_or_equal_to(d(2)));
    assert!(d(2).is_equal(d(2)));
    assert!(Decimal128::NAN.is_unordered(d(1)));

    // Named quiet complements: is_not_equal / is_greater / is_greater_than_or_equal_to.
    assert!(d(2).is_not_equal(d(3)));
    assert!(!d(2).is_not_equal(d(2)));
    assert!(d(3).is_greater(d(2)));
    assert!(!d(2).is_greater(d(3)));
    assert!(d(3).is_greater_than_or_equal_to(d(2)));
    assert!(d(2).is_greater_than_or_equal_to(d(2)));
    assert!(!d(2).is_greater_than_or_equal_to(d(3)));
    // NaN is unordered: not-equal is true, the ordering predicates are false.
    assert!(d(2).is_not_equal(Decimal128::NAN));
    assert!(!d(2).is_greater(Decimal128::NAN));
    assert!(!d(2).is_greater_than_or_equal_to(Decimal128::NAN));
}

#[test]
fn compare_family_predicates() {
    // Quiet unordered-composite predicates for an ordered pair (2 < 3).
    assert!(d(2).is_not_greater(d(3)));
    assert!(!d(3).is_not_greater(d(2)));
    assert!(d(3).is_not_less(d(2)));
    assert!(!d(2).is_not_less(d(3)));
    assert!(d(2).is_ordered(d(3)));
    assert!(!d(2).is_greater_unordered(d(3)));
    assert!(d(3).is_greater_unordered(d(2)));
    assert!(d(2).is_less_unordered(d(3)));
    assert!(!d(3).is_less_unordered(d(2)));

    // A NaN operand is unordered: the *_unordered / not-* forms are true,
    // is_ordered is false.
    let nan = Decimal128::NAN;
    assert!(d(2).is_not_greater(nan));
    assert!(d(2).is_not_less(nan));
    assert!(d(2).is_greater_unordered(nan));
    assert!(d(2).is_less_unordered(nan));
    assert!(!d(2).is_ordered(nan));

    // Signaling predicates on DecimalContext.
    let ctx = DecimalContext::new();
    assert!(ctx.is_greater_signaling(d(3), d(2)));
    assert!(!ctx.is_greater_signaling(d(2), d(3)));
    assert!(ctx.is_not_greater_signaling(d(2), d(3)));
    assert!(ctx.is_less_signaling(d(2), d(3)));
    assert!(ctx.is_not_less_signaling(d(3), d(2)));
    assert!(ctx.is_ordered_signaling(d(2), d(3)));
    assert!(ctx.is_equal_signaling(d(2), d(2)));
    assert!(ctx.is_not_equal_signaling(d(2), d(3)));
    // Ordered operands raise no flag.
    assert!(ctx.raised_flags().is_empty());

    // Any NaN operand raises invalidOperation for the signaling form.
    let ctx2 = DecimalContext::new();
    assert!(ctx2.is_unordered_signaling(d(2), Decimal128::NAN));
    assert!(
        ctx2.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );

    let ctx3 = DecimalContext::new();
    assert!(ctx3.is_greater_unordered_signaling(d(2), Decimal128::NAN));
    assert!(ctx3.is_less_unordered_signaling(d(2), Decimal128::NAN));
    assert!(
        ctx3.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
}

#[test]
fn interchange_roundtrip() {
    for &v in &[d(0), d(5), d(-5), d(1000), Decimal128::INFINITY] {
        assert_eq!(Decimal128::from_bid128(v.to_bid128()), v);
        assert_eq!(Decimal128::from_dpd128(v.to_dpd128()), v);
    }
    // NaN survives the round-trip (compare via bits, since NaN != NaN).
    let nan = Decimal128::NAN;
    assert_eq!(
        Decimal128::from_bid128(nan.to_bid128()).to_bid128(),
        nan.to_bid128()
    );
    // BID and DPD encode the same value with different bit patterns.
    assert_ne!(d(5).to_bid128(), d(5).to_dpd128());
}

#[test]
fn formatting() {
    assert_eq!(d(5).string(DecimalStyle::Automatic), "5");
    assert_eq!(format!("{}", d(-5)), "-5");
    assert_eq!(format!("{}", Decimal128::NAN), "NaN");
    assert_eq!(format!("{}", Decimal128::INFINITY), "Infinity");
    let one_point_five = d(15).scaled_by_power_of_10(-1);
    assert_eq!(format!("{}", one_point_five), "1.5");
    assert_eq!(one_point_five.string(DecimalStyle::Exponential), "1.5E+0");
}

#[test]
fn parsing() {
    assert_eq!(
        Decimal128::parse("1.5"),
        Some(d(15).scaled_by_power_of_10(-1))
    );
    assert!(Decimal128::parse("xyz").is_none());
    assert!(Decimal128::parse("NaN").unwrap().is_nan());
    assert_eq!(Decimal128::parse("Infinity"), Some(Decimal128::INFINITY));
    assert!(Decimal128::parse("-0").unwrap().is_sign_negative());
    // Round-trip through Display.
    assert_eq!(
        format!("{}", Decimal128::parse("3.14159").unwrap()),
        "3.14159"
    );
}

#[test]
fn parse_or_nan_context() {
    let ctx = DecimalContext::new();
    let x = ctx.parse_or_nan("2.5");
    assert_eq!(x, Decimal128::parse("2.5").unwrap());
    assert!(ctx.raised_flags().is_empty());

    // A 35-significant-digit literal rounds (inexact) under parse_or_nan.
    ctx.clear_flags();
    let _ = ctx.parse_or_nan("12345678901234567890123456789012345");
    assert!(ctx.raised_flags().contains(DecimalFlags::INEXACT));

    // Malformed -> quiet NaN + invalidOperation (never a failure).
    let ctx2 = DecimalContext::new();
    let bad = ctx2.parse_or_nan("xyz");
    assert!(bad.is_nan());
    assert!(
        ctx2.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
}

#[test]
fn from_int128_exactly() {
    assert_eq!(Decimal128::from_i128_exactly(0), Some(Decimal128::ZERO));
    assert_eq!(Decimal128::from_i128_exactly(-42), Some(d(-42)));
    assert_eq!(
        Decimal128::from_i128_exactly(1_234_567_890_123_456_789i128),
        Decimal128::parse("1234567890123456789")
    );
    // 34 nines: exactly representable.
    let nines = 10u128.pow(34) - 1;
    assert_eq!(
        Decimal128::from_u128_exactly(nines),
        Decimal128::parse("9999999999999999999999999999999999")
    );
    // 10^34 needs 35 digits; i128::MAX ~39 digits: neither is exact.
    assert!(Decimal128::from_u128_exactly(10u128.pow(34)).is_none());
    assert!(Decimal128::from_i128_exactly(i128::MAX).is_none());
}

#[test]
fn finance_scalars() {
    // Exact (terminating-decimal) results.
    assert_eq!(Finance::simple_interest(d(1000), p("0.05"), d(3)), p("150"));
    assert_eq!(
        Finance::compound_interest(d(1000), p("0.05"), 3),
        p("1157.625")
    );

    // Single-flow round-trip: present_value ∘ future_value ≈ identity.
    let fv = Finance::future_value(d(1000), p("0.05"), 10);
    assert!(approx(
        Finance::present_value(fv, p("0.05"), 10),
        d(1000),
        "1e-25"
    ));

    // Annuity identity: FVA = PVA · (1+r)^n.
    let pva = Finance::present_value_annuity(d(100), p("0.05"), 10);
    let fva = Finance::future_value_annuity(d(100), p("0.05"), 10);
    assert!(approx(
        fva,
        Finance::future_value(pva, p("0.05"), 10),
        "1e-20"
    ));

    // CAGR: (200/100)^(1/10) − 1 ≈ 0.0717734625.
    assert!(approx(
        Finance::cagr(d(100), d(200), 10),
        p("0.0717734625"),
        "1e-9"
    ));
    // EAR: (1.01)^12 − 1 ≈ 0.1268250301.
    assert!(approx(
        Finance::effective_annual_rate(p("0.12"), 12),
        p("0.1268250301"),
        "1e-9"
    ));

    // r = 0 special cases avoid 0/0.
    assert_eq!(
        Finance::mortgage_payment(d(1200), Decimal128::ZERO, 12),
        d(100)
    );
    assert_eq!(
        Finance::present_value_annuity(d(50), Decimal128::ZERO, 4),
        d(200)
    );
}

#[test]
fn finance_amortization() {
    let principal = d(100_000);
    let rate = p("0.005");
    let sched = Finance::amortization_schedule(principal, rate, 360);
    assert_eq!(sched.len(), 360);
    assert_eq!(sched[0].period, 1);
    // The final balance is snapped to exactly zero.
    assert_eq!(sched[359].balance, Decimal128::ZERO);
    // Principal repaid across the schedule sums (within a cent) to the principal.
    let mut paid = Decimal128::ZERO;
    for row in &sched {
        paid += row.principal_paid;
    }
    assert!(approx(paid, principal, "0.01"));
    // Each period: payment = interest + principal_paid.
    let r0 = sched[0];
    assert_eq!(r0.interest + r0.principal_paid, r0.payment);
}

#[test]
fn finance_dcf() {
    // NPV at rate 0 is the plain sum.
    assert_eq!(
        Finance::npv(Decimal128::ZERO, &[d(10), d(20), d(30)]),
        d(60)
    );

    // IRR: the defining property is NPV(irr, flows) ≈ 0.
    let flows = [d(-100), d(30), d(35), d(40), d(45)];
    let irr = Finance::irr_default(&flows).expect("irr should converge");
    // The defining property: NPV at the IRR is ~0.
    assert!(approx(Finance::npv(irr, &flows), Decimal128::ZERO, "1e-6"));
    assert!(irr > p("0.1") && irr < p("0.2")); // sane range

    // MIRR of a typical project: finite and positive.
    let mirr = Finance::mirr(
        &[d(-1000), d(500), d(400), d(300), d(200)],
        p("0.10"),
        p("0.12"),
    );
    assert!(mirr.is_finite());
    assert!(mirr > Decimal128::ZERO);
}

#[test]
fn sign_construction() {
    // from_sign_magnitude = copySign (bit-level).
    let neg = Decimal128::from_sign_magnitude(d(-1), d(5));
    assert!(neg == d(-5));
    let pos = Decimal128::from_sign_magnitude(d(1), d(-5));
    assert!(pos == d(5));
    // sign carried onto zero is a bit-level operation: -0 == +0 numerically.
    let neg_zero = Decimal128::from_sign_magnitude(d(-1), Decimal128::ZERO);
    assert!(neg_zero == Decimal128::ZERO);
}

#[test]
fn rounding_default_and_eq() {
    assert_eq!(Rounding::default(), Rounding::TiesToEven);
    assert_ne!(Rounding::TowardZero, Rounding::TowardPositive);
}

#[test]
fn style_default() {
    assert_eq!(DecimalStyle::default(), DecimalStyle::Automatic);
}

#[test]
fn flags_bitset() {
    assert!(DecimalFlags::NONE.is_empty());
    assert!(DecimalFlags::default().is_empty());

    let xo = DecimalFlags::INEXACT.union(DecimalFlags::OVERFLOW);
    assert!(xo.contains(DecimalFlags::INEXACT));
    assert!(xo.contains(DecimalFlags::OVERFLOW));
    assert!(!xo.contains(DecimalFlags::UNDERFLOW));
    assert!(xo.contains(DecimalFlags::NONE)); // empty set is always contained

    assert_eq!(
        xo.intersection(DecimalFlags::OVERFLOW),
        DecimalFlags::OVERFLOW
    );
    assert_eq!(
        xo.subtracting(DecimalFlags::OVERFLOW),
        DecimalFlags::INEXACT
    );

    // The five flags are distinct single bits.
    let all = [
        DecimalFlags::INVALID_OPERATION,
        DecimalFlags::DIVISION_BY_ZERO,
        DecimalFlags::OVERFLOW,
        DecimalFlags::UNDERFLOW,
        DecimalFlags::INEXACT,
    ];
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate() {
            assert_eq!(i == j, a == b);
        }
    }
}

#[test]
fn context_rounding_and_flags() {
    let mut ctx = DecimalContext::new();
    assert_eq!(ctx.rounding(), Rounding::TiesToEven);
    assert!(ctx.raised_flags().is_empty());

    ctx.set_rounding(Rounding::TowardZero);
    assert_eq!(ctx.rounding(), Rounding::TowardZero);

    let ctx2 = DecimalContext::with_rounding(Rounding::TowardNegative);
    assert_eq!(ctx2.rounding(), Rounding::TowardNegative);

    // clear_flags is a no-op on a fresh context but must be callable on &self.
    ctx2.clear_flags();
    assert!(ctx2.raised_flags().is_empty());
}
