// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! Elementary functions on `Decimal128` (`WrapperLayer.md §2.1`), at all three
//! rung levels: the bare (ties-to-even, quiet) forms on `Decimal128`; the
//! directed (no-flag) forms on `Rounding`; and the flag-tracking forms on
//! `DecimalContext` as receiver methods (modifier-as-receiver, §11). The
//! transcendental results are irrational, hence inexact (the bare forms still
//! raise no flags).

use super::{Decimal128, DecimalContext, Rounding};
use crate::core_::{
    d128_acos_ctx, d128_acos_rnd, d128_acos_tte, d128_acosPi_ctx, d128_acosPi_rnd, d128_acosPi_tte,
    d128_acosh_ctx, d128_acosh_rnd, d128_acosh_tte, d128_asin_ctx, d128_asin_rnd, d128_asin_tte,
    d128_asinPi_ctx, d128_asinPi_rnd, d128_asinPi_tte, d128_asinh_ctx, d128_asinh_rnd,
    d128_asinh_tte, d128_atan_ctx, d128_atan_rnd, d128_atan_tte, d128_atan2_ctx, d128_atan2_rnd,
    d128_atan2_tte, d128_atan2Pi_ctx, d128_atan2Pi_rnd, d128_atan2Pi_tte, d128_atanPi_ctx,
    d128_atanPi_rnd, d128_atanPi_tte, d128_atanh_ctx, d128_atanh_rnd, d128_atanh_tte,
    d128_compound_ctx, d128_compound_rnd, d128_compound_tte, d128_cos_ctx, d128_cos_rnd,
    d128_cos_tte, d128_cosPi_ctx, d128_cosPi_rnd, d128_cosPi_tte, d128_cosh_ctx, d128_cosh_rnd,
    d128_cosh_tte, d128_exp_ctx, d128_exp_rnd, d128_exp_tte, d128_exp2_ctx, d128_exp2_rnd,
    d128_exp2_tte, d128_exp2m1_ctx, d128_exp2m1_rnd, d128_exp2m1_tte, d128_exp10_ctx,
    d128_exp10_rnd, d128_exp10_tte, d128_exp10m1_ctx, d128_exp10m1_rnd, d128_exp10m1_tte,
    d128_expm1_ctx, d128_expm1_rnd, d128_expm1_tte, d128_fma_rnd, d128_hypot_ctx, d128_hypot_rnd,
    d128_hypot_tte, d128_log_ctx, d128_log_rnd, d128_log_tte, d128_log2_ctx, d128_log2_rnd,
    d128_log2_tte, d128_log2p1_ctx, d128_log2p1_rnd, d128_log2p1_tte, d128_log10_ctx,
    d128_log10_rnd, d128_log10_tte, d128_log10p1_ctx, d128_log10p1_rnd, d128_log10p1_tte,
    d128_logp1_ctx, d128_logp1_rnd, d128_logp1_tte, d128_pow_ctx, d128_pow_rnd, d128_pow_tte,
    d128_pown_ctx, d128_pown_rnd, d128_pown_tte, d128_powr_ctx, d128_powr_rnd, d128_powr_tte,
    d128_rSqrt_ctx, d128_rSqrt_rnd, d128_rSqrt_tte, d128_rootn_ctx, d128_rootn_rnd, d128_rootn_tte,
    d128_sin_ctx, d128_sin_rnd, d128_sin_tte, d128_sinPi_ctx, d128_sinPi_rnd, d128_sinPi_tte,
    d128_sinh_ctx, d128_sinh_rnd, d128_sinh_tte, d128_sqrt_ctx, d128_sqrt_rnd, d128_sqrt_tte,
    d128_square_ctx, d128_square_rnd, d128_square_tte, d128_tan_ctx, d128_tan_rnd, d128_tan_tte,
    d128_tanPi_ctx, d128_tanPi_rnd, d128_tanPi_tte, d128_tanh_ctx, d128_tanh_rnd, d128_tanh_tte,
};

impl Decimal128 {
    /// The square root, rounded ties-to-even.
    pub fn sqrt(self) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_tte(self.core()))
    }

    /// e raised to this value (`e^x`), rounded ties-to-even. Correctly rounded.
    pub fn exp(self) -> Decimal128 {
        Decimal128::from_core(d128_exp_tte(self.core()))
    }

    /// 2 raised to this value (`2^x`), rounded ties-to-even (IEEE 754 `exp2`). Correctly
    /// rounded; 2^n for an integer n is exact when 34 digits hold it.
    pub fn exp2(self) -> Decimal128 {
        Decimal128::from_core(d128_exp2_tte(self.core()))
    }

    /// 10 raised to this value (`10^x`), rounded ties-to-even. Correctly rounded.
    pub fn exp10(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10_tte(self.core()))
    }

    /// The natural logarithm (`ln x`), rounded ties-to-even. Correctly rounded.
    pub fn log(self) -> Decimal128 {
        Decimal128::from_core(d128_log_tte(self.core()))
    }

    /// The base-2 logarithm (`log2 x`), rounded ties-to-even (IEEE 754 `log2`). Correctly
    /// rounded; exact (k) for x = 2^k.
    pub fn log2(self) -> Decimal128 {
        Decimal128::from_core(d128_log2_tte(self.core()))
    }

    /// The base-10 logarithm (`log10 x`), rounded ties-to-even. Correctly rounded.
    pub fn log10(self) -> Decimal128 {
        Decimal128::from_core(d128_log10_tte(self.core()))
    }

    /// The natural logarithm of one plus this value (`ln(1 + x)`), accurate for x near 0 where
    /// computing `log` of `1 + x` would lose digits, rounded ties-to-even (IEEE 754 `logp1`).
    /// Correctly rounded.
    pub fn logp1(self) -> Decimal128 {
        Decimal128::from_core(d128_logp1_tte(self.core()))
    }

    /// The base-2 logarithm of one plus this value (`log2(1 + x)`), rounded ties-to-even (IEEE 754
    /// `log2p1`). Correctly rounded.
    pub fn log2p1(self) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_tte(self.core()))
    }

    /// The base-10 logarithm of one plus this value (`log10(1 + x)`), rounded ties-to-even (IEEE
    /// 754 `log10p1`). Correctly rounded.
    pub fn log10p1(self) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_tte(self.core()))
    }

    /// `e` raised to this value, minus one (`e^x - 1`), accurate for x near 0 where computing
    /// `exp(x) - 1` would cancel, rounded ties-to-even (IEEE 754 `expm1`). Correctly rounded.
    pub fn expm1(self) -> Decimal128 {
        Decimal128::from_core(d128_expm1_tte(self.core()))
    }

    /// 10 raised to this value, minus one (`10^x - 1`), rounded ties-to-even (IEEE 754 `exp10m1`).
    /// Correctly rounded.
    pub fn exp10m1(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_tte(self.core()))
    }

    /// 2 raised to this value, minus one (`2^x - 1`), rounded ties-to-even (IEEE 754 `exp2m1`).
    /// Correctly rounded.
    pub fn exp2m1(self) -> Decimal128 {
        Decimal128::from_core(d128_exp2m1_tte(self.core()))
    }

    /// The reciprocal square root (`1 / sqrt(x)`), rounded ties-to-even (IEEE 754 `rSqrt`).
    /// Correctly rounded; rSqrt(+-0) is +-infinity (`DIVISION_BY_ZERO`).
    #[allow(non_snake_case)]
    pub fn rSqrt(self) -> Decimal128 {
        Decimal128::from_core(d128_rSqrt_tte(self.core()))
    }

    /// `sqrt(self^2 + other^2)` without overflow or underflow in between, rounded ties-to-even
    /// (IEEE 754 `hypot`). Correctly rounded.
    pub fn hypot(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_hypot_tte(self.core(), other.core()))
    }

    /// The hyperbolic sine (IEEE 754 `sinh`), rounded ties-to-even. Correctly rounded.
    pub fn sinh(self) -> Decimal128 {
        Decimal128::from_core(d128_sinh_tte(self.core()))
    }

    /// The hyperbolic cosine (IEEE 754 `cosh`), rounded ties-to-even. Correctly rounded.
    pub fn cosh(self) -> Decimal128 {
        Decimal128::from_core(d128_cosh_tte(self.core()))
    }

    /// The hyperbolic tangent (IEEE 754 `tanh`), rounded ties-to-even. Correctly rounded.
    pub fn tanh(self) -> Decimal128 {
        Decimal128::from_core(d128_tanh_tte(self.core()))
    }

    /// The inverse hyperbolic sine (IEEE 754 `asinh`), rounded ties-to-even. Correctly rounded.
    pub fn asinh(self) -> Decimal128 {
        Decimal128::from_core(d128_asinh_tte(self.core()))
    }

    /// The inverse hyperbolic cosine (IEEE 754 `acosh`), rounded ties-to-even. Correctly rounded. NaN (`INVALID_OPERATION`) below 1.
    pub fn acosh(self) -> Decimal128 {
        Decimal128::from_core(d128_acosh_tte(self.core()))
    }

    /// The inverse hyperbolic tangent (IEEE 754 `atanh`), rounded ties-to-even. Correctly rounded. NaN (`INVALID_OPERATION`) outside [-1, 1]; +-infinity (`DIVISION_BY_ZERO`) at +-1.
    pub fn atanh(self) -> Decimal128 {
        Decimal128::from_core(d128_atanh_tte(self.core()))
    }

    /// The sine of this value in radians (IEEE 754 `sin`), rounded ties-to-even. Correctly rounded.
    /// NaN (`INVALID_OPERATION`) for an infinity.
    pub fn sin(self) -> Decimal128 {
        Decimal128::from_core(d128_sin_tte(self.core()))
    }

    /// The cosine of this value in radians (IEEE 754 `cos`), rounded ties-to-even. Correctly
    /// rounded. NaN (`INVALID_OPERATION`) for an infinity.
    pub fn cos(self) -> Decimal128 {
        Decimal128::from_core(d128_cos_tte(self.core()))
    }

    /// The tangent of this value in radians (IEEE 754 `tan`), rounded ties-to-even. Correctly
    /// rounded. NaN (`INVALID_OPERATION`) for an infinity.
    pub fn tan(self) -> Decimal128 {
        Decimal128::from_core(d128_tan_tte(self.core()))
    }

    /// The sine of pi times this value, this value in half-revolutions (IEEE 754 `sinPi`), rounded
    /// ties-to-even. Correctly rounded. NaN (`INVALID_OPERATION`) for an infinity.
    #[allow(non_snake_case)]
    pub fn sinPi(self) -> Decimal128 {
        Decimal128::from_core(d128_sinPi_tte(self.core()))
    }

    /// The cosine of pi times this value, this value in half-revolutions (IEEE 754 `cosPi`),
    /// rounded ties-to-even. Correctly rounded. NaN (`INVALID_OPERATION`) for an infinity.
    #[allow(non_snake_case)]
    pub fn cosPi(self) -> Decimal128 {
        Decimal128::from_core(d128_cosPi_tte(self.core()))
    }

    /// The tangent of pi times this value, this value in half-revolutions (IEEE 754 `tanPi`),
    /// rounded ties-to-even. Correctly rounded. NaN (`INVALID_OPERATION`) for an infinity;
    /// +-infinity (`DIVISION_BY_ZERO`) at the odd multiples of 1/2.
    #[allow(non_snake_case)]
    pub fn tanPi(self) -> Decimal128 {
        Decimal128::from_core(d128_tanPi_tte(self.core()))
    }

    /// The arcsine of this value, in radians (IEEE 754 `asin`), rounded ties-to-even. Correctly
    /// rounded. NaN (`INVALID_OPERATION`) outside [-1, 1].
    pub fn asin(self) -> Decimal128 {
        Decimal128::from_core(d128_asin_tte(self.core()))
    }

    /// The arccosine of this value, in radians (IEEE 754 `acos`), rounded ties-to-even. Correctly
    /// rounded. NaN (`INVALID_OPERATION`) outside [-1, 1].
    pub fn acos(self) -> Decimal128 {
        Decimal128::from_core(d128_acos_tte(self.core()))
    }

    /// The arctangent of this value, in radians (IEEE 754 `atan`), rounded ties-to-even. Correctly
    /// rounded.
    pub fn atan(self) -> Decimal128 {
        Decimal128::from_core(d128_atan_tte(self.core()))
    }

    /// The angle of the point (`other`, this value), in radians (IEEE 754 `atan2`), rounded ties-
    /// to-even: atan2(self, other) takes this value as y. Correctly rounded.
    pub fn atan2(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2_tte(self.core(), other.core()))
    }

    /// The arcsine of this value, in half-revolutions (IEEE 754 `asinPi`), rounded ties-to-even.
    /// Correctly rounded. NaN (`INVALID_OPERATION`) outside [-1, 1].
    #[allow(non_snake_case)]
    pub fn asinPi(self) -> Decimal128 {
        Decimal128::from_core(d128_asinPi_tte(self.core()))
    }

    /// The arccosine of this value, in half-revolutions (IEEE 754 `acosPi`), rounded ties-to-even.
    /// Correctly rounded. NaN (`INVALID_OPERATION`) outside [-1, 1].
    #[allow(non_snake_case)]
    pub fn acosPi(self) -> Decimal128 {
        Decimal128::from_core(d128_acosPi_tte(self.core()))
    }

    /// The arctangent of this value, in half-revolutions (IEEE 754 `atanPi`), rounded ties-to-even.
    /// Correctly rounded.
    #[allow(non_snake_case)]
    pub fn atanPi(self) -> Decimal128 {
        Decimal128::from_core(d128_atanPi_tte(self.core()))
    }

    /// The angle of the point (`other`, this value), in half-revolutions (IEEE 754 `atan2Pi`),
    /// rounded ties-to-even: atan2(self, other) takes this value as y. Correctly rounded.
    #[allow(non_snake_case)]
    pub fn atan2Pi(self, other: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2Pi_tte(self.core(), other.core()))
    }

    /// This value raised to the decimal power `exponent` (`self^exponent`), rounded ties-to-even
    /// (IEEE 754 `pow`). A negative base with a non-integer exponent yields NaN
    /// (`INVALID_OPERATION`). Correctly rounded.
    pub fn pow(self, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_tte(self.core(), exponent.core()))
    }

    /// This value raised to the decimal power `exponent` as `exp(exponent * ln(self))`, rounded
    /// ties-to-even (IEEE 754 `powr`): a negative base yields NaN (`INVALID_OPERATION`), and its
    /// special cases are its own (`powr(1, inf)`, `powr(0, 0)` and `powr(inf, 0)` are NaN).
    /// Correctly rounded.
    pub fn powr(self, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_powr_tte(self.core(), exponent.core()))
    }

    /// This value squared (`self * self`), rounded ties-to-even.
    pub fn squared(self) -> Decimal128 {
        Decimal128::from_core(d128_square_tte(self.core()))
    }

    /// This value raised to the integer power `n` (`self^n`), rounded ties-to-even (IEEE 754
    /// `pown`). Correctly rounded.
    pub fn pown(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_tte(self.core(), n))
    }

    /// The `n`th root of this value (`self^(1/n)`), rounded ties-to-even (IEEE 754 `rootn`). An
    /// even-degree root of a negative value yields NaN (`INVALID_OPERATION`); `n` must be non-zero.
    /// Correctly rounded.
    pub fn rootn(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_tte(self.core(), n))
    }

    /// `(1 + self)` raised to the integer power `n` (IEEE 754 `compound`), rounded ties-to-even --
    /// the compound growth of a rate `self` over `n` periods. `self` must be >= -1 (else NaN,
    /// `INVALID_OPERATION`).
    pub fn compound(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_compound_tte(self.core(), n))
    }
}

// MARK: - Context-receiver computational operations (modifier-as-receiver, §11).
//
// The flag-tracking counterparts of the bare methods above: the context is the
// receiver, the operand(s) are parameters, rounding is `self.rounding()`, and
// raised flags accumulate into `self`.

impl DecimalContext {
    /// The square root of `x`, rounded and flag-tracked through this context.
    pub fn sqrt(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_ctx(x.core(), self.core()))
    }

    /// `e^x`, flag-tracked through this context.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn exp(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp_ctx(x.core(), self.core()))
    }

    /// `10^x`, flag-tracked through this context.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn exp10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10_ctx(x.core(), self.core()))
    }

    /// `2^x`, flag-tracked through this context. Correctly rounded in every rounding direction.
    pub fn exp2(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp2_ctx(x.core(), self.core()))
    }

    /// `ln x`, flag-tracked through this context.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn log(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log_ctx(x.core(), self.core()))
    }

    /// `log10 x`, flag-tracked through this context. Correctly rounded in every rounding direction.
    pub fn log10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10_ctx(x.core(), self.core()))
    }

    /// `log2 x`, flag-tracked through this context. Correctly rounded in every rounding direction.
    pub fn log2(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2_ctx(x.core(), self.core()))
    }

    /// `ln(1 + x)`, flag-tracked through this context. Correctly rounded in every rounding
    /// direction.
    pub fn logp1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_logp1_ctx(x.core(), self.core()))
    }

    /// `log2(1 + x)`, flag-tracked through this context. Correctly rounded in every rounding
    /// direction.
    pub fn log2p1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_ctx(x.core(), self.core()))
    }

    /// `log10(1 + x)`, flag-tracked through this context. Correctly rounded in every rounding
    /// direction.
    pub fn log10p1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_ctx(x.core(), self.core()))
    }

    /// `e^x - 1`, flag-tracked through this context. Correctly rounded in every rounding direction.
    pub fn expm1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_expm1_ctx(x.core(), self.core()))
    }

    /// `10^x - 1`, flag-tracked through this context. Correctly rounded in every rounding
    /// direction.
    pub fn exp10m1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_ctx(x.core(), self.core()))
    }

    /// `2^x - 1`, flag-tracked through this context. Correctly rounded in every rounding
    /// direction.
    pub fn exp2m1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp2m1_ctx(x.core(), self.core()))
    }

    /// `1 / sqrt(x)` (IEEE 754 `rSqrt`), flag-tracked through this context. Correctly rounded
    /// in every rounding direction.
    #[allow(non_snake_case)]
    pub fn rSqrt(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_rSqrt_ctx(x.core(), self.core()))
    }

    /// `sqrt(x^2 + y^2)` (IEEE 754 `hypot`), flag-tracked through this context. Correctly
    /// rounded in every rounding direction.
    pub fn hypot(&self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_hypot_ctx(x.core(), y.core(), self.core()))
    }

    /// The hyperbolic sine of `x` (IEEE 754 `sinh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn sinh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sinh_ctx(x.core(), self.core()))
    }

    /// The hyperbolic cosine of `x` (IEEE 754 `cosh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn cosh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cosh_ctx(x.core(), self.core()))
    }

    /// The hyperbolic tangent of `x` (IEEE 754 `tanh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn tanh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tanh_ctx(x.core(), self.core()))
    }

    /// The inverse hyperbolic sine of `x` (IEEE 754 `asinh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn asinh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asinh_ctx(x.core(), self.core()))
    }

    /// The inverse hyperbolic cosine of `x` (IEEE 754 `acosh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn acosh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acosh_ctx(x.core(), self.core()))
    }

    /// The inverse hyperbolic tangent of `x` (IEEE 754 `atanh`), flag-tracked through this context. Correctly rounded in
    /// every rounding direction.
    pub fn atanh(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atanh_ctx(x.core(), self.core()))
    }

    /// The sine of `x` in radians (IEEE 754 `sin`), flag-tracked through this context. Correctly
    /// rounded in every rounding direction.
    pub fn sin(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sin_ctx(x.core(), self.core()))
    }

    /// The cosine of `x` in radians (IEEE 754 `cos`), flag-tracked through this context. Correctly
    /// rounded in every rounding direction.
    pub fn cos(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cos_ctx(x.core(), self.core()))
    }

    /// The tangent of `x` in radians (IEEE 754 `tan`), flag-tracked through this context. Correctly
    /// rounded in every rounding direction.
    pub fn tan(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tan_ctx(x.core(), self.core()))
    }

    /// The sine of pi times `x`, `x` in half-revolutions (IEEE 754 `sinPi`), flag-tracked through
    /// this context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn sinPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sinPi_ctx(x.core(), self.core()))
    }

    /// The cosine of pi times `x`, `x` in half-revolutions (IEEE 754 `cosPi`), flag-tracked through
    /// this context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn cosPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cosPi_ctx(x.core(), self.core()))
    }

    /// The tangent of pi times `x`, `x` in half-revolutions (IEEE 754 `tanPi`), flag-tracked
    /// through this context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn tanPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tanPi_ctx(x.core(), self.core()))
    }

    /// The arcsine of `x`, in radians (IEEE 754 `asin`), flag-tracked through this context.
    /// Correctly rounded in every rounding direction.
    pub fn asin(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asin_ctx(x.core(), self.core()))
    }

    /// The arccosine of `x`, in radians (IEEE 754 `acos`), flag-tracked through this context.
    /// Correctly rounded in every rounding direction.
    pub fn acos(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acos_ctx(x.core(), self.core()))
    }

    /// The arctangent of `x`, in radians (IEEE 754 `atan`), flag-tracked through this context.
    /// Correctly rounded in every rounding direction.
    pub fn atan(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan_ctx(x.core(), self.core()))
    }

    /// The angle of the point (`x`, `y`), in radians (IEEE 754 `atan2`), flag-tracked through this
    /// context. Correctly rounded in every rounding direction.
    pub fn atan2(&self, y: Decimal128, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2_ctx(y.core(), x.core(), self.core()))
    }

    /// The arcsine of `x`, in half-revolutions (IEEE 754 `asinPi`), flag-tracked through this
    /// context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn asinPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asinPi_ctx(x.core(), self.core()))
    }

    /// The arccosine of `x`, in half-revolutions (IEEE 754 `acosPi`), flag-tracked through this
    /// context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn acosPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acosPi_ctx(x.core(), self.core()))
    }

    /// The arctangent of `x`, in half-revolutions (IEEE 754 `atanPi`), flag-tracked through this
    /// context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn atanPi(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atanPi_ctx(x.core(), self.core()))
    }

    /// The angle of the point (`x`, `y`), in half-revolutions (IEEE 754 `atan2Pi`), flag-tracked
    /// through this context. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn atan2Pi(&self, y: Decimal128, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2Pi_ctx(y.core(), x.core(), self.core()))
    }

    /// `x^exponent` for a decimal power `exponent` (IEEE 754 `pow`), flag-tracked. Correctly
    /// rounded in every rounding direction.
    pub fn pow(&self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_ctx(x.core(), exponent.core(), self.core()))
    }

    /// `x^exponent` as `exp(exponent * ln(x))` (IEEE 754 `powr`), flag-tracked. Correctly
    /// rounded in every rounding direction.
    pub fn powr(&self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_powr_ctx(x.core(), exponent.core(), self.core()))
    }

    /// `x^2` (`x * x`), rounded and flag-tracked through this context.
    pub fn squared(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_square_ctx(x.core(), self.core()))
    }

    /// `x^n` for an integer power `n` (IEEE 754 `pown`), flag-tracked. Correctly rounded in every
    /// rounding direction.
    pub fn pown(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_ctx(x.core(), n, self.core()))
    }

    /// The `n`th root of `x` (IEEE 754 `rootn`), flag-tracked.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn rootn(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_ctx(x.core(), n, self.core()))
    }

    /// `(1 + x)^n` (IEEE 754 `compound`), flag-tracked.
    pub fn compound(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_compound_ctx(x.core(), n, self.core()))
    }
}

// MARK: - Directed (no-flag) computational operations on `Rounding` (§11).
//
// The rounding direction is the receiver, the operand(s) are parameters,
// rounding is `self`'s direction, and no flags are raised — the flag-free
// counterpart of the `DecimalContext` math above. The `_rnd` core rungs exist
// for the whole family.

impl Rounding {
    /// The square root of `x`, rounded in this direction.
    pub fn sqrt(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_rnd(x.core(), self.to_core()))
    }

    /// `a * b + c` (fused multiply-add) with a single rounding in this direction.
    pub fn fma(self, a: Decimal128, b: Decimal128, c: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_fma_rnd(a.core(), b.core(), c.core(), self.to_core()))
    }

    /// `x^2` (`x * x`), rounded in this direction.
    pub fn squared(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_square_rnd(x.core(), self.to_core()))
    }

    /// `e^x`, rounded in this direction.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn exp(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp_rnd(x.core(), self.to_core()))
    }

    /// `10^x`, rounded in this direction.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn exp10(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10_rnd(x.core(), self.to_core()))
    }

    /// `2^x`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn exp2(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp2_rnd(x.core(), self.to_core()))
    }

    /// `ln x`, rounded in this direction.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn log(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log_rnd(x.core(), self.to_core()))
    }

    /// `log10 x`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn log10(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10_rnd(x.core(), self.to_core()))
    }

    /// `log2 x`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn log2(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2_rnd(x.core(), self.to_core()))
    }

    /// `ln(1 + x)`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn logp1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_logp1_rnd(x.core(), self.to_core()))
    }

    /// `log2(1 + x)`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn log2p1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_rnd(x.core(), self.to_core()))
    }

    /// `log10(1 + x)`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn log10p1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_rnd(x.core(), self.to_core()))
    }

    /// `e^x - 1`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn expm1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_expm1_rnd(x.core(), self.to_core()))
    }

    /// `10^x - 1`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn exp10m1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_rnd(x.core(), self.to_core()))
    }

    /// `2^x - 1`, rounded in this direction. Correctly rounded in every rounding direction.
    pub fn exp2m1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp2m1_rnd(x.core(), self.to_core()))
    }

    /// `1 / sqrt(x)` (IEEE 754 `rSqrt`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    #[allow(non_snake_case)]
    pub fn rSqrt(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_rSqrt_rnd(x.core(), self.to_core()))
    }

    /// `sqrt(x^2 + y^2)` (IEEE 754 `hypot`), rounded in this direction. Correctly rounded in
    /// every rounding direction.
    pub fn hypot(self, x: Decimal128, y: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_hypot_rnd(x.core(), y.core(), self.to_core()))
    }

    /// The hyperbolic sine of `x` (IEEE 754 `sinh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn sinh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sinh_rnd(x.core(), self.to_core()))
    }

    /// The hyperbolic cosine of `x` (IEEE 754 `cosh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn cosh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cosh_rnd(x.core(), self.to_core()))
    }

    /// The hyperbolic tangent of `x` (IEEE 754 `tanh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn tanh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tanh_rnd(x.core(), self.to_core()))
    }

    /// The inverse hyperbolic sine of `x` (IEEE 754 `asinh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn asinh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asinh_rnd(x.core(), self.to_core()))
    }

    /// The inverse hyperbolic cosine of `x` (IEEE 754 `acosh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn acosh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acosh_rnd(x.core(), self.to_core()))
    }

    /// The inverse hyperbolic tangent of `x` (IEEE 754 `atanh`), rounded in this direction. Correctly rounded in every
    /// rounding direction.
    pub fn atanh(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atanh_rnd(x.core(), self.to_core()))
    }

    /// The sine of `x` in radians (IEEE 754 `sin`), rounded in this direction. Correctly rounded in
    /// every rounding direction.
    pub fn sin(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sin_rnd(x.core(), self.to_core()))
    }

    /// The cosine of `x` in radians (IEEE 754 `cos`), rounded in this direction. Correctly rounded
    /// in every rounding direction.
    pub fn cos(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cos_rnd(x.core(), self.to_core()))
    }

    /// The tangent of `x` in radians (IEEE 754 `tan`), rounded in this direction. Correctly rounded
    /// in every rounding direction.
    pub fn tan(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tan_rnd(x.core(), self.to_core()))
    }

    /// The sine of pi times `x`, `x` in half-revolutions (IEEE 754 `sinPi`), rounded in this
    /// direction. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn sinPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sinPi_rnd(x.core(), self.to_core()))
    }

    /// The cosine of pi times `x`, `x` in half-revolutions (IEEE 754 `cosPi`), rounded in this
    /// direction. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn cosPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_cosPi_rnd(x.core(), self.to_core()))
    }

    /// The tangent of pi times `x`, `x` in half-revolutions (IEEE 754 `tanPi`), rounded in this
    /// direction. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn tanPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_tanPi_rnd(x.core(), self.to_core()))
    }

    /// The arcsine of `x`, in radians (IEEE 754 `asin`), rounded in this direction. Correctly
    /// rounded in every rounding direction.
    pub fn asin(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asin_rnd(x.core(), self.to_core()))
    }

    /// The arccosine of `x`, in radians (IEEE 754 `acos`), rounded in this direction. Correctly
    /// rounded in every rounding direction.
    pub fn acos(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acos_rnd(x.core(), self.to_core()))
    }

    /// The arctangent of `x`, in radians (IEEE 754 `atan`), rounded in this direction. Correctly
    /// rounded in every rounding direction.
    pub fn atan(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan_rnd(x.core(), self.to_core()))
    }

    /// The angle of the point (`x`, `y`), in radians (IEEE 754 `atan2`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    pub fn atan2(self, y: Decimal128, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2_rnd(y.core(), x.core(), self.to_core()))
    }

    /// The arcsine of `x`, in half-revolutions (IEEE 754 `asinPi`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn asinPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_asinPi_rnd(x.core(), self.to_core()))
    }

    /// The arccosine of `x`, in half-revolutions (IEEE 754 `acosPi`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn acosPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_acosPi_rnd(x.core(), self.to_core()))
    }

    /// The arctangent of `x`, in half-revolutions (IEEE 754 `atanPi`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn atanPi(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atanPi_rnd(x.core(), self.to_core()))
    }

    /// The angle of the point (`x`, `y`), in half-revolutions (IEEE 754 `atan2Pi`), rounded in this
    /// direction. Correctly rounded in every rounding direction.
    #[allow(non_snake_case)]
    pub fn atan2Pi(self, y: Decimal128, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_atan2Pi_rnd(y.core(), x.core(), self.to_core()))
    }

    /// `x^exponent` for a decimal power `exponent` (IEEE 754 `pow`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    pub fn pow(self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_rnd(x.core(), exponent.core(), self.to_core()))
    }

    /// `x^exponent` as `exp(exponent * ln(x))` (IEEE 754 `powr`), rounded in this direction.
    /// Correctly rounded in every rounding direction.
    pub fn powr(self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_powr_rnd(x.core(), exponent.core(), self.to_core()))
    }

    /// `x^n` for an integer power `n` (IEEE 754 `pown`), rounded in this direction. Correctly
    /// rounded in every rounding direction.
    pub fn pown(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_rnd(x.core(), n, self.to_core()))
    }

    /// The `n`th root of `x` (IEEE 754 `rootn`), rounded in this direction.
    ///
    /// Correctly rounded in every rounding direction.
    pub fn rootn(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_rnd(x.core(), n, self.to_core()))
    }

    /// `(1 + x)^n` (IEEE 754 `compound`), rounded in this direction.
    pub fn compound(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_compound_rnd(x.core(), n, self.to_core()))
    }
}
