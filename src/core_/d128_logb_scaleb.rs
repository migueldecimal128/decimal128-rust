// IEEE 754-2019 Section 5.3.3 logB and scaleB, Section 5.7.3 sameQuantum, the
// quantum-exponent query, and Section 5.3.2 quantize. logB(x) returns the adjusted
// (scientific) exponent of x as a D128 and signals divisionByZero on a zero; scaleB(x,
// n) returns x * 10^n. quantize is the one operation here with the _tte / _rnd / _ctx
// / _rnd_ctxnull ladder.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// Returns `logB(x)` -- the adjusted (scientific) exponent as a `D128`,
/// following IEEE 754-2019 Section 5.3.3.
///
/// | Input           | Result                                    |
/// |-----------------|-------------------------------------------|
/// | finite non-zero | `D128.from(sciExp)`                 |
/// | +/-0              | -inf, signals `divisionByZero`              |
/// | +/-inf              | +inf                                        |
/// | qNaN            | NaN (propagates, no flag)                 |
/// | sNaN            | NaN, signals `invalidOperation`           |
pub(crate) fn d128_logB_ctxnull(x: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isZER(x) {
        return ctxSignalDivByZero_ctxnull(ctxnull, true);
    }
    if d128_isFNZ(x) {
        return d128_fromInt64(d128_sciExp(x));
    }
    if d128_isINF(x) {
        return D128_POS_INFINITY;
    }
    ctxNanOperand1_ctxnull(ctxnull, x)
}

/// Returns `n * 10^qExp`: n is the signed coefficient and qExp the quantum
/// exponent, as a Parquet or SQL DECIMAL(p, s) value gives them with qExp = -s.
/// Every i64 fits in the 34-digit coefficient, so a qExp in -6176..6111 packs
/// the two fields exactly, keeping qExp as the quantum, and signals nothing. A
/// qExp outside that range gives `scaleB(n, qExp)`: the value rounded in ctx's
/// rounding direction (ties to even when ctxnull is `None`), with overflow,
/// underflow and inexact signaled as scaleB signals them. A zero n gives +0,
/// never -0.
#[inline(always)]
pub(crate) fn d128_fromInt64QExp_ctxnull(n: i64, qExp: i64, ctxnull: Option<&Context>) -> D128 {
    // Unsigned arithmetic, so i64::MIN gives the magnitude 2^63.
    let magnitude = n.unsigned_abs() as i64;
    let signBit = ((n < 0) as i64) << 49;
    if (-6176..=6111).contains(&qExp) {
        return D128::new(magnitude, (qExp << 50) | signBit);
    }
    d128_scaleB_ctxnull(D128::new(magnitude, signBit), qExp, ctxnull)
}

/// Returns `x * 10^pow10Delta`, rounded as needed within `ctx`.
///
/// Equivalent to IEEE 754-2019 Section 5.3.3 `scaleB`.
///
/// Infinities pass through unchanged; sNaNs signal `invalid_operation`.
pub(crate) fn d128_scaleB_ctxnull(x: D128, pow10Delta: i64, ctxnull: Option<&Context>) -> D128 {
    if d128_isFIN(x) {
        let pow10_delta_capped = i64::max(i64::min(pow10Delta, 100_000), -100_000);
        let q_new = d128_qExp(x) + pow10_delta_capped;
        let rounding = if let Some(c) = ctxnull {
            c.round
        } else {
            Round::ROUND_TIES_TO_EVEN
        };
        if rounding == Round::ROUND_05_UP {
            // Cold route: toward zero, then fix the last digit (round05_up.rs).
            let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
            let t = finalize_128_ctxnull(
                d128_signFlag(x),
                q_new,
                d128_u128(x),
                RESIDUE_EXACT,
                Round::ROUND_TOWARD_ZERO,
                Some(&tz),
            );
            return round05Up_finish_ctxnull(t, &tz, ctxnull);
        }
        return finalize_128_ctxnull(
            d128_signFlag(x),
            q_new,
            d128_u128(x),
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    if d128_isINF(x) {
        return x;
    }
    ctxNanOperand1_ctxnull(ctxnull, x)
}

/// Returns `true` if `x` and `other` share the same *quantum* (same
/// encoded exponent `qExp`), per IEEE 754-2019 Section 5.7.3.
///
/// Two values have the same quantum when their exponents are identical
/// after encoding, regardless of whether their numerical values are
/// equal. For non-finite values: two infinities share a quantum; a NaN
/// shares a quantum only with another NaN.
pub(crate) fn d128_isSameQuantum(x: D128, other: D128) -> bool {
    if d128_isFIN(x) {
        return d128_isFIN(other) && d128_qExp(x) == d128_qExp(other);
    }
    if d128_isINF(x) {
        return d128_isINF(other);
    }
    d128_isNAN(other)
}

/// The quantum (encoded exponent) of a finite x. A non-finite x signals
/// invalidOperation and returns the minimum integer as a sentinel.
pub(crate) fn d128_quantumInt_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    if d128_isFIN(x) {
        return d128_qExp(x);
    }
    let _ = ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::QUANTUM_OF_NON_FINITE, x);
    i64::MIN
}

/// Returns `x` rescaled to the quantum (encoded exponent) of `y`, per
/// IEEE 754-2019 Section 5.3.2 `quantize`.
///
/// The numerical value of `x` is rounded -- under `ctx`'s rounding -- to the
/// exponent of `y`, keeping the sign of `x`. Moving to a *finer* quantum
/// (`qExp(y) < qExp(x)`) appends zeros and is always exact; moving to
/// a *coarser* quantum rounds and may signal `inexact`.
///
/// | Inputs                          | Result                              |
/// |---------------------------------|-------------------------------------|
/// | both finite, fits in 34 digits  | value of `x` at `qExp(y)`           |
/// | both finite, needs > 34 digits  | NaN, signals `invalidOperation`     |
/// | both +/-inf                         | +/-inf with the sign of `x`             |
/// | exactly one +/-inf                  | NaN, signals `invalidOperation`     |
/// | any NaN                         | propagated NaN (sNaN => invalid)     |
///
/// `quantize` never signals `overflow` or `underflow`: the target exponent
/// comes from a valid operand, and the coefficient either shrinks (coarser)
/// or is checked against precision up front (finer).
///
/// `_rnd_ctxnull` is the canonical body (rounding as a value, sink optional);
/// the `_tte` / `_rnd` / `_ctx` rungs below forward into it -- the same factoring
/// as `d128_divide_*` (D128ArithDiv). `quantize` is the sole rounding op with a
/// `_rnd` form; the non-rounding neighbours (scaleB/logB/...) keep bare `_ctxnull`.
pub(crate) fn d128_quantize_tte(x: D128, y: D128) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
pub(crate) fn d128_quantize_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, rnd, None)
}
pub(crate) fn d128_quantize_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// quantize(x, y): x rescaled to the quantum (encoded exponent) of y, keeping
/// x's sign (IEEE 754-2019 Section 5.3.2). The general body.
pub(crate) fn d128_quantize_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_quantize_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNAN(x) || d128_isNAN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let x_inf = d128_isINF(x);
    let y_inf = d128_isINF(y);
    if x_inf || y_inf {
        if x_inf && y_inf {
            return d128_infinity(d128_signFlag(x));
        }
        return ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::QUANTIZE_EXACTLY_ONE_OPERAND_IS_INFINITE,
            D128_QNAN0,
        );
    }

    // Both finite: result takes its sign from x, exponent from y.
    let sign = d128_signFlag(x);
    let q_target = d128_qExp(y);
    let coeff = d128_u128(x);

    // Zero is representable at any exponent, exactly.
    if isZero_bool_128(coeff.dw0(), coeff.dw1()) {
        return d128_zero(sign, q_target);
    }

    let delta = d128_qExp(x) - q_target;
    if delta == 0 {
        return x;
    }
    if delta > 0 {
        // Finer quantum: append `delta` zeros. Exact unless > 34 digits.
        if digitLen_int_128(coeff.dw0(), coeff.dw1()) + delta > 34 {
            return ctxSignalInvalidOperation_ctxnull(
                ctxnull,
                InvalidCause::QUANTIZE_RESULT_WOULD_EXCEED_PRECISION,
                D128_QNAN0,
            );
        }
        let scaled = mulPow10_128_128(coeff.dw0(), coeff.dw1(), delta);
        return finalize_128_ctxnull(sign, q_target, scaled, RESIDUE_EXACT, rounding, ctxnull);
    }
    // Coarser quantum: drop `-delta` low digits, rounding via finalize.
    let qr = div_128_pow10_checked_q128res(coeff, -delta);
    let reduced = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    finalize_128_ctxnull(sign, q_target, reduced, qr.residue, rounding, ctxnull)
}
