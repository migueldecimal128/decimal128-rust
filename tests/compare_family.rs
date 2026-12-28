// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exercises the composite quiet predicates on `Decimal128` and the signaling
// predicate family on `DecimalContext` (which raise invalidOperation on any NaN
// operand).

use decimal128::{Decimal128, DecimalContext, DecimalFlags, Rounding};

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

#[test]
fn quiet_composites() {
    let two = p("2");
    let three = p("3");
    let nan = Decimal128::NAN;
    // is_not_greater == NOT(self > other): true when <= or unordered.
    assert!(two.is_not_greater(three));
    assert!(!three.is_not_greater(two));
    assert!(two.is_not_greater(nan));
    // is_not_less == NOT(self < other): mirror.
    assert!(three.is_not_less(two));
    assert!(!two.is_not_less(three));
    assert!(two.is_not_less(nan));
    // is_ordered: true iff neither operand is NaN.
    assert!(two.is_ordered(three));
    assert!(!two.is_ordered(nan));
    // is_greater_unordered: self > other OR unordered.
    assert!(three.is_greater_unordered(two));
    assert!(!two.is_greater_unordered(three));
    assert!(two.is_greater_unordered(nan));
    // is_less_unordered: self < other OR unordered (mirror).
    assert!(two.is_less_unordered(three));
    assert!(!three.is_less_unordered(two));
    assert!(two.is_less_unordered(nan));
}

#[test]
fn signaling_predicates() {
    let two = p("2");
    let three = p("3");
    let ctx = DecimalContext::with_rounding(Rounding::TiesToEven);
    // Boolean results agree with the ordering; no NaN, so no flag raised.
    assert!(ctx.is_greater_signaling(three, two));
    assert!(!ctx.is_greater_signaling(two, three));
    assert!(ctx.is_less_signaling(two, three));
    assert!(ctx.is_equal_signaling(two, p("2.0")));
    assert!(ctx.is_not_equal_signaling(two, three));
    assert!(ctx.is_less_than_or_equal_to_signaling(two, p("2.0")));
    assert!(ctx.is_greater_than_or_equal_to_signaling(three, two));
    assert!(ctx.is_not_greater_signaling(two, three));
    assert!(ctx.is_not_less_signaling(three, two));
    assert!(ctx.is_ordered_signaling(two, three));
    assert!(!ctx.is_unordered_signaling(two, three));
    assert!(!ctx.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
}

#[test]
fn signaling_raises_on_nan() {
    let two = p("2");
    let nan = Decimal128::NAN;
    let ctx = DecimalContext::with_rounding(Rounding::TiesToEven);
    assert!(!ctx.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
    // Any NaN operand raises invalidOperation into the context.
    let _ = ctx.is_greater_signaling(two, nan);
    assert!(ctx.raised_flags().contains(DecimalFlags::INVALID_OPERATION));
    // A fresh context: unordered-signaling also signals on NaN.
    let ctx2 = DecimalContext::with_rounding(Rounding::TiesToEven);
    let _ = ctx2.is_unordered_signaling(two, nan);
    assert!(
        ctx2.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
    // The unordered composites signal too, and still answer true.
    let ctx3 = DecimalContext::with_rounding(Rounding::TiesToEven);
    assert!(ctx3.is_greater_unordered_signaling(two, nan));
    assert!(ctx3.is_less_unordered_signaling(two, nan));
    assert!(
        ctx3.raised_flags()
            .contains(DecimalFlags::INVALID_OPERATION)
    );
}
