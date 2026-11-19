//! Elementary functions on `Decimal128` (`WrapperLayer.md §2.1`), at all three
//! rung levels: the bare (ties-to-even, quiet) forms on `Decimal128`; the
//! directed (no-flag) forms on `Rounding`; and the flag-tracking forms on
//! `DecimalContext` as receiver methods (modifier-as-receiver, §11). The
//! transcendental results are irrational, hence inexact (the bare forms still
//! raise no flags).

use super::{Decimal128, DecimalContext, Rounding};
use crate::core_::{
    d128_compound_ctx, d128_compound_rnd, d128_compound_tte, d128_exp_ctx, d128_exp_rnd,
    d128_exp_tte, d128_exp10_ctx, d128_exp10_rnd, d128_exp10_tte, d128_exp10m1_ctx,
    d128_exp10m1_rnd, d128_exp10m1_tte, d128_expm1_ctx, d128_expm1_rnd, d128_expm1_tte,
    d128_fma_rnd, d128_ln_ctx, d128_ln_rnd, d128_ln_tte, d128_lnp1_ctx, d128_lnp1_rnd,
    d128_lnp1_tte, d128_log2p1_ctx, d128_log2p1_rnd, d128_log2p1_tte, d128_log10_ctx,
    d128_log10_rnd, d128_log10_tte, d128_log10p1_ctx, d128_log10p1_rnd, d128_log10p1_tte,
    d128_pow_ctx, d128_pow_rnd, d128_pow_tte, d128_pown_ctx, d128_pown_rnd, d128_pown_tte,
    d128_rootn_ctx, d128_rootn_rnd, d128_rootn_tte, d128_sqrt_ctx, d128_sqrt_rnd, d128_sqrt_tte,
    d128_square_ctx, d128_square_rnd, d128_square_tte,
};

impl Decimal128 {
    /// The square root, rounded ties-to-even.
    pub fn sqrt(self) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_tte(self.core()))
    }

    /// e raised to this value (`e^x`), rounded ties-to-even. Correctly rounded, except that for
    /// arguments very close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp
    /// off, almost always in a directed rounding mode (CrossPlatformArchitecture.md,
    /// "Transcendental accuracy").
    pub fn exp(self) -> Decimal128 {
        Decimal128::from_core(d128_exp_tte(self.core()))
    }

    /// 10 raised to this value (`10^x`), rounded ties-to-even. Correctly rounded, except that for
    /// arguments very close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp
    /// off, almost always in a directed rounding mode (CrossPlatformArchitecture.md,
    /// "Transcendental accuracy").
    pub fn exp10(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10_tte(self.core()))
    }

    /// The natural logarithm (`ln x`), rounded ties-to-even. Correctly rounded, except that for
    /// arguments very close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp
    /// off, almost always in a directed rounding mode (CrossPlatformArchitecture.md,
    /// "Transcendental accuracy").
    pub fn ln(self) -> Decimal128 {
        Decimal128::from_core(d128_ln_tte(self.core()))
    }

    /// The base-10 logarithm (`log10 x`), rounded ties-to-even. Correctly rounded, except that for
    /// arguments very close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp
    /// off, almost always in a directed rounding mode (CrossPlatformArchitecture.md,
    /// "Transcendental accuracy").
    pub fn log10(self) -> Decimal128 {
        Decimal128::from_core(d128_log10_tte(self.core()))
    }

    /// The natural logarithm of one plus this value (`ln(1 + x)`), accurate for x near 0 where
    /// computing `ln` of `1 + x` would lose digits, rounded ties-to-even (IEEE 754 `logp1`).
    /// Correctly rounded, except that a result very close to a rounding boundary can be 1 ulp off
    /// in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental accuracy";
    /// LogP1ExpM1WorkOrder.md).
    pub fn ln_p1(self) -> Decimal128 {
        Decimal128::from_core(d128_lnp1_tte(self.core()))
    }

    /// The base-2 logarithm of one plus this value (`log2(1 + x)`), rounded ties-to-even (IEEE 754
    /// `log2p1`). Correctly rounded, except that a result very close to a rounding boundary can be
    /// 1 ulp off in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log2_p1(self) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_tte(self.core()))
    }

    /// The base-10 logarithm of one plus this value (`log10(1 + x)`), rounded ties-to-even (IEEE
    /// 754 `log10p1`). Correctly rounded, except that a result very close to a rounding boundary
    /// can be 1 ulp off in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log10_p1(self) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_tte(self.core()))
    }

    /// `e` raised to this value, minus one (`e^x - 1`), accurate for x near 0 where computing
    /// `exp(x) - 1` would cancel, rounded ties-to-even (IEEE 754 `expm1`). Correctly rounded,
    /// except that a result very close to a rounding boundary can be 1 ulp off in a directed
    /// rounding mode (CrossPlatformArchitecture.md, "Transcendental accuracy";
    /// LogP1ExpM1WorkOrder.md).
    pub fn exp_m1(self) -> Decimal128 {
        Decimal128::from_core(d128_expm1_tte(self.core()))
    }

    /// 10 raised to this value, minus one (`10^x - 1`), rounded ties-to-even (IEEE 754 `exp10m1`).
    /// Correctly rounded, except that a result very close to a rounding boundary can be 1 ulp off
    /// in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental accuracy";
    /// LogP1ExpM1WorkOrder.md).
    pub fn exp10_m1(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_tte(self.core()))
    }

    /// This value raised to the decimal power `exponent` (`self^exponent`), rounded ties-to-even
    /// (IEEE 754 `pow`). A negative base with a non-integer exponent yields NaN
    /// (`INVALID_OPERATION`). Correctly rounded, except that for arguments very close to 1 (for
    /// `exp` and `exp10`, very close to 0) the result can be 1 ulp off, almost always in a directed
    /// rounding mode (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn powf(self, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_tte(self.core(), exponent.core()))
    }

    /// This value squared (`self * self`), rounded ties-to-even.
    pub fn squared(self) -> Decimal128 {
        Decimal128::from_core(d128_square_tte(self.core()))
    }

    /// This value raised to the integer power `n` (`self^n`), rounded ties-to-even (IEEE 754
    /// `pown`). Correctly rounded, except that for arguments very close to 1 (for `exp` and
    /// `exp10`, very close to 0) the result can be 1 ulp off, almost always in a directed rounding
    /// mode (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn raised_to_int(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_tte(self.core(), n))
    }

    /// The `n`th root of this value (`self^(1/n)`), rounded ties-to-even (IEEE 754 `rootn`). An
    /// even-degree root of a negative value yields NaN (`INVALID_OPERATION`); `n` must be non-zero.
    /// Correctly rounded, except that for arguments very close to 1 (for `exp` and `exp10`, very
    /// close to 0) the result can be 1 ulp off, almost always in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn nth_root(self, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_tte(self.core(), n))
    }

    /// `(1 + self)` raised to the integer power `n` (IEEE 754 `compound`), rounded ties-to-even --
    /// the compound growth of a rate `self` over `n` periods. `self` must be >= -1 (else NaN,
    /// `INVALID_OPERATION`).
    pub fn compounded(self, n: i64) -> Decimal128 {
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
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn exp(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp_ctx(x.core(), self.core()))
    }

    /// `10^x`, flag-tracked through this context.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn exp10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10_ctx(x.core(), self.core()))
    }

    /// `ln x`, flag-tracked through this context.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn ln(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_ln_ctx(x.core(), self.core()))
    }

    /// `log10 x`, flag-tracked through this context. Correctly rounded, except that for arguments
    /// very close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp off, almost
    /// always in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn log10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10_ctx(x.core(), self.core()))
    }

    /// `ln(1 + x)`, flag-tracked through this context. Correctly rounded, except that a result very
    /// close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn ln_p1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_lnp1_ctx(x.core(), self.core()))
    }

    /// `log2(1 + x)`, flag-tracked through this context. Correctly rounded, except that a result
    /// very close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log2_p1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_ctx(x.core(), self.core()))
    }

    /// `log10(1 + x)`, flag-tracked through this context. Correctly rounded, except that a result
    /// very close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log10_p1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_ctx(x.core(), self.core()))
    }

    /// `e^x - 1`, flag-tracked through this context. Correctly rounded, except that a result very
    /// close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn exp_m1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_expm1_ctx(x.core(), self.core()))
    }

    /// `10^x - 1`, flag-tracked through this context. Correctly rounded, except that a result very
    /// close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn exp10_m1(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_ctx(x.core(), self.core()))
    }

    /// `x^exponent` for a decimal power `exponent` (IEEE 754 `pow`), flag-tracked. Correctly
    /// rounded, except that for arguments very close to 1 (for `exp` and `exp10`, very close to 0)
    /// the result can be 1 ulp off, almost always in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn powf(&self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_ctx(x.core(), exponent.core(), self.core()))
    }

    /// `x^2` (`x * x`), rounded and flag-tracked through this context.
    pub fn squared(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_square_ctx(x.core(), self.core()))
    }

    /// `x^n` for an integer power `n` (IEEE 754 `pown`), flag-tracked. Correctly rounded, except
    /// that for arguments very close to 1 (for `exp` and `exp10`, very close to 0) the result can
    /// be 1 ulp off, almost always in a directed rounding mode (CrossPlatformArchitecture.md,
    /// "Transcendental accuracy").
    pub fn raised_to_int(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_ctx(x.core(), n, self.core()))
    }

    /// The `n`th root of `x` (IEEE 754 `rootn`), flag-tracked.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn nth_root(&self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_ctx(x.core(), n, self.core()))
    }

    /// `(1 + x)^n` (IEEE 754 `compound`), flag-tracked.
    pub fn compounded(&self, x: Decimal128, n: i64) -> Decimal128 {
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
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn exp(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp_rnd(x.core(), self.to_core()))
    }

    /// `10^x`, rounded in this direction.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn exp10(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10_rnd(x.core(), self.to_core()))
    }

    /// `ln x`, rounded in this direction.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn ln(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_ln_rnd(x.core(), self.to_core()))
    }

    /// `log10 x`, rounded in this direction. Correctly rounded, except that for arguments very
    /// close to 1 (for `exp` and `exp10`, very close to 0) the result can be 1 ulp off, almost
    /// always in a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn log10(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10_rnd(x.core(), self.to_core()))
    }

    /// `ln(1 + x)`, rounded in this direction. Correctly rounded, except that a result very close
    /// to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn ln_p1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_lnp1_rnd(x.core(), self.to_core()))
    }

    /// `log2(1 + x)`, rounded in this direction. Correctly rounded, except that a result very close
    /// to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log2_p1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log2p1_rnd(x.core(), self.to_core()))
    }

    /// `log10(1 + x)`, rounded in this direction. Correctly rounded, except that a result very
    /// close to a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn log10_p1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10p1_rnd(x.core(), self.to_core()))
    }

    /// `e^x - 1`, rounded in this direction. Correctly rounded, except that a result very close to
    /// a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn exp_m1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_expm1_rnd(x.core(), self.to_core()))
    }

    /// `10^x - 1`, rounded in this direction. Correctly rounded, except that a result very close to
    /// a rounding boundary can be 1 ulp off in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy"; LogP1ExpM1WorkOrder.md).
    pub fn exp10_m1(self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10m1_rnd(x.core(), self.to_core()))
    }

    /// `x^exponent` for a decimal power `exponent` (IEEE 754 `pow`), rounded in this direction.
    /// Correctly rounded, except that for arguments very close to 1 (for `exp` and `exp10`, very
    /// close to 0) the result can be 1 ulp off, almost always in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn powf(self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_rnd(x.core(), exponent.core(), self.to_core()))
    }

    /// `x^n` for an integer power `n` (IEEE 754 `pown`), rounded in this direction. Correctly
    /// rounded, except that for arguments very close to 1 (for `exp` and `exp10`, very close to 0)
    /// the result can be 1 ulp off, almost always in a directed rounding mode
    /// (CrossPlatformArchitecture.md, "Transcendental accuracy").
    pub fn raised_to_int(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_pown_rnd(x.core(), n, self.to_core()))
    }

    /// The `n`th root of `x` (IEEE 754 `rootn`), rounded in this direction.
    ///
    /// Correctly rounded, except that for arguments very close to 1 (for `exp`
    /// and `exp10`, very close to 0) the result can be 1 ulp off, almost always in
    /// a directed rounding mode (CrossPlatformArchitecture.md, "Transcendental
    /// accuracy").
    pub fn nth_root(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_rootn_rnd(x.core(), n, self.to_core()))
    }

    /// `(1 + x)^n` (IEEE 754 `compound`), rounded in this direction.
    pub fn compounded(self, x: Decimal128, n: i64) -> Decimal128 {
        Decimal128::from_core(d128_compound_rnd(x.core(), n, self.to_core()))
    }
}
