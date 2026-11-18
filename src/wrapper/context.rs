//! The arithmetic context (`WrapperLayer.md §2.2`, §4.6) — a rounding direction
//! plus an accumulating flag sink. It wraps the engine's `Context`, whose `Cell`
//! flag sink makes this type `!Sync`: the compiler enforces the "one context per
//! task" contract that Swift can only document (its `DecimalContext` is a
//! non-`Sendable` class).

use super::decimal128::Decimal128;
use super::flags::DecimalFlags;
use super::rounding::Rounding;
use crate::core_::{
    Context, d128_add_ctx, d128_divide_ctx, d128_divideInteger_ctx, d128_fma_ctx,
    d128_logB_ctxnull, d128_maximum_ctx, d128_maximumMagnitude_ctx,
    d128_maximumMagnitudeNumber_ctx, d128_maximumNumber_ctx, d128_minimum_ctx,
    d128_minimumMagnitude_ctx, d128_minimumMagnitudeNumber_ctx, d128_minimumNumber_ctx,
    d128_multiply_ctx, d128_parse_ctx, d128_quantize_ctx, d128_quantumInt_ctxnull,
    d128_remainderNear_ctx, d128_remainderTrunc_ctx, d128_roundToIntegralSignalInexact,
    d128_scaleB_ctxnull, d128_stripTrailingZeros_ctx, d128_subtract_ctx,
    d128_toInt64TiesToAway_ctxnull, d128_toInt64TiesToAwaySignalInexact_ctxnull,
    d128_toInt64TiesToEven_ctxnull, d128_toInt64TiesToEvenSignalInexact_ctxnull,
    d128_toInt64TowardNegative_ctxnull, d128_toInt64TowardNegativeSignalInexact_ctxnull,
    d128_toInt64TowardPositive_ctxnull, d128_toInt64TowardPositiveSignalInexact_ctxnull,
    d128_toInt64TowardZero_ctxnull, d128_toInt64TowardZeroSignalInexact_ctxnull,
    d128_toUInt64TiesToAway_ctxnull, d128_toUInt64TiesToAwaySignalInexact_ctxnull,
    d128_toUInt64TiesToEven_ctxnull, d128_toUInt64TiesToEvenSignalInexact_ctxnull,
    d128_toUInt64TowardNegative_ctxnull, d128_toUInt64TowardNegativeSignalInexact_ctxnull,
    d128_toUInt64TowardPositive_ctxnull, d128_toUInt64TowardPositiveSignalInexact_ctxnull,
    d128_toUInt64TowardZero_ctxnull, d128_toUInt64TowardZeroSignalInexact_ctxnull,
};

/// A rounding direction and a flag sink that `*_context` operations accumulate
/// into. Construct one, drive context-flavored operations with it, then read
/// `raised_flags()`.
pub struct DecimalContext {
    inner: Context,
}

impl Default for DecimalContext {
    fn default() -> DecimalContext {
        DecimalContext::new()
    }
}

impl DecimalContext {
    /// A fresh context: round-to-nearest-ties-to-even, no flags raised.
    pub fn new() -> DecimalContext {
        DecimalContext {
            inner: Context::new(),
        }
    }

    /// Returns a new context with the given rounding direction.
    /// The returned context shares the same `flags` reference as `self`.
    pub fn with_rounding(rounding: Rounding) -> DecimalContext {
        DecimalContext {
            inner: Context::with_rounding(rounding.to_core()),
        }
    }

    /// The current rounding direction.
    pub fn rounding(&self) -> Rounding {
        Rounding::from_core(self.inner.round)
    }

    /// Set the rounding direction (affects subsequent `*_context` operations).
    pub fn set_rounding(&mut self, rounding: Rounding) {
        self.inner.round = rounding.to_core();
    }

    /// A snapshot of the flags raised so far.
    pub fn raised_flags(&self) -> DecimalFlags {
        DecimalFlags::from_raw(self.inner.raw())
    }

    /// Reset the flag sink to empty.
    pub fn clear_flags(&self) {
        self.inner.clear();
    }

    /// IEEE/GDAS parse (§4.5): rounds an over-precision literal by this context's
    /// rounding (raising `inexact`), and yields a quiet NaN with
    /// `invalidOperation` for malformed input — never a failure. Flags accumulate
    /// into this context. (Contrast [`Decimal128::parse`], which is context-free
    /// and returns `None` on malformed input.)
    pub fn parse_or_nan(&self, text: &str) -> Decimal128 {
        match d128_parse_ctx(text, &self.inner) {
            Some(d) => Decimal128::from_core(d),
            // d128_parse_ctx already raised invalidOperation on the context.
            None => Decimal128::NAN,
        }
    }

    /// The wrapped engine context (used by the receiver-form arithmetic in this
    /// module, `math`, `ordering`, and `parse_or_nan`).
    pub(crate) fn core(&self) -> &Context {
        &self.inner
    }
}

// MARK: - Arithmetic on the context (modifier-as-receiver, §11).
//
// The context is the receiver; the operands are parameters. Each rounds by
// `self.rounding()` and records raised exceptions into `self`'s flag sink (the
// Python `decimal.Context` / GDAS model). The no-flag `Rounding`-receiver forms
// live in `rounding.rs`; the bare ties-to-even forms and the operators stay on
// `Decimal128`. The math/compare receiver forms live in `math.rs` / `ordering.rs`.

impl DecimalContext {
    /// `a + b`, rounded and flag-tracked through this context.
    pub fn add(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_add_ctx(a.core(), b.core(), self.core()))
    }

    /// `a - b`, rounded and flag-tracked through this context.
    pub fn subtract(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_subtract_ctx(a.core(), b.core(), self.core()))
    }

    /// `a * b`, rounded and flag-tracked through this context.
    pub fn multiply(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_multiply_ctx(a.core(), b.core(), self.core()))
    }

    /// `a / b`, rounded and flag-tracked through this context.
    pub fn divide(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divide_ctx(a.core(), b.core(), self.core()))
    }

    /// `a × b + c` (fused multiply-add) with a single rounding, flag-tracked
    /// through this context. Matches Python `decimal.Context.fma` / GDAS
    /// `fusedMultiplyAdd`.
    pub fn fma(&self, a: Decimal128, b: Decimal128, c: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_fma_ctx(a.core(), b.core(), c.core(), self.core()))
    }

    /// The remainder of `a / b` with the quotient truncated toward zero,
    /// flag-tracked (e.g. `invalidOperation` for a zero divisor).
    pub fn remainder_trunc(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderTrunc_ctx(a.core(), b.core(), self.core()))
    }

    /// The IEEE 754 remainder of `a / b` (quotient to nearest, ties to even),
    /// flag-tracked.
    pub fn remainder_near(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderNear_ctx(a.core(), b.core(), self.core()))
    }

    /// The integer part of `a / b`, truncated toward zero (IEEE 754
    /// `divideInteger`), flag-tracked.
    pub fn integer_divided_by(&self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divideInteger_ctx(a.core(), b.core(), self.core()))
    }

    /// The adjusted (scientific) exponent of `x` as a `Decimal128` (IEEE 754
    /// `logB`), flag-tracked (`divisionByZero` for a zero operand,
    /// `invalidOperation` for a signaling NaN).
    pub fn log_b(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_logB_ctxnull(x.core(), Some(self.core())))
    }

    /// `x × 10^n` (IEEE `scaleB`), flag-tracked through this context.
    pub fn scale_b(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_scaleB_ctxnull(x.core(), n, Some(self.core())))
    }

    /// `x` re-expressed to share `other`'s quantum (IEEE `quantize`),
    /// flag-tracked through this context.
    pub fn quantized_to(&self, x: Decimal128, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_quantize_ctx(x.core(), other.core(), self.core()))
    }

    /// `x`'s quantum exponent `q` (its quantum is `1×10^q`). NaN/∞ raise
    /// `invalidOperation` into this context and return an unspecified sentinel.
    pub fn quantum_exponent(&self, x: Decimal128) -> i64 {
        d128_quantumInt_ctxnull(x.core(), Some(self.core()))
    }

    /// `x` rounded to an integral by this context's direction, recording
    /// `inexact` into the context if rounding discarded a fraction.
    pub fn round_to_integral(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_roundToIntegralSignalInexact(x.core(), self.core()))
    }

    /// `x` with trailing zeros stripped (IEEE `stripTrailingZeros`),
    /// flag-tracked through this context.
    pub fn stripping_trailing_zeros(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_stripTrailingZeros_ctx(x.core(), 99, self.core()))
    }

    /// The lesser of `x` and `y`, propagating a NaN operand (IEEE `minimum`);
    /// flag-tracked. Raises `invalidOperation` on a signaling-NaN operand,
    /// identically to [`minimum_number`](DecimalContext::minimum_number) — the
    /// families differ only in quiet-NaN handling.
    pub fn minimum(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimum_ctx(x.core(), y.core(), self.core()))
    }
    /// The greater of `x` and `y`, propagating a NaN operand (IEEE `maximum`);
    /// flag-tracked. Raises `invalidOperation` on a signaling-NaN operand,
    /// identically to [`maximum_number`](DecimalContext::maximum_number).
    pub fn maximum(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximum_ctx(x.core(), y.core(), self.core()))
    }
    /// The lesser-magnitude operand, propagating a NaN operand (IEEE
    /// `minimumMagnitude`); flag-tracked. Raises `invalidOperation` on a
    /// signaling-NaN operand, identically to
    /// [`minimum_magnitude_number`](DecimalContext::minimum_magnitude_number).
    pub fn minimum_magnitude(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitude_ctx(x.core(), y.core(), self.core()))
    }
    /// The greater-magnitude operand, propagating a NaN operand (IEEE
    /// `maximumMagnitude`); flag-tracked. Raises `invalidOperation` on a
    /// signaling-NaN operand, identically to
    /// [`maximum_magnitude_number`](DecimalContext::maximum_magnitude_number).
    pub fn maximum_magnitude(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitude_ctx(x.core(), y.core(), self.core()))
    }

    /// The lesser of `x` and `y`, ignoring a single NaN operand; flag-tracked.
    pub fn minimum_number(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumNumber_ctx(x.core(), y.core(), self.core()))
    }
    /// The greater of `x` and `y`, ignoring a single NaN operand; flag-tracked.
    pub fn maximum_number(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumNumber_ctx(x.core(), y.core(), self.core()))
    }
    /// The lesser-magnitude operand, ignoring a single NaN operand; flag-tracked.
    pub fn minimum_magnitude_number(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitudeNumber_ctx(
            x.core(),
            y.core(),
            self.core(),
        ))
    }
    /// The greater-magnitude operand, ignoring a single NaN operand; flag-tracked.
    pub fn maximum_magnitude_number(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitudeNumber_ctx(
            x.core(),
            y.core(),
            self.core(),
        ))
    }

    /// Converts `x` to `i64`, discarding any fraction by this context's
    /// `rounding()`. Raises `invalidOperation` into the context for a
    /// NaN/infinite/out-of-range operand; does **not** raise `inexact` for a
    /// discarded fraction — use
    /// [`to_int64_signaling_inexact`](DecimalContext::to_int64_signaling_inexact)
    /// for that.
    pub fn to_int64(&self, x: Decimal128) -> i64 {
        let c = Some(self.core());
        match self.rounding() {
            Rounding::TiesToEven => d128_toInt64TiesToEven_ctxnull(x.core(), c),
            Rounding::TiesToAway => d128_toInt64TiesToAway_ctxnull(x.core(), c),
            Rounding::TowardZero => d128_toInt64TowardZero_ctxnull(x.core(), c),
            Rounding::TowardPositive => d128_toInt64TowardPositive_ctxnull(x.core(), c),
            Rounding::TowardNegative => d128_toInt64TowardNegative_ctxnull(x.core(), c),
        }
    }

    /// Like [`to_int64`](DecimalContext::to_int64), but additionally raises
    /// `inexact` into the context when a fractional part is discarded (IEEE
    /// convertToIntegerExact).
    pub fn to_int64_signaling_inexact(&self, x: Decimal128) -> i64 {
        let c = Some(self.core());
        match self.rounding() {
            Rounding::TiesToEven => d128_toInt64TiesToEvenSignalInexact_ctxnull(x.core(), c),
            Rounding::TiesToAway => d128_toInt64TiesToAwaySignalInexact_ctxnull(x.core(), c),
            Rounding::TowardZero => d128_toInt64TowardZeroSignalInexact_ctxnull(x.core(), c),
            Rounding::TowardPositive => {
                d128_toInt64TowardPositiveSignalInexact_ctxnull(x.core(), c)
            }
            Rounding::TowardNegative => {
                d128_toInt64TowardNegativeSignalInexact_ctxnull(x.core(), c)
            }
        }
    }

    /// Converts `x` to `u64`, discarding any fraction by this context's
    /// `rounding()`. Raises `invalidOperation` into the context for a
    /// NaN/infinite/negative/out-of-range operand; does **not** raise `inexact`
    /// for a discarded fraction — use
    /// [`to_uint64_signaling_inexact`](DecimalContext::to_uint64_signaling_inexact)
    /// for that.
    pub fn to_uint64(&self, x: Decimal128) -> u64 {
        let c = Some(self.core());
        match self.rounding() {
            Rounding::TiesToEven => d128_toUInt64TiesToEven_ctxnull(x.core(), c),
            Rounding::TiesToAway => d128_toUInt64TiesToAway_ctxnull(x.core(), c),
            Rounding::TowardZero => d128_toUInt64TowardZero_ctxnull(x.core(), c),
            Rounding::TowardPositive => d128_toUInt64TowardPositive_ctxnull(x.core(), c),
            Rounding::TowardNegative => d128_toUInt64TowardNegative_ctxnull(x.core(), c),
        }
    }

    /// Like [`to_uint64`](DecimalContext::to_uint64), but additionally raises
    /// `inexact` into the context when a fractional part is discarded (IEEE
    /// convertToIntegerExact).
    pub fn to_uint64_signaling_inexact(&self, x: Decimal128) -> u64 {
        let c = Some(self.core());
        match self.rounding() {
            Rounding::TiesToEven => d128_toUInt64TiesToEvenSignalInexact_ctxnull(x.core(), c),
            Rounding::TiesToAway => d128_toUInt64TiesToAwaySignalInexact_ctxnull(x.core(), c),
            Rounding::TowardZero => d128_toUInt64TowardZeroSignalInexact_ctxnull(x.core(), c),
            Rounding::TowardPositive => {
                d128_toUInt64TowardPositiveSignalInexact_ctxnull(x.core(), c)
            }
            Rounding::TowardNegative => {
                d128_toUInt64TowardNegativeSignalInexact_ctxnull(x.core(), c)
            }
        }
    }
}
