//! The public `Decimal128` value type (`WrapperLayer.md §2.1`, §4.1–§4.4). A
//! `Copy` value struct encapsulating the engine `D128` (decision D-R9): wrapping
//! is zero-cost (two `i64`s). Carries construction, the well-known values, the
//! operator triad, IEEE `PartialEq`/`PartialOrd` (matching `f64`), the
//! three-form arithmetic methods, classification/sign/quantum, integer
//! conversion, and the static min/max. (Comparison lives in `ordering`, math in
//! `math`, interchange in `interchange`, formatting in `format`.)

use core::cmp::Ordering;
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use super::{DecimalContext, IeeeClass, Rounding};
use crate::core_::{
    CMP754_EQ, CMP754_GT, CMP754_LT, D128, D128_POS_INFINITY, D128_QNAN0, D128_SNAN0, D128_ZERO,
    d128_add_ctx, d128_add_rnd, d128_add_tte, d128_compare, d128_copySign, d128_divide_ctx,
    d128_divide_rnd, d128_divide_tte, d128_divideInteger, d128_divideInteger_ctx, d128_fma_ctx,
    d128_fma_tte, d128_fromInt, d128_fromUInt, d128_isEqual, d128_logB, d128_multiply_ctx,
    d128_multiply_rnd, d128_multiply_tte, d128_negate, d128_nextDown, d128_nextUp, d128_quantize,
    d128_remainderNear, d128_remainderNear_ctx, d128_remainderTrunc, d128_remainderTrunc_ctx,
    d128_roundToIntegralSignalInexact, d128_roundToIntegralTiesToAway,
    d128_roundToIntegralTiesToEven, d128_roundToIntegralTowardNegative,
    d128_roundToIntegralTowardPositive, d128_roundToIntegralTowardZero, d128_scaleB,
    d128_stripTrailingZeros, d128_stripTrailingZeros_ctx, d128_subtract_ctx, d128_subtract_rnd,
    d128_subtract_tte,
};
use crate::core_::{
    d128_abs, d128_ieeeClass, d128_isCanonical, d128_isFinite, d128_isINF, d128_isNAN,
    d128_isNormal, d128_isSNAN, d128_isSameQuantum, d128_isSubnormal, d128_isZER, d128_maximum,
    d128_maximumMagnitude, d128_maximumMagnitudeNumber, d128_maximumMagnitudeNumber_ctx,
    d128_maximumNumber, d128_maximumNumber_ctx, d128_minimum, d128_minimumMagnitude,
    d128_minimumMagnitudeNumber, d128_minimumMagnitudeNumber_ctx, d128_minimumNumber,
    d128_minimumNumber_ctx, d128_quantumInt, d128_signFlag, d128_toInt64TiesToAway,
    d128_toInt64TiesToAwaySignalInexact, d128_toInt64TiesToEven,
    d128_toInt64TiesToEvenSignalInexact, d128_toInt64TowardNegative,
    d128_toInt64TowardNegativeSignalInexact, d128_toInt64TowardPositive,
    d128_toInt64TowardPositiveSignalInexact, d128_toInt64TowardZero,
    d128_toInt64TowardZeroSignalInexact,
};
use crate::core_::{d128_parse, d128_parseOrNaN, decimalFNZ_128};
use crate::primitive::{U128, isLt_pow10_34_bool_128};

/// An IEEE 754-2019 decimal128 value.
///
/// Equality and ordering follow IEEE semantics (matching `f64`): `+0 == -0`,
/// NaN compares unequal to everything (including itself), and NaN is unordered
/// under `<`. Consequently `Decimal128` is `PartialEq` + `PartialOrd` but **not**
/// `Eq`/`Ord`/`Hash`.
#[derive(Clone, Copy)]
pub struct Decimal128 {
    core: D128,
}

impl Decimal128 {
    /// Positive zero (also `Default`).
    pub const ZERO: Decimal128 = Decimal128 { core: D128_ZERO };
    /// A quiet NaN (payload 0).
    pub const NAN: Decimal128 = Decimal128 { core: D128_QNAN0 };
    /// A signaling NaN (payload 0).
    pub const SIGNALING_NAN: Decimal128 = Decimal128 { core: D128_SNAN0 };
    /// Positive infinity.
    pub const INFINITY: Decimal128 = Decimal128 {
        core: D128_POS_INFINITY,
    };

    // Internal bridges to the engine value (used by every later-phase method).
    #[inline(always)]
    pub(crate) fn from_core(core: D128) -> Decimal128 {
        Decimal128 { core }
    }
    #[inline(always)]
    pub(crate) fn core(self) -> D128 {
        self.core
    }

    /// A value with the magnitude of `magnitude_of` and the sign of `sign_of`
    /// (IEEE `copySign`, bit-level).
    pub fn from_sign_magnitude(sign_of: Decimal128, magnitude_of: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_copySign(magnitude_of.core, sign_of.core))
    }

    /// Parse a decimal string, context-free: ties-to-even, no flags, `None` for
    /// unparseable input (§4.5). For IEEE/GDAS parse semantics (round + flags,
    /// NaN on malformed) use [`DecimalContext::parse_or_nan`].
    pub fn parse(text: &str) -> Option<Decimal128> {
        d128_parse(text).map(Decimal128::from_core)
    }

    /// Parse a decimal string, returning a quiet NaN instead of `None` when the
    /// text is unparseable. Context-free: ties-to-even, no flags — the only
    /// difference from [`parse`](Decimal128::parse) is that failure is reported
    /// in-band as a NaN rather than `None`. For IEEE/GDAS parse semantics
    /// (round + flags) use [`DecimalContext::parse_or_nan`].
    pub fn parse_or_nan(text: &str) -> Decimal128 {
        Decimal128::from_core(d128_parseOrNaN(text))
    }

    /// Construct exactly from a 128-bit signed integer, or `None` if it needs
    /// more than 34 significant digits (the `exactly:` failure). `From<i64>` etc.
    /// are the infallible smaller-width constructors.
    pub fn from_i128_exactly(n: i128) -> Option<Decimal128> {
        Decimal128::from_u128_magnitude(n < 0, n.unsigned_abs())
    }
    /// Construct exactly from a 128-bit unsigned integer, or `None` if it needs
    /// more than 34 significant digits.
    pub fn from_u128_exactly(n: u128) -> Option<Decimal128> {
        Decimal128::from_u128_magnitude(false, n)
    }

    fn from_u128_magnitude(sign: bool, mag: u128) -> Option<Decimal128> {
        if mag == 0 {
            return Some(Decimal128::ZERO);
        }
        let coeff = U128(mag);
        if isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()) {
            Some(Decimal128::from_core(decimalFNZ_128(sign, 0, coeff)))
        } else {
            None
        }
    }
}

impl Default for Decimal128 {
    fn default() -> Decimal128 {
        Decimal128::ZERO
    }
}

// MARK: - Construction from machine integers (all infallible: i64/u64 fit in 34
// significant digits). The 128-bit `exactly:` constructors (which can fail) are
// `from_i128_exactly` / `from_u128_exactly` above.

impl From<i64> for Decimal128 {
    fn from(n: i64) -> Decimal128 {
        Decimal128::from_core(d128_fromInt(n))
    }
}
impl From<i32> for Decimal128 {
    fn from(n: i32) -> Decimal128 {
        Decimal128::from_core(d128_fromInt(n as i64))
    }
}
impl From<u64> for Decimal128 {
    fn from(n: u64) -> Decimal128 {
        Decimal128::from_core(d128_fromUInt(n))
    }
}
impl From<u32> for Decimal128 {
    fn from(n: u32) -> Decimal128 {
        Decimal128::from_core(d128_fromUInt(n as u64))
    }
}

// MARK: - IEEE equality / ordering (matches f64; no Eq/Ord/Hash)

impl PartialEq for Decimal128 {
    /// IEEE equality: `+0 == -0`, and NaN is unequal to everything.
    fn eq(&self, other: &Decimal128) -> bool {
        d128_isEqual(self.core, other.core)
    }
}

impl PartialOrd for Decimal128 {
    /// IEEE ordering: `None` (unordered) when either operand is NaN.
    fn partial_cmp(&self, other: &Decimal128) -> Option<Ordering> {
        let c = d128_compare(self.core, other.core);
        if c == CMP754_LT {
            Some(Ordering::Less)
        } else if c == CMP754_EQ {
            Some(Ordering::Equal)
        } else if c == CMP754_GT {
            Some(Ordering::Greater)
        } else {
            None
        }
    }
}

// MARK: - Operators (bare = ties-to-even, quiet — like f64). `-` is the
// bit-level IEEE negate (§4.4), not GDAS minus.

impl Add for Decimal128 {
    type Output = Decimal128;
    fn add(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_add_tte(self.core, rhs.core))
    }
}
impl Sub for Decimal128 {
    type Output = Decimal128;
    fn sub(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_subtract_tte(self.core, rhs.core))
    }
}
impl Mul for Decimal128 {
    type Output = Decimal128;
    fn mul(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_multiply_tte(self.core, rhs.core))
    }
}
impl Div for Decimal128 {
    type Output = Decimal128;
    fn div(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divide_tte(self.core, rhs.core))
    }
}
impl Neg for Decimal128 {
    type Output = Decimal128;
    fn neg(self) -> Decimal128 {
        Decimal128::from_core(d128_negate(self.core))
    }
}

impl AddAssign for Decimal128 {
    fn add_assign(&mut self, rhs: Decimal128) {
        *self = *self + rhs;
    }
}
impl SubAssign for Decimal128 {
    fn sub_assign(&mut self, rhs: Decimal128) {
        *self = *self - rhs;
    }
}
impl MulAssign for Decimal128 {
    fn mul_assign(&mut self, rhs: Decimal128) {
        *self = *self * rhs;
    }
}
impl DivAssign for Decimal128 {
    fn div_assign(&mut self, rhs: Decimal128) {
        *self = *self / rhs;
    }
}

// MARK: - Arithmetic methods (§4.1). The bare ties-to-even form is the operator
// above; these add the `rounding:` and `context:` control. add/sub/mul/div have
// both; the remaining ops the engine only exposes with a context get bare +
// `_context` (the bare form is a plain method here since they have no operator).

impl Decimal128 {
    pub fn adding_rounding(self, other: Decimal128, rounding: Rounding) -> Decimal128 {
        Decimal128::from_core(d128_add_rnd(self.core, other.core, rounding.to_core()))
    }
    pub fn adding_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_add_ctx(self.core, other.core, context.core()))
    }
    pub fn subtracting_rounding(self, other: Decimal128, rounding: Rounding) -> Decimal128 {
        Decimal128::from_core(d128_subtract_rnd(self.core, other.core, rounding.to_core()))
    }
    pub fn subtracting_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_subtract_ctx(self.core, other.core, context.core()))
    }
    pub fn multiplied_by_rounding(self, other: Decimal128, rounding: Rounding) -> Decimal128 {
        Decimal128::from_core(d128_multiply_rnd(self.core, other.core, rounding.to_core()))
    }
    pub fn multiplied_by_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_multiply_ctx(self.core, other.core, context.core()))
    }
    pub fn divided_by_rounding(self, other: Decimal128, rounding: Rounding) -> Decimal128 {
        Decimal128::from_core(d128_divide_rnd(self.core, other.core, rounding.to_core()))
    }
    pub fn divided_by_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_divide_ctx(self.core, other.core, context.core()))
    }

    /// Fused multiply-add: `self + lhs*rhs` with a single rounding.
    pub fn adding_product(self, lhs: Decimal128, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_fma_tte(lhs.core, rhs.core, self.core))
    }
    pub fn adding_product_context(
        self,
        lhs: Decimal128,
        rhs: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_fma_ctx(lhs.core, rhs.core, self.core, context.core()))
    }

    /// Remainder after truncating (toward-zero) division.
    pub fn truncating_remainder(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderTrunc(self.core, other.core))
    }
    pub fn truncating_remainder_context(
        self,
        other: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_remainderTrunc_ctx(
            self.core,
            other.core,
            context.core(),
        ))
    }

    /// IEEE remainder (nearest, ties to even).
    pub fn remainder(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderNear(self.core, other.core))
    }
    pub fn remainder_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_remainderNear_ctx(
            self.core,
            other.core,
            context.core(),
        ))
    }

    /// Integer quotient `trunc(self / other)`.
    pub fn integer_divided_by(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divideInteger(self.core, other.core))
    }
    pub fn integer_divided_by_context(
        self,
        other: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_divideInteger_ctx(
            self.core,
            other.core,
            context.core(),
        ))
    }

    /// The adjusted (scientific) exponent, as a `Decimal128`.
    pub fn log_b(self) -> Decimal128 {
        Decimal128::from_core(d128_logB(self.core, None))
    }
    pub fn log_b_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_logB(self.core, Some(context.core())))
    }

    /// `self × 10^n`.
    pub fn scaled_by_power_of_10(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_scaleB(self.core, n, None))
    }
    pub fn scaled_by_power_of_10_context(self, n: i64, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_scaleB(self.core, n, Some(context.core())))
    }

    /// `self` rescaled to the quantum (exponent) of `other`.
    pub fn quantized_to(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_quantize(self.core, other.core, None))
    }
    pub fn quantized_to_context(self, other: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_quantize(self.core, other.core, Some(context.core())))
    }

    /// The smallest representable value greater than `self` (IEEE `nextUp`).
    pub fn next_up(self) -> Decimal128 {
        Decimal128::from_core(d128_nextUp(self.core, None))
    }
    /// The largest representable value smaller than `self` (IEEE `nextDown`).
    pub fn next_down(self) -> Decimal128 {
        Decimal128::from_core(d128_nextDown(self.core, None))
    }

    /// `self` with trailing zeros removed (value-preserving; exact).
    pub fn stripping_trailing_zeros(self) -> Decimal128 {
        Decimal128::from_core(d128_stripTrailingZeros(self.core, 99))
    }
    pub fn stripping_trailing_zeros_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_stripTrailingZeros_ctx(self.core, 99, context.core()))
    }

    /// Round to an integral value in the given direction (quiet, no flags).
    pub fn rounded(self, rounding: Rounding) -> Decimal128 {
        let r = match rounding {
            Rounding::ToNearestOrEven => d128_roundToIntegralTiesToEven(self.core),
            Rounding::ToNearestOrAwayFromZero => d128_roundToIntegralTiesToAway(self.core),
            Rounding::TowardZero => d128_roundToIntegralTowardZero(self.core),
            Rounding::TowardPositive => d128_roundToIntegralTowardPositive(self.core),
            Rounding::TowardNegative => d128_roundToIntegralTowardNegative(self.core),
        };
        Decimal128::from_core(r)
    }
    /// Round to integral by the context's rounding, signaling `inexact` when the
    /// result differs from `self`.
    pub fn rounded_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_roundToIntegralSignalInexact(self.core, context.core()))
    }
}

// MARK: - Classification, sign, quantum (§4.4, §4.9). Predicates are quiet.

impl Decimal128 {
    pub fn is_nan(self) -> bool {
        d128_isNAN(self.core)
    }
    pub fn is_signaling_nan(self) -> bool {
        d128_isSNAN(self.core)
    }
    pub fn is_finite(self) -> bool {
        d128_isFinite(self.core)
    }
    pub fn is_infinite(self) -> bool {
        d128_isINF(self.core)
    }
    pub fn is_zero(self) -> bool {
        d128_isZER(self.core)
    }
    pub fn is_normal(self) -> bool {
        d128_isNormal(self.core)
    }
    pub fn is_subnormal(self) -> bool {
        d128_isSubnormal(self.core)
    }
    pub fn is_canonical(self) -> bool {
        d128_isCanonical(self.core)
    }

    /// True iff the sign bit is set (including `-0` and negative NaN), matching
    /// `f64::is_sign_negative`.
    pub fn is_sign_negative(self) -> bool {
        d128_signFlag(self.core)
    }
    pub fn is_sign_positive(self) -> bool {
        !d128_signFlag(self.core)
    }

    /// The IEEE 754 §5.7.2 number class.
    pub fn floating_point_class(self) -> IeeeClass {
        IeeeClass::from_code(d128_ieeeClass(self.core))
    }

    /// `|self|` (bit-level: clears the sign bit), matching `f64::abs` (§4.4).
    pub fn magnitude(self) -> Decimal128 {
        Decimal128::from_core(d128_abs(self.core))
    }

    /// Flip the sign bit in place (bit-level, §4.4).
    pub fn negate(&mut self) {
        *self = -*self;
    }

    /// True iff `self` and `other` share the same quantum (encoded exponent).
    pub fn has_same_quantum(self, other: Decimal128) -> bool {
        d128_isSameQuantum(self.core, other.core)
    }

    /// The quantum exponent `q` (the value's quantum is `1×10^q`). NaN/∞ raise
    /// `invalidOperation` into `context` and return `i64::MIN`.
    pub fn quantum_exponent(self, context: Option<&DecimalContext>) -> i64 {
        d128_quantumInt(self.core, context.map(|c| c.core()))
    }
}

// MARK: - Integer conversion (§4.8). Dispatches on `rounding`. NaN/∞/out-of-range
// raises `invalidOperation` into `context` and returns an unspecified sentinel.

impl Decimal128 {
    pub fn to_int64(self, rounding: Rounding, context: Option<&DecimalContext>) -> i64 {
        let c = context.map(|c| c.core());
        match rounding {
            Rounding::ToNearestOrEven => d128_toInt64TiesToEven(self.core, c),
            Rounding::ToNearestOrAwayFromZero => d128_toInt64TiesToAway(self.core, c),
            Rounding::TowardZero => d128_toInt64TowardZero(self.core, c),
            Rounding::TowardPositive => d128_toInt64TowardPositive(self.core, c),
            Rounding::TowardNegative => d128_toInt64TowardNegative(self.core, c),
        }
    }

    /// As `to_int64`, but also raises `inexact` when a fraction is discarded.
    pub fn to_int64_signaling_inexact(
        self,
        rounding: Rounding,
        context: Option<&DecimalContext>,
    ) -> i64 {
        let c = context.map(|c| c.core());
        match rounding {
            Rounding::ToNearestOrEven => d128_toInt64TiesToEvenSignalInexact(self.core, c),
            Rounding::ToNearestOrAwayFromZero => d128_toInt64TiesToAwaySignalInexact(self.core, c),
            Rounding::TowardZero => d128_toInt64TowardZeroSignalInexact(self.core, c),
            Rounding::TowardPositive => d128_toInt64TowardPositiveSignalInexact(self.core, c),
            Rounding::TowardNegative => d128_toInt64TowardNegativeSignalInexact(self.core, c),
        }
    }
}

// MARK: - Static min/max (§2.1). The propagate forms are quiet (signal a
// signaling-NaN operand to a process sink, hence no `context:`); the *Number
// (NaN-as-missing) forms add a `_context` for flag observability.

impl Decimal128 {
    pub fn minimum(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimum(x.core, y.core))
    }
    pub fn maximum(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximum(x.core, y.core))
    }
    pub fn minimum_magnitude(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitude(x.core, y.core))
    }
    pub fn maximum_magnitude(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitude(x.core, y.core))
    }

    pub fn minimum_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumNumber(x.core, y.core))
    }
    pub fn minimum_number_context(
        x: Decimal128,
        y: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_minimumNumber_ctx(x.core, y.core, context.core()))
    }
    pub fn maximum_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumNumber(x.core, y.core))
    }
    pub fn maximum_number_context(
        x: Decimal128,
        y: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_maximumNumber_ctx(x.core, y.core, context.core()))
    }
    pub fn minimum_magnitude_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitudeNumber(x.core, y.core))
    }
    pub fn minimum_magnitude_number_context(
        x: Decimal128,
        y: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitudeNumber_ctx(
            x.core,
            y.core,
            context.core(),
        ))
    }
    pub fn maximum_magnitude_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitudeNumber(x.core, y.core))
    }
    pub fn maximum_magnitude_number_context(
        x: Decimal128,
        y: Decimal128,
        context: &DecimalContext,
    ) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitudeNumber_ctx(
            x.core,
            y.core,
            context.core(),
        ))
    }
}
