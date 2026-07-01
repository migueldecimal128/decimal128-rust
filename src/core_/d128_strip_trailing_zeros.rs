// IEEE 754-2019 §5.3.3 stripTrailingZeros: remove trailing decimal zeros from a
// finite coefficient, raising qExp correspondingly. The numeric value is
// unchanged; only the cohort representation differs.

use super::context::{Context, ctxNanOperand1_ctxnull};
use super::d128::{
    D128, d128_hi49, d128_isINF, d128_isNAN, d128_isZER, d128_qExp, d128_signFlag, d128_zero,
    decimalFNZ_64x64,
};
use crate::primitive::strip_s128sc_128;

pub(crate) fn d128_stripTrailingZeros(x: D128, maxToStrip: i64) -> D128 {
    return stripTrailingZerosImpl(x, maxToStrip, None);
}

pub(crate) fn d128_stripTrailingZeros_ctx(x: D128, maxToStrip: i64, ctx: &Context) -> D128 {
    return stripTrailingZerosImpl(x, maxToStrip, Some(ctx));
}

fn stripTrailingZerosImpl(x: D128, maxToStrip: i64, _ctxnull: Option<&Context>) -> D128 {
    if (d128_isNAN(x)) {
        return ctxNanOperand1_ctxnull(None, x);
    }
    if (d128_isINF(x)) {
        return x;
    }
    if (d128_isZER(x)) {
        return d128_zero(d128_signFlag(x), 0);
    }
    if (maxToStrip <= 0) {
        return x;
    }
    let x_q = d128_qExp(x);
    let effective_max = maxToStrip.min(6111 - x_q);
    if (effective_max <= 0) {
        return x;
    }
    let ss = strip_s128sc_128(x.ubdLo64, d128_hi49(x), effective_max);
    if (ss.stripCount == 0) {
        return x;
    }
    return decimalFNZ_64x64(
        d128_signFlag(x),
        x_q + ss.stripCount,
        ss.stripped128().dw0(),
        ss.stripped128().dw1(),
    );
}
