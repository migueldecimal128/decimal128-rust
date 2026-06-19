//! Elementary functions on `Decimal128` (`WrapperLayer.md §2.1`). Bare
//! (ties-to-even, quiet) forms stay on `Decimal128`; the engine exposes these
//! only with a context, so there is no `Rounding` (directed, no-flag) variant —
//! the flag-tracking forms live on `DecimalContext` as receiver methods
//! (modifier-as-receiver, §11). The results are irrational, hence inexact (the
//! bare forms still raise no flags).

use super::{Decimal128, DecimalContext};
use crate::core_::{
    d128_exp_ctx, d128_exp_tte, d128_exp10_ctx, d128_exp10_tte, d128_ln_ctx, d128_ln_tte,
    d128_log10_ctx, d128_log10_tte, d128_pow_ctx, d128_pow_tte, d128_sqrt_ctx, d128_sqrt_tte,
};

impl Decimal128 {
    /// √self.
    pub fn square_root(self) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_tte(self.core()))
    }

    /// e^self.
    pub fn exp(self) -> Decimal128 {
        Decimal128::from_core(d128_exp_tte(self.core()))
    }

    /// 10^self.
    pub fn exp10(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10_tte(self.core()))
    }

    /// Natural logarithm.
    pub fn ln(self) -> Decimal128 {
        Decimal128::from_core(d128_ln_tte(self.core()))
    }

    /// Base-10 logarithm.
    pub fn log10(self) -> Decimal128 {
        Decimal128::from_core(d128_log10_tte(self.core()))
    }

    /// self raised to the power `exponent` (`pow`).
    pub fn raised_to(self, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_tte(self.core(), exponent.core()))
    }
}

// MARK: - Context-receiver computational operations (modifier-as-receiver, §11).
//
// The flag-tracking counterparts of the bare methods above: the context is the
// receiver, the operand(s) are parameters, rounding is `self.rounding()`, and
// raised flags accumulate into `self`.

impl DecimalContext {
    /// The square root of `x`, rounded and flag-tracked through this context.
    pub fn square_root(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_ctx(x.core(), self.core()))
    }

    /// `e^x`, flag-tracked through this context.
    pub fn exp(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp_ctx(x.core(), self.core()))
    }

    /// `10^x`, flag-tracked through this context.
    pub fn exp10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_exp10_ctx(x.core(), self.core()))
    }

    /// `ln x`, flag-tracked through this context.
    pub fn ln(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_ln_ctx(x.core(), self.core()))
    }

    /// `log₁₀ x`, flag-tracked through this context.
    pub fn log10(&self, x: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_log10_ctx(x.core(), self.core()))
    }

    /// `x` raised to the power `exponent` (`pow`), flag-tracked through this
    /// context.
    pub fn raised_to(&self, x: Decimal128, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_ctx(x.core(), exponent.core(), self.core()))
    }
}
