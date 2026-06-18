// Public-API tests for the wrapper layer. These touch only the public surface,
// so they live in `tests/` (a separate integration crate) — the idiomatic Rust
// home for public-API tests. Grows phase by phase; Phase 1 covers the supporting
// types (Rounding / DecimalStyle / DecimalFlags / DecimalComparison / IeeeClass /
// DecimalContext).

use decimal128::{DecimalContext, DecimalFlags, DecimalStyle, Rounding};

#[test]
fn rounding_default_and_eq() {
    assert_eq!(Rounding::default(), Rounding::ToNearestOrEven);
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
    assert_eq!(ctx.rounding(), Rounding::ToNearestOrEven);
    assert!(ctx.raised_flags().is_empty());

    ctx.set_rounding(Rounding::TowardZero);
    assert_eq!(ctx.rounding(), Rounding::TowardZero);

    let ctx2 = DecimalContext::with_rounding(Rounding::TowardNegative);
    assert_eq!(ctx2.rounding(), Rounding::TowardNegative);

    // clear_flags is a no-op on a fresh context but must be callable on &self.
    ctx2.clear_flags();
    assert!(ctx2.raised_flags().is_empty());
}
