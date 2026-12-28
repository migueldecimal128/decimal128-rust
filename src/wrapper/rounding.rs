// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The user-facing rounding-direction enum (`WrapperLayer.md §2.2`), plus the
//! directed (no-flag) arithmetic surface that takes the rounding direction as
//! the receiver (modifier-as-receiver, §11).

use super::Decimal128;
use crate::core_::Round;
use crate::core_::{
    d128_add_rnd, d128_divide_rnd, d128_multiply_rnd, d128_quantize_rnd, d128_roundToIntegral_rnd,
    d128_roundToIntegralTiesToAway, d128_roundToIntegralTiesToEven,
    d128_roundToIntegralTowardNegative, d128_roundToIntegralTowardPositive,
    d128_roundToIntegralTowardZero, d128_subtract_rnd, d128_toInt64_rnd_ctxnull,
    d128_toInt64SignalInexact_rnd_ctxnull, d128_toInt64TiesToAway_ctxnull,
    d128_toInt64TiesToAwaySignalInexact_ctxnull, d128_toInt64TiesToEven_ctxnull,
    d128_toInt64TiesToEvenSignalInexact_ctxnull, d128_toInt64TowardNegative_ctxnull,
    d128_toInt64TowardNegativeSignalInexact_ctxnull, d128_toInt64TowardPositive_ctxnull,
    d128_toInt64TowardPositiveSignalInexact_ctxnull, d128_toInt64TowardZero_ctxnull,
    d128_toInt64TowardZeroSignalInexact_ctxnull, d128_toUInt64_rnd_ctxnull,
    d128_toUInt64SignalInexact_rnd_ctxnull, d128_toUInt64TiesToAway_ctxnull,
    d128_toUInt64TiesToAwaySignalInexact_ctxnull, d128_toUInt64TiesToEven_ctxnull,
    d128_toUInt64TiesToEvenSignalInexact_ctxnull, d128_toUInt64TowardNegative_ctxnull,
    d128_toUInt64TowardNegativeSignalInexact_ctxnull, d128_toUInt64TowardPositive_ctxnull,
    d128_toUInt64TowardPositiveSignalInexact_ctxnull, d128_toUInt64TowardZero_ctxnull,
    d128_toUInt64TowardZeroSignalInexact_ctxnull,
};

/// A rounding direction for inexact results: the five IEEE 754-2019 directions
/// plus two from the General Decimal Arithmetic Specification (GDAS), round-up
/// (`AwayFromZero`) and round-05up (`Round05Up`).
///
/// The wrapper face of the core's `Round` codes (CrossPlatformArchitecture.md Section 6.4); the raw
/// values mirror the core ordering exactly.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(i64)]
pub enum Rounding {
    /// Round to nearest, ties to even.
    #[default]
    TiesToEven = 0,
    /// Round to nearest, ties away from zero.
    TiesToAway = 1,
    /// Round toward zero (truncate).
    TowardZero = 2,
    /// Round toward positive infinity (ceiling).
    TowardPositive = 3,
    /// Round toward negative infinity (floor).
    TowardNegative = 4,
    /// Round away from zero whenever any discarded digit is nonzero
    /// (GDAS round-up).
    AwayFromZero = 5,
    /// Round away from zero only when the kept last digit is 0 or 5, otherwise
    /// truncate (GDAS round-05up). Rounding at a longer precision this way and
    /// then rounding again to a shorter one gives the same result as rounding
    /// once, without double rounding.
    Round05Up = 6,
}

impl Rounding {
    #[inline]
    pub(crate) fn to_core(self) -> Round {
        Round::from_code(self as i64)
    }

    pub(crate) fn from_core(round: Round) -> Rounding {
        match round.code {
            1 => Rounding::TiesToAway,
            2 => Rounding::TowardZero,
            3 => Rounding::TowardPositive,
            4 => Rounding::TowardNegative,
            5 => Rounding::AwayFromZero,
            6 => Rounding::Round05Up,
            _ => Rounding::TiesToEven,
        }
    }
}

// MARK: - Arithmetic on the rounding direction (modifier-as-receiver, §11).
//
// The rounding direction is the receiver; the operands are parameters. Each
// rounds in `self`'s direction and raises no flags (the no-flag counterpart of
// the `DecimalContext` arithmetic). Present only where the engine exposes a
// `_rnd` form: add/subtract/multiply/divide, round-to-integral, and the int64
// conversions. The `_ctx` (flag-tracking) forms live on `DecimalContext`; the
// bare ties-to-even forms and the operators stay on `Decimal128`.

impl Rounding {
    /// `a + b`, rounded in this direction.
    pub fn add(self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_add_rnd(a.core(), b.core(), self.to_core()))
    }

    /// `a - b`, rounded in this direction.
    pub fn subtract(self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_subtract_rnd(a.core(), b.core(), self.to_core()))
    }

    /// `a * b`, rounded in this direction.
    pub fn multiply(self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_multiply_rnd(a.core(), b.core(), self.to_core()))
    }

    /// `a / b`, rounded in this direction.
    pub fn divide(self, a: Decimal128, b: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divide_rnd(a.core(), b.core(), self.to_core()))
    }

    /// `x` re-expressed to share `other`'s quantum (IEEE `quantize`), rounding the coefficient in
    /// this direction. Quiet -- raises no flags.
    pub fn quantized_to(self, x: Decimal128, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_quantize_rnd(x.core(), other.core(), self.to_core()))
    }

    /// `x` rounded to an integral (no fractional digits) in this direction. Quiet -- raises no
    /// flags.
    pub fn round_to_integral(self, x: Decimal128) -> Decimal128 {
        let r = match self {
            Rounding::TiesToEven => d128_roundToIntegralTiesToEven(x.core()),
            Rounding::TiesToAway => d128_roundToIntegralTiesToAway(x.core()),
            Rounding::TowardZero => d128_roundToIntegralTowardZero(x.core()),
            Rounding::TowardPositive => d128_roundToIntegralTowardPositive(x.core()),
            Rounding::TowardNegative => d128_roundToIntegralTowardNegative(x.core()),
            Rounding::AwayFromZero | Rounding::Round05Up => {
                d128_roundToIntegral_rnd(x.core(), self.to_core())
            }
        };
        Decimal128::from_core(r)
    }

    /// Converts `x` to `i64`, discarding any fraction in this direction, with no
    /// flag tracking. A NaN/infinite/out-of-range operand returns an unspecified
    /// sentinel.
    pub fn to_int64(self, x: Decimal128) -> i64 {
        match self {
            Rounding::TiesToEven => d128_toInt64TiesToEven_ctxnull(x.core(), None),
            Rounding::TiesToAway => d128_toInt64TiesToAway_ctxnull(x.core(), None),
            Rounding::TowardZero => d128_toInt64TowardZero_ctxnull(x.core(), None),
            Rounding::TowardPositive => d128_toInt64TowardPositive_ctxnull(x.core(), None),
            Rounding::TowardNegative => d128_toInt64TowardNegative_ctxnull(x.core(), None),
            Rounding::AwayFromZero | Rounding::Round05Up => {
                d128_toInt64_rnd_ctxnull(x.core(), self.to_core(), None)
            }
        }
    }

    /// Like `to_int64`, but the signaling form (IEEE convertToIntegerExact). Without a context
    /// there is no sink, so the `INEXACT` signal is dropped; use
    /// `DecimalContext::to_int64_signaling_inexact` to capture it.
    pub fn to_int64_signaling_inexact(self, x: Decimal128) -> i64 {
        match self {
            Rounding::TiesToEven => d128_toInt64TiesToEvenSignalInexact_ctxnull(x.core(), None),
            Rounding::TiesToAway => d128_toInt64TiesToAwaySignalInexact_ctxnull(x.core(), None),
            Rounding::TowardZero => d128_toInt64TowardZeroSignalInexact_ctxnull(x.core(), None),
            Rounding::TowardPositive => {
                d128_toInt64TowardPositiveSignalInexact_ctxnull(x.core(), None)
            }
            Rounding::TowardNegative => {
                d128_toInt64TowardNegativeSignalInexact_ctxnull(x.core(), None)
            }
            Rounding::AwayFromZero | Rounding::Round05Up => {
                d128_toInt64SignalInexact_rnd_ctxnull(x.core(), self.to_core(), None)
            }
        }
    }

    /// Converts `x` to `u64`, discarding any fraction in this direction, with no flag tracking. A
    /// NaN/infinite/negative/out-of-range operand returns an unspecified sentinel (`0`); guard with
    /// `x.fits_u64` if that matters.
    pub fn to_uint64(self, x: Decimal128) -> u64 {
        match self {
            Rounding::TiesToEven => d128_toUInt64TiesToEven_ctxnull(x.core(), None),
            Rounding::TiesToAway => d128_toUInt64TiesToAway_ctxnull(x.core(), None),
            Rounding::TowardZero => d128_toUInt64TowardZero_ctxnull(x.core(), None),
            Rounding::TowardPositive => d128_toUInt64TowardPositive_ctxnull(x.core(), None),
            Rounding::TowardNegative => d128_toUInt64TowardNegative_ctxnull(x.core(), None),
            Rounding::AwayFromZero | Rounding::Round05Up => {
                d128_toUInt64_rnd_ctxnull(x.core(), self.to_core(), None)
            }
        }
    }

    /// Like `to_uint64`, but the signaling form (IEEE convertToIntegerExact). Without a context
    /// there is no sink, so the `INEXACT` signal is dropped; use
    /// `DecimalContext::to_uint64_signaling_inexact` to capture it.
    pub fn to_uint64_signaling_inexact(self, x: Decimal128) -> u64 {
        match self {
            Rounding::TiesToEven => d128_toUInt64TiesToEvenSignalInexact_ctxnull(x.core(), None),
            Rounding::TiesToAway => d128_toUInt64TiesToAwaySignalInexact_ctxnull(x.core(), None),
            Rounding::TowardZero => d128_toUInt64TowardZeroSignalInexact_ctxnull(x.core(), None),
            Rounding::TowardPositive => {
                d128_toUInt64TowardPositiveSignalInexact_ctxnull(x.core(), None)
            }
            Rounding::TowardNegative => {
                d128_toUInt64TowardNegativeSignalInexact_ctxnull(x.core(), None)
            }
            Rounding::AwayFromZero | Rounding::Round05Up => {
                d128_toUInt64SignalInexact_rnd_ctxnull(x.core(), self.to_core(), None)
            }
        }
    }
}
