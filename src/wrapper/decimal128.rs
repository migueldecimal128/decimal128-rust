// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The public `Decimal128` value type (`WrapperLayer.md §2.1`, §4.1–§4.4). A
//! `Copy` value struct encapsulating the engine `D128` (decision D-R9): wrapping
//! is zero-cost (two `i64`s). Carries construction, the well-known values, the
//! operator triad, IEEE `PartialEq`/`PartialOrd` (matching `f64`), `Hash`
//! consistent with `==`, the three-form arithmetic methods, classification/sign/quantum, integer
//! conversion, and the static min/max. (Comparison lives in `ordering`, math in
//! `math`, interchange in `interchange`, formatting in `format`.)

use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Rem, Sub, SubAssign};

use super::{DecimalClass, DecimalContext, Rounding};
use crate::core_::{
    CMP754_EQ, CMP754_GT, CMP754_LT, D128, D128_POS_INFINITY, D128_QNAN0, D128_SNAN0, D128_ZERO,
    d128_add_tte, d128_cmp754Quiet, d128_copySign, d128_divide_tte, d128_divideInteger,
    d128_fma_tte, d128_fromInt64, d128_fromInt64QExp_ctxnull, d128_fromUInt64, d128_isEqual,
    d128_logB_ctxnull, d128_multiply_tte, d128_negate, d128_nextDown_ctxnull, d128_nextUp_ctxnull,
    d128_quantize_tte, d128_remainderNear, d128_remainderTrunc, d128_roundToIntegralTiesToEven,
    d128_scaleB_ctxnull, d128_stripTrailingZeros, d128_subtract_tte,
};
use crate::core_::{
    d128_abs, d128_fitsInt64, d128_fitsUInt64, d128_ieeeClass, d128_isCanonical, d128_isFinite,
    d128_isInfinite, d128_isNaN, d128_isNormal, d128_isSameQuantum, d128_isSignaling,
    d128_isSubnormal, d128_isZero, d128_maximum, d128_maximumMagnitude,
    d128_maximumMagnitudeNumber, d128_maximumNumber, d128_minimum, d128_minimumMagnitude,
    d128_minimumMagnitudeNumber, d128_minimumNumber, d128_quantumInt_ctxnull,
    d128_roundToIntegralTowardZero, d128_signFlag, d128_toInt64TowardZero_ctxnull,
    d128_toUInt64TowardZero_ctxnull,
};
use crate::core_::{d128_hashKey, d128_parse, d128_parseOrNaN, decimalFNZ_128};
use crate::primitive::{U128, isLt_pow10_34_bool_128};

/// An IEEE 754-2019 decimal128 floating-point value.
///
/// `Decimal128` is the public face of the library: it wraps the internal engine value and adapts it
/// to the language's conventions.
///
/// The bare arithmetic operations (`+ - * /`) round ties-to-even with no flag tracking. For an
/// explicit rounding direction use the `Rounding` methods; to also record IEEE 754 exception flags
/// use the `DecimalContext` methods.
#[derive(Clone, Copy)]
pub struct Decimal128 {
    // Equality and ordering follow IEEE semantics (matching `f64`): `+0 == -0`, NaN
    // compares unequal to everything (including itself), and NaN is unordered under
    // `<`. Consequently `Decimal128` is `PartialEq` + `PartialOrd` but not
    // `Eq`/`Ord`/`Hash`.
    core: D128,
}

impl Decimal128 {
    /// Positive zero with a quantum exponent of 0.
    pub const ZERO: Decimal128 = Decimal128 { core: D128_ZERO };
    /// A quiet NaN with no payload.
    pub const NAN: Decimal128 = Decimal128 { core: D128_QNAN0 };
    /// A signaling NaN with no payload.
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

    /// A value with the magnitude of `magnitude_of` and the sign of `sign_of` (IEEE `copySign`).
    pub fn from_sign_magnitude(sign_of: Decimal128, magnitude_of: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_copySign(magnitude_of.core, sign_of.core))
    }

    /// Parses a decimal string (e.g. `"3.14"`, `"-1E+10"`, `"Infinity"`, `"NaN"`). Returns `None`
    /// if the text is not a valid decimal128 string.
    pub fn parse(text: &str) -> Option<Decimal128> {
        d128_parse(text).map(Decimal128::from_core)
    }

    /// Parses a decimal string, returning a quiet NaN instead of `None` when the text is not a
    /// valid decimal128 string. Rounds ties-to-even and raises no flags -- the only difference from
    /// `parse` is that failure is reported in-band as a NaN rather than as `None`. For IEEE/GDAS
    /// parse semantics (rounding + flags) use `DecimalContext::parse_or_nan`.
    pub fn parse_or_nan(text: &str) -> Decimal128 {
        Decimal128::from_core(d128_parseOrNaN(text))
    }

    /// Exact conversion from any binary integer. Fails (returns `None`) only when the value needs
    /// more than decimal128's 34 significant digits.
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
    /// Positive zero with a quantum exponent of 0 (`Decimal128::ZERO`).
    fn default() -> Decimal128 {
        Decimal128::ZERO
    }
}

// MARK: - Construction from machine integers (all infallible: i64/u64 fit in 34
// significant digits). The 128-bit `exactly:` constructors (which can fail) are
// `from_i128_exactly` / `from_u128_exactly` above.

impl Decimal128 {
    /// `n * 10^q_exp`, with `n` the signed coefficient and `q_exp` the quantum exponent:
    /// `from_i64_qexp(1234, -2)` is 12.34 with quantum 0.01. A DECIMAL(p, s) column gives
    /// `q_exp = -s`. For a `q_exp` in -6176..6111 the result is exact and keeps `q_exp` as its
    /// quantum; outside that range it is `scale_b` of `n`, ties to even, with no flag tracking.
    /// A zero `n` gives +0. For flag tracking and other rounding directions use
    /// `DecimalContext::from_i64_qexp`.
    pub fn from_i64_qexp(n: i64, q_exp: i64) -> Decimal128 {
        Decimal128::from_core(d128_fromInt64QExp_ctxnull(n, q_exp, None))
    }
}

impl From<i64> for Decimal128 {
    /// Creates a value exactly equal to the given integer.
    fn from(n: i64) -> Decimal128 {
        Decimal128::from_core(d128_fromInt64(n))
    }
}
impl From<i32> for Decimal128 {
    fn from(n: i32) -> Decimal128 {
        Decimal128::from_core(d128_fromInt64(n as i64))
    }
}
impl From<u64> for Decimal128 {
    fn from(n: u64) -> Decimal128 {
        Decimal128::from_core(d128_fromUInt64(n))
    }
}
impl From<u32> for Decimal128 {
    fn from(n: u32) -> Decimal128 {
        Decimal128::from_core(d128_fromUInt64(n as u64))
    }
}

// MARK: - IEEE equality / ordering (matches f64; no Eq/Ord), and Hash consistent with ==

impl PartialEq for Decimal128 {
    /// IEEE 754 equality: `+0 == -0`, and NaN compares unequal to everything, itself included. For
    /// an ordering that includes NaN and distinguishes cohorts, use `total_cmp`.
    fn eq(&self, other: &Decimal128) -> bool {
        d128_isEqual(self.core, other.core)
    }
}

impl Hash for Decimal128 {
    /// Feeds `hasher` so that values equal under `==` hash equal: every member of a cohort (`1.0`,
    /// `1.00`, `100E-2`) and both zeros hash alike. Every NaN, whatever its sign, payload or
    /// signaling bit, hashes alike, so the hash is a pure function of the value; a NaN still never
    /// compares equal under `==`.
    ///
    /// The hash is over the canonical key (WrapperLayer.md Section 4.2), never over the stored
    /// words.
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        d128_hashKey(self.core).hash(hasher);
    }
}

impl PartialOrd for Decimal128 {
    /// IEEE 754 less-than: `false` if either operand is NaN.
    fn partial_cmp(&self, other: &Decimal128) -> Option<Ordering> {
        let c = d128_cmp754Quiet(self.core, other.core);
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
    /// The sum of the operands, rounded ties-to-even, with no flag tracking.
    fn add(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_add_tte(self.core, rhs.core))
    }
}
impl Sub for Decimal128 {
    type Output = Decimal128;
    /// The difference of the operands, rounded ties-to-even, with no flag tracking.
    fn sub(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_subtract_tte(self.core, rhs.core))
    }
}
impl Mul for Decimal128 {
    type Output = Decimal128;
    /// The product of the operands, rounded ties-to-even, with no flag tracking.
    fn mul(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_multiply_tte(self.core, rhs.core))
    }
}
impl Div for Decimal128 {
    type Output = Decimal128;
    /// The quotient of the operands, rounded ties-to-even, with no flag tracking.
    fn div(self, rhs: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divide_tte(self.core, rhs.core))
    }
}
impl Rem for Decimal128 {
    type Output = Decimal128;
    /// The truncating remainder of `self / rhs` -- quotient truncated toward zero (`remainder_trunc`).
    fn rem(self, rhs: Decimal128) -> Decimal128 {
        self.remainder_trunc(rhs)
    }
}
impl Neg for Decimal128 {
    type Output = Decimal128;
    /// Bit-level negation: the operand with its sign flipped. Never rounds and raises no flags.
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
    /// Multiplies in place, rounded ties-to-even, with no flag tracking.
    fn mul_assign(&mut self, rhs: Decimal128) {
        *self = *self * rhs;
    }
}
impl DivAssign for Decimal128 {
    /// Divides in place, rounded ties-to-even, with no flag tracking.
    fn div_assign(&mut self, rhs: Decimal128) {
        *self = *self / rhs;
    }
}

// MARK: - Bare arithmetic methods (§4.1, §11). The bare ties-to-even form is the
// operator above (for add/sub/mul/div); these are the bare forms of the ops with
// no operator (ties-to-even, quiet). The rounding/context forms live on
// `Rounding` / `DecimalContext` as receivers (modifier-as-receiver) — see
// `rounding.rs`, `context.rs`, and `math.rs`.

impl Decimal128 {
    /// `self * a + b` computed with a single rounding (ties-to-even).
    pub fn mul_add(self, a: Decimal128, b: Decimal128) -> Decimal128 {
        // Matches `f64::mul_add` (`self` is a factor): the operand order follows the
        // std `mul_add(self, a, b) = self*a + b`.
        Decimal128::from_core(d128_fma_tte(self.core, a.core, b.core))
    }

    /// The truncating remainder of `self / other` -- quotient truncated toward zero (fmod / C `%`
    /// semantics).
    pub fn remainder_trunc(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderTrunc(self.core, other.core))
    }

    /// The IEEE 754 near remainder of `self / other` -- quotient rounded to nearest, ties to even.
    pub fn remainder_near(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_remainderNear(self.core, other.core))
    }

    /// The integer part of `self / other`, truncated toward zero (IEEE 754 `divideInteger` / GDAS
    /// divide-integer), rounded ties-to-even.
    pub fn integer_divided_by(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_divideInteger(self.core, other.core))
    }

    /// The adjusted (scientific) exponent of this value as a `Decimal128` (IEEE 754 `logB`):
    /// `floor(log10|self|)` for finite nonzero values, `-inf` for zero, `+inf` for infinity, NaN
    /// for NaN.
    pub fn log_b(self) -> Decimal128 {
        Decimal128::from_core(d128_logB_ctxnull(self.core, None))
    }

    /// This value multiplied by `10^n` by adjusting the exponent (IEEE `scaleB`), without changing
    /// the coefficient when it stays in range.
    pub fn scale_b(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_scaleB_ctxnull(self.core, n, None))
    }

    /// This value re-expressed to have the same quantum (exponent) as `other`, rounding the
    /// coefficient as needed (IEEE `quantize`).
    pub fn quantized_to(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_quantize_tte(self.core, other.core))
    }

    /// The least representable value greater than this one (IEEE `nextUp`).
    pub fn next_up(self) -> Decimal128 {
        Decimal128::from_core(d128_nextUp_ctxnull(self.core, None))
    }
    /// The greatest representable value less than this one (IEEE `nextDown`).
    pub fn next_down(self) -> Decimal128 {
        Decimal128::from_core(d128_nextDown_ctxnull(self.core, None))
    }

    /// This value with all trailing decimal zeros removed from the coefficient (exponent raised to
    /// match), preserving the numeric value (IEEE 754 `stripTrailingZeros`). Zeros collapse to
    /// canonical `0E+0`.
    pub fn stripping_trailing_zeros(self) -> Decimal128 {
        Decimal128::from_core(d128_stripTrailingZeros(self.core, 99))
    }

    /// This value rounded to an integral (no fractional digits), ties-to-even, quiet -- raises no
    /// flags. For a different direction use a `Rounding` value's `round_to_integral`; for flag
    /// tracking use `DecimalContext::round_to_integral`.
    pub fn round_ties_even(self) -> Decimal128 {
        // Unlike `f64::round` (ties away from zero), the decimal default is
        // ties-to-even, matching IEEE 754 decimal.
        Decimal128::from_core(d128_roundToIntegralTiesToEven(self.core))
    }
}

// MARK: - Classification, sign, quantum (§4.4, §4.9). Predicates are quiet.

impl Decimal128 {
    /// `true` if this value is a quiet or signaling NaN.
    pub fn is_nan(self) -> bool {
        d128_isNaN(self.core)
    }
    /// `true` if this value is a signaling NaN.
    pub fn is_signaling_nan(self) -> bool {
        d128_isSignaling(self.core)
    }
    /// `true` if this value is finite (neither infinite nor NaN).
    pub fn is_finite(self) -> bool {
        d128_isFinite(self.core)
    }
    /// `true` if this value is positive or negative infinity.
    pub fn is_infinite(self) -> bool {
        d128_isInfinite(self.core)
    }
    /// `true` if this value is positive or negative zero.
    pub fn is_zero(self) -> bool {
        d128_isZero(self.core)
    }
    /// `true` if this value is finite, nonzero, and not subnormal.
    pub fn is_normal(self) -> bool {
        d128_isNormal(self.core)
    }
    /// `true` if this value is finite, nonzero, and below the normal range (reduced precision).
    pub fn is_subnormal(self) -> bool {
        d128_isSubnormal(self.core)
    }
    /// `true` if this value is in canonical encoding (always `true` for the library's internal
    /// representation).
    pub fn is_canonical(self) -> bool {
        d128_isCanonical(self.core)
    }

    /// `true` if the sign of this value is negative. NaN and zero carry a sign like any other value.
    pub fn is_sign_negative(self) -> bool {
        // Matches `f64::is_sign_negative`.
        d128_signFlag(self.core)
    }
    /// `true` if the sign of this value is positive. NaN and zero carry a sign like any other value.
    pub fn is_sign_positive(self) -> bool {
        !d128_signFlag(self.core)
    }

    /// The IEEE 754 class of this value.
    pub fn classify(self) -> DecimalClass {
        DecimalClass::from_code(d128_ieeeClass(self.core))
    }

    /// The magnitude (absolute value).
    pub fn abs(self) -> Decimal128 {
        // Bit-level (clears the sign bit), matching `f64::abs` (Section 4.4).
        Decimal128::from_core(d128_abs(self.core))
    }

    /// Flips the sign of this value in place (bit-level negation).
    pub fn negate(&mut self) {
        *self = -*self;
    }

    /// `true` if this value and `other` already share the same quantum (exponent).
    pub fn has_same_quantum(self, other: Decimal128) -> bool {
        d128_isSameQuantum(self.core, other.core)
    }

    /// This value's quantum exponent `q` (its quantum is `1 * 10^q`), with no flag tracking.
    /// NaN/infinite operands return an unspecified sentinel; use `DecimalContext::quantum_exponent`
    /// to capture `INVALID_OPERATION`.
    pub fn quantum_exponent(self) -> i64 {
        d128_quantumInt_ctxnull(self.core, None)
    }
}

// MARK: - Integer conversion (§4.8, §11). Three separable concerns, kept
// distinct — and, unlike the old model, with no *silent* conversion. (a) The
// range guards `fits_i64` / `fits_u64` below. (b) The fallible-exact value
// conversions `TryFrom<Decimal128>` for `i64` / `u64` (further down) — the
// honest replacement for the removed silent bare `to_int64()`. (c) The directed
// (no-flag) `Rounding` forms and the flag-tracking `DecimalContext` forms,
// unchanged.

impl Decimal128 {
    /// `true` if this value is finite and lies in `i64::MIN...Int64.max` -- the
    /// rounding-independent guarantee that an `i64` conversion under any direction cannot overflow.
    /// This is a *range* test only; it does not check integrality (`3.7` fits). NaN and infinity
    /// are `false`.
    pub fn fits_i64(&self) -> bool {
        d128_fitsInt64(self.core)
    }

    /// `true` if this value is finite, non-negative in value, and lies in `0...UInt64.max`. `-0`
    /// fits (it converts to `0`); a negative nonzero value does not. Like `fits_i64`, a range test
    /// only -- it does not check integrality. NaN and infinity are `false`.
    pub fn fits_u64(&self) -> bool {
        d128_fitsUInt64(self.core)
    }
}

/// The error returned by the fallible-exact `TryFrom<Decimal128>` integer
/// conversions when the value is not an exact integer in the target range -- a
/// fractional part, an out-of-range magnitude, NaN, or infinity. Like
/// [`core::num::TryFromIntError`], it carries no detail: the failure is
/// unconditional and the caller already knows what it attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TryFromDecimalError(());

impl core::fmt::Display for TryFromDecimalError {
    /// Writes the message `Decimal128 value is not an exact integer in range`.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Decimal128 value is not an exact integer in range")
    }
}

impl core::error::Error for TryFromDecimalError {}

/// Fallible-exact conversion (Section 4.8b): yields the `i64` only when `d` is an
/// *exact integer* in range, and [`Err`] otherwise -- a fractional part, an
/// out-of-range magnitude, NaN, or infinity all fail. There is no truncation or
/// clamping. To round a fraction use a directed [`Rounding`]/[`DecimalContext`]
/// form; to test range only use [`Decimal128::fits_i64`].
impl TryFrom<Decimal128> for i64 {
    type Error = TryFromDecimalError;

    /// Converts the value to `i64` only when it is an *exact integer* in range, returning an `Err`
    /// otherwise. A fractional part, NaN, infinity, or out-of-range magnitude all yield an `Err` --
    /// there is no truncation or clamping. To round a fraction, use a directed
    /// `Rounding`/`DecimalContext` form; to test range only, use `fits_i64`.
    fn try_from(d: Decimal128) -> Result<i64, TryFromDecimalError> {
        // Integrality gate: `d` equals its own toward-zero truncation. False for
        // any fraction and for NaN; infinity passes here but is caught by the
        // range guard below.
        if !d128_isEqual(d.core, d128_roundToIntegralTowardZero(d.core)) {
            return Err(TryFromDecimalError(()));
        }
        if !d128_fitsInt64(d.core) {
            return Err(TryFromDecimalError(()));
        }
        // Integral and in range → toward-zero extraction is exact.
        Ok(d128_toInt64TowardZero_ctxnull(d.core, None))
    }
}

/// Fallible-exact conversion (Section 4.8b): yields the `u64` only when `d` is an
/// *exact integer* in range, and [`Err`] otherwise -- a fractional part, a
/// negative nonzero value, an out-of-range magnitude, NaN, or infinity all fail.
/// `-0` converts to `0`. No truncation or clamping; to test range only use
/// [`Decimal128::fits_u64`].
impl TryFrom<Decimal128> for u64 {
    type Error = TryFromDecimalError;

    /// Converts the value to `u64` only when it is an *exact integer* in range, returning an `Err`
    /// otherwise. A fractional part, negative nonzero value, NaN, infinity, or out-of-range
    /// magnitude all yield an `Err` -- no truncation or clamping. `-0` converts to `0`. To test
    /// range only, use `fits_u64`.
    fn try_from(d: Decimal128) -> Result<u64, TryFromDecimalError> {
        if !d128_isEqual(d.core, d128_roundToIntegralTowardZero(d.core)) {
            return Err(TryFromDecimalError(()));
        }
        if !d128_fitsUInt64(d.core) {
            return Err(TryFromDecimalError(()));
        }
        Ok(d128_toUInt64TowardZero_ctxnull(d.core, None))
    }
}

// MARK: - Static min/max (§2.1, §11). All bare statics on the value: the
// propagate forms (NaN-propagating) and the `_number` forms (NaN-ignoring). Both
// families also have flag-tracking context forms on [`DecimalContext`] as
// receiver methods (`ctx.minimum`/`maximum`/… and `ctx.minimum_number`/…): the
// `_ctx` core entries exist for both, and the propagate forms signal
// `invalidOperation` on a signaling-NaN operand identically to the `_number`
// forms — the two families differ only in quiet-NaN handling.

impl Decimal128 {
    /// The lesser of `x` and `y`; NaN if either is NaN.
    pub fn minimum(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimum(x.core, y.core))
    }
    /// The greater of `x` and `y`; NaN if either is NaN.
    pub fn maximum(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximum(x.core, y.core))
    }
    /// The operand with the lesser magnitude (NaN if either is NaN).
    pub fn minimum_magnitude(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitude(x.core, y.core))
    }
    /// The operand with the greater magnitude (NaN if either is NaN).
    pub fn maximum_magnitude(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitude(x.core, y.core))
    }

    /// The lesser of `x` and `y`, ignoring a single NaN operand.
    pub fn minimum_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumNumber(x.core, y.core))
    }
    /// The greater of `x` and `y`, ignoring a single NaN operand.
    pub fn maximum_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumNumber(x.core, y.core))
    }
    /// The lesser-magnitude operand, ignoring a single NaN operand.
    pub fn minimum_magnitude_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_minimumMagnitudeNumber(x.core, y.core))
    }
    /// The greater-magnitude operand, ignoring a single NaN operand.
    pub fn maximum_magnitude_number(x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_maximumMagnitudeNumber(x.core, y.core))
    }
}
