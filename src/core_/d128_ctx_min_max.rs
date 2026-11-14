// Context-aware IEEE 754-2019 §5.3.1 min/max. Each thin forwarder records
// `invalidOperation` on `ctx` when either operand is a signaling NaN (the flag
// the quiet forms route to a process-wide sink), then returns the quiet result
// (a quieted NaN per IEEE). Transliterated from Swift D128CtxMinMax.

use super::*;

pub(crate) fn d128_minimum_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_minimum(x, y)
}
pub(crate) fn d128_maximum_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_maximum(x, y)
}
pub(crate) fn d128_minimumNumber_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_minimumNumber(x, y)
}
pub(crate) fn d128_maximumNumber_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_maximumNumber(x, y)
}
pub(crate) fn d128_minimumMagnitude_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_minimumMagnitude(x, y)
}
pub(crate) fn d128_maximumMagnitude_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_maximumMagnitude(x, y)
}
pub(crate) fn d128_minimumMagnitudeNumber_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_minimumMagnitudeNumber(x, y)
}
pub(crate) fn d128_maximumMagnitudeNumber_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    if d128_isSNAN(x) || d128_isSNAN(y) {
        ctx.set_exception(Exception754::INVALID_OPERATION);
    }
    d128_maximumMagnitudeNumber(x, y)
}
