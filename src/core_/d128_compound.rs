// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 §9.2 compound(x, n) = (1+x)^n, Go's math/decimal Compound: the special
// cases and the exact powers decided from the coefficients, and the rest computed in
// multiple precision (multi_precision_elementary.rs) and rounded once, so that the
// results are Go's bit for bit under ties to even. Go rounds only to nearest with ties
// to even; the other rounding directions round the same 37 digits and sticky bit, which
// serve any direction. The flags are the port's: an x below -1 (and -inf) is an invalid
// operation, -1 to a negative power a division by zero, and the rounding signals
// inexact, overflow and underflow.
//
// In Rust: n is i64 and every value of it is valid: |n| is taken as u64
// (unsigned_abs), so n = i64::MIN needs no special case.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;

pub(crate) fn d128_compound_tte(x: D128, n: i64) -> D128 {
    d128_compound_rnd_ctxnull(x, n, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_compound_rnd(x: D128, n: i64, rnd: Round) -> D128 {
    d128_compound_rnd_ctxnull(x, n, rnd, None)
}
pub(crate) fn d128_compound_ctx(x: D128, n: i64, ctx: &Context) -> D128 {
    d128_compound_rnd_ctxnull(x, n, ctx.round, Some(ctx))
}

/// IEEE 754-2019 Section 9.2 compound(x, n) = (1 + x)^n for x >= -1 and integer
/// n: correctly rounded in every rounding direction.
pub(crate) fn d128_compound_rnd_ctxnull(
    x: D128,
    n: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_compound_rnd_ctxnull(x, n, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) {
        // compound(x, 0) is 1 for a quiet NaN (IEEE 754-2019 §9.2).
        if n == 0 && d128_isQuietNaN(x) {
            return d128_fromInt64(1);
        }
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }
    let dx = unpackedFromD128(x);
    let r = multiPrecisionCompound128(dx, n);
    match r.value.kind {
        UnpackedKind::NaN => ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::COMPOUND_X_LT_NEG_ONE,
            D128_QNAN0,
        ),
        UnpackedKind::Infinity => {
            if dx.kind == UnpackedKind::Finite {
                return ctxSignalDivByZero_ctxnull(ctxnull, false); // (1 + -1)^(n<0)
            }
            D128_POS_INFINITY // (1 + inf)^(n>0)
        }
        // The coefficient has 37 digits when sticky is set, so the rounding drops at least
        // three and the fraction below its last digit only breaks a tie among them.
        UnpackedKind::Finite => roundUnroundedResult_ctxnull(r, rounding, ctxnull),
    }
}
