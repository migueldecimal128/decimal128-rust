// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exercises the public quiet comparison predicates on `Decimal128` (the named
// IEEE forms complementing `==`/`<`).

use decimal128::Decimal128;

fn p(s: &str) -> Decimal128 {
    Decimal128::parse(s).unwrap()
}

#[test]
fn named_quiet_predicates() {
    let two = p("2");
    let three = p("3");
    assert!(two.is_equal(p("2.0")));
    assert!(two.is_not_equal(three));
    assert!(!two.is_not_equal(p("2.0")));
    assert!(two.is_less(three));
    assert!(two.is_less_than_or_equal_to(p("2.0")));
    assert!(three.is_greater(two));
    assert!(!two.is_greater(three));
    assert!(!two.is_greater(p("2.0")));
    assert!(three.is_greater_than_or_equal_to(two));
    assert!(two.is_greater_than_or_equal_to(p("2.0")));
    assert!(!two.is_greater_than_or_equal_to(three));
}

#[test]
fn nan_is_unordered() {
    let two = p("2");
    let nan = Decimal128::NAN;
    // NaN is unordered: not-equal is true; ordering predicates are false.
    assert!(two.is_not_equal(nan));
    assert!(!two.is_greater(nan));
    assert!(!two.is_greater_than_or_equal_to(nan));
    assert!(!nan.is_greater(two));
    assert!(two.is_unordered(nan));
}
