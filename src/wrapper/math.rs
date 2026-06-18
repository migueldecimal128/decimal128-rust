//! Elementary functions on `Decimal128` (`WrapperLayer.md §2.1`). Each is bare
//! (ties-to-even, quiet) plus a `_context` form; the engine exposes these only
//! with a context, so there is no standalone `rounding:` variant (§4.1). The
//! results are irrational, hence inexact (the bare forms still raise no flags).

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
    pub fn square_root_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_sqrt_ctx(self.core(), context.core()))
    }

    /// e^self.
    pub fn exp(self) -> Decimal128 {
        Decimal128::from_core(d128_exp_tte(self.core()))
    }
    pub fn exp_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_exp_ctx(self.core(), context.core()))
    }

    /// 10^self.
    pub fn exp10(self) -> Decimal128 {
        Decimal128::from_core(d128_exp10_tte(self.core()))
    }
    pub fn exp10_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_exp10_ctx(self.core(), context.core()))
    }

    /// Natural logarithm.
    pub fn ln(self) -> Decimal128 {
        Decimal128::from_core(d128_ln_tte(self.core()))
    }
    pub fn ln_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_ln_ctx(self.core(), context.core()))
    }

    /// Base-10 logarithm.
    pub fn log10(self) -> Decimal128 {
        Decimal128::from_core(d128_log10_tte(self.core()))
    }
    pub fn log10_context(self, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_log10_ctx(self.core(), context.core()))
    }

    /// self raised to the power `exponent` (`pow`).
    pub fn raised_to(self, exponent: Decimal128) -> Decimal128 {
        Decimal128::from_core(d128_pow_tte(self.core(), exponent.core()))
    }
    pub fn raised_to_context(self, exponent: Decimal128, context: &DecimalContext) -> Decimal128 {
        Decimal128::from_core(d128_pow_ctx(self.core(), exponent.core(), context.core()))
    }
}
