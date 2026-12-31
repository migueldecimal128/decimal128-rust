// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754-2019 Section 5.3.1 roundToIntegral{*} and Section 5.4.1 convertToInteger{*}
// for i64 and u64, plus the range predicates fitsInt64 / fitsUInt64.
// roundToIntegral comes in all five directions, each as a quiet form (no flags), a
// _ctx form, and a SignalInexact form that raises inexact when the result differs from
// the operand; in the shared body, suppressInexact tells them apart. The i64
// out-of-range / non-finite sentinel is i64::MIN (the Intel bid128_to_int64_*
// convention).

use super::*;
use crate::primitive::*;

// MARK: - roundToIntegral{*} — quiet path

/// Returns the integral value with the same sign as `x`, rounded
/// using `tiesToEven`. Equivalent to `roundToIntegral_rnd(.ROUND_TIES_TO_EVEN)`.
///
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralTiesToEven`.
pub(crate) fn d128_roundToIntegral(x: D128) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TIES_TO_EVEN, None, true)
}

/// Returns the integral value with the same sign as `x`, rounded
/// in the given direction. No exception flags are raised.
///
/// This is the "value" form of IEEE 754-2019 Section 5.3.1
/// `roundToIntegralTiesToEven` etc.; the "exact" form (which signals
/// `inexact`) is available on `Context`.
pub(crate) fn d128_roundToIntegral_rnd(x: D128, rounding: Round) -> D128 {
    roundToIntegral128_ctxnull(x, rounding, None, true)
}

// IEEE 754-2019 Section 5.3.1 `roundToIntegralTiesToEven`.
pub(crate) fn d128_roundToIntegralTiesToEven(x: D128) -> D128 {
    d128_roundToIntegral_rnd(x, Round::ROUND_TIES_TO_EVEN)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralTiesToAway`.
pub(crate) fn d128_roundToIntegralTiesToAway(x: D128) -> D128 {
    d128_roundToIntegral_rnd(x, Round::ROUND_TIES_TO_AWAY)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralTowardZero`.
pub(crate) fn d128_roundToIntegralTowardZero(x: D128) -> D128 {
    d128_roundToIntegral_rnd(x, Round::ROUND_TOWARD_ZERO)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralTowardPositive`.
pub(crate) fn d128_roundToIntegralTowardPositive(x: D128) -> D128 {
    d128_roundToIntegral_rnd(x, Round::ROUND_TOWARD_POSITIVE)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralTowardNegative`.
pub(crate) fn d128_roundToIntegralTowardNegative(x: D128) -> D128 {
    d128_roundToIntegral_rnd(x, Round::ROUND_TOWARD_NEGATIVE)
}

// Context-aware (non-Exact): rounds without signaling `inexact`, but an sNaN
// operand still lands `invalidOperation` in `ctx`.

pub(crate) fn d128_roundToIntegralTiesToEven_ctx(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TIES_TO_EVEN, Some(ctx), true)
}
pub(crate) fn d128_roundToIntegralTiesToAway_ctx(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TIES_TO_AWAY, Some(ctx), true)
}
pub(crate) fn d128_roundToIntegralTowardZero_ctx(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(ctx), true)
}
pub(crate) fn d128_roundToIntegralTowardPositive_ctx(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, Some(ctx), true)
}
pub(crate) fn d128_roundToIntegralTowardNegative_ctx(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, Some(ctx), true)
}

// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact` under `tiesToEven`,
// exposed here as `roundToIntegralTiesToEvenSignalInexact`.
pub(crate) fn d128_roundToIntegralTiesToEvenSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TIES_TO_EVEN, ctxnull, false)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact` under `tiesToAway`,
/// exposed here as `roundToIntegralTiesToAwaySignalInexact`.
pub(crate) fn d128_roundToIntegralTiesToAwaySignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TIES_TO_AWAY, ctxnull, false)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact` under `towardZero`,
/// exposed here as `roundToIntegralTowardZeroSignalInexact`.
pub(crate) fn d128_roundToIntegralTowardZeroSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_ZERO, ctxnull, false)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact` under `towardPositive`,
/// exposed here as `roundToIntegralTowardPositiveSignalInexact`.
pub(crate) fn d128_roundToIntegralTowardPositiveSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, ctxnull, false)
}
/// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact` under `towardNegative`,
/// exposed here as `roundToIntegralTowardNegativeSignalInexact`.
pub(crate) fn d128_roundToIntegralTowardNegativeSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> D128 {
    roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, ctxnull, false)
}

/// IEEE 754-2019 Section 5.3.1 `roundToIntegralExact`, exposed here as
/// `roundToIntegralSignalInexact`. Rounds to integral using the
/// supplied context's ambient rounding direction and signals
/// `inexact` when the result differs from `x`.
pub(crate) fn d128_roundToIntegralSignalInexact(x: D128, ctx: &Context) -> D128 {
    roundToIntegral128_ctxnull(x, ctx.round, Some(ctx), false)
}

// MARK: - roundToIntegral core

/// Round `x` to an integral value in the given direction.
///
/// - Parameters:
///   - x: The operand. May be any `D128` (finite, zero, infinity, NaN).
///   - rounding: The rounding direction to apply.
///   - ctx: If non-nil, flags are signaled into `ctx.flags`.
///     If nil, no flags are signaled (Quiet).
///   - suppressInexact: If `true`, the `inexact` flag is not raised even
///     when rounding discards non-zero fractional digits. Matches the
///     IEEE 754-2019 Section 5.3.1 distinction between `roundToIntegral{Rule}`
///     (no inexact signal) and the `Exact` variants (signals inexact).
/// - Returns: The rounded integral value, preserving the sign of `x`.
///
/// NaN propagation honors signaling NaNs: when `ctx` is provided, an sNaN
/// operand raises `invalidOperation` and the quieted NaN is returned;
/// under Quiet, the same quieting happens but no flag is set.
///
/// Non-finite inputs and inputs that are already integral (`qExp >= 0`)
/// are returned unchanged.
#[inline(always)]
fn roundToIntegral128_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
    suppressInexact: bool,
) -> D128 {
    if let Some(z) = roundToIntegralDirect(x, rounding, ctxnull, suppressInexact) {
        return z;
    }
    roundToIntegralGeneral(x, rounding, ctxnull, suppressInexact)
}

/// floor(2^128 / 10^k) for k in [20, 34]: one word. The padding (zero) is unused.
static RTI_RECIP10_WIDE: [u64; 16] = [
    0x2f394219248446ba,
    0x04b8ed0283a6d3df,
    0x0078e480405d7b96,
    0x000c16d9a0095928,
    0x0001357c299a88ea,
    0x00001ef2d0f5da7d,
    0x00000318481895d9,
    0x0000004f3a68dbc8,
    0x00000007ec3daf94,
    0x00000000cad2f7f5,
    0x0000000014484bfe,
    0x0000000002073acc,
    0x000000000033ec47,
    0x000000000005313a,
    0x00000000000084ec,
    0,
];

/// The direct path: a finite x with k = -qExp fraction digits is divided by 10^k once,
/// and the quotient rounded by comparing the remainder with half of 10^k. No digit
/// count and no general finalize: the result is at exponent 0 and below 10^33 + 1, so
/// it never overflows or needs a second rounding. A one-word coefficient with k <= 19
/// divides by the reciprocal multiply of the inline quantize (recip5_64); a two-word
/// one with k <= 34 by one word of floor(2^128 / 10^k) (k >= 20) or by
/// divRemPow10_recip128. Past those, the coefficient (below 2^64 or 10^34) is under
/// half of 10^k, so the quotient is 0 and only the directed roundings can make it 1.
/// An integral finite x is returned unchanged. Round05Up and the specials are not
/// taken here: roundToIntegralGeneral takes them.
#[inline(always)]
fn roundToIntegralDirect(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
    suppressInexact: bool,
) -> Option<D128> {
    if !d128_isFinite(x) {
        return None;
    }
    let qExp = d128_qExp(x);
    if qExp >= 0 {
        return Some(x);
    }
    let k = -qExp;
    let sign = d128_signFlag(x);
    let (c0, c1) = (x.ubdLo64 as u64, d128_hi49(x) as u64);
    let (mut q0, mut q1) = (0u64, 0u64);
    let (mut above, mut half) = (false, false); // the remainder against half of 10^k
    let mut nz = (c0 | c1) != 0; // the remainder is nonzero
    if c1 == 0 && k <= 19 {
        let d = p10lo(k);
        q0 = mul64(c0 >> k, recip5_64_m(k)).0 >> recip5_64_s(k);
        let r = c0 - q0 * d;
        above = r > (d >> 1);
        half = r == (d >> 1);
        nz = r != 0;
    } else if c1 != 0 && k <= 34 {
        let (d0, d1) = (p10lo(k), p10hi(k));
        let (mut r0, mut r1);
        if k >= 20 {
            // m = floor(2^128 / 10^k) is one word, the quotient below 2^128 / 10^20 <
            // 2^62, and the estimate floor(c * m / 2^128) is the quotient or one less
            // (c < 2^113, so c * (2^128 / 10^k - m) < 2^128): one correction.
            let m = RTI_RECIP10_WIDE[((k - 20) & 15) as usize];
            let (h00, _) = mul64(c0, m);
            let (h10, l10) = mul64(c1, m);
            let (_, carry) = add64(l10, h00, 0);
            q0 = h10 + carry;
            let (ph, pl) = mul64(q0, d0);
            let ph = ph.wrapping_add(q0.wrapping_mul(d1));
            let b;
            (r0, b) = sub64(c0, pl, 0);
            (r1, _) = sub64(c1, ph, b);
            let (_, lt) = sub64(r0, d0, 0);
            let (_, lt) = sub64(r1, d1, lt);
            let ge = lt ^ 1; // 1 when the remainder reaches 10^k
            q0 += ge;
            let b;
            (r0, b) = sub64(r0, d0 & ge.wrapping_neg(), 0);
            (r1, _) = sub64(r1, d1 & ge.wrapping_neg(), b);
        } else {
            (q0, q1, r0, r1) = divRemPow10_recip128(c0, c1, k);
        }
        let (h0, h1) = ((d0 >> 1) | (d1 << 63), d1 >> 1);
        above = r1 > h1 || (r1 == h1 && r0 > h0);
        half = r1 == h1 && r0 == h0;
        nz = (r0 | r1) != 0;
    }
    let up = match rounding {
        Round::ROUND_TIES_TO_EVEN => above || (half && (q0 & 1) != 0),
        Round::ROUND_TIES_TO_AWAY => above || half,
        Round::ROUND_TOWARD_ZERO => false,
        Round::ROUND_TOWARD_POSITIVE => nz && !sign,
        Round::ROUND_TOWARD_NEGATIVE => nz && sign,
        Round::ROUND_AWAY_FROM_ZERO => nz,
        _ => return None,
    };
    let c;
    (q0, c) = add64(q0, up as u64, 0);
    q1 += c;
    if nz && !suppressInexact {
        if let Some(ctx) = ctxnull {
            ctx.set_exception(Exception754::INEXACT);
        }
    }
    Some(D128::from_sign_qexp_coeff(
        sign,
        0,
        fromLoHi_128_64x64(q0 as i64, q1 as i64),
    ))
}

/// The rest: Round05Up and the specials (the direct path takes every finite x in the
/// other directions).
#[inline(never)]
fn roundToIntegralGeneral(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
    suppressInexact: bool,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs). The
        // fix needs the inexact flag even when the caller suppresses it.
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = roundToIntegral128_ctxnull(x, Round::ROUND_TOWARD_ZERO, Some(&tz), false);
        let r = round05Up_fromTowardZero(t, tz.isSet(Exception754::INEXACT));
        if suppressInexact {
            tz.clear_exception(Exception754::INEXACT);
        }
        round05Up_mergeFlags_ctxnull(&tz, ctxnull);
        return r;
    }
    // NaN: propagate (signaling NaN raises invalid through the channel).
    if d128_isNaN(x) {
        return ctxNanOperand1_ctxnull(ctxnull, x);
    }

    // Infinities and already-integral finites (qExp >= 0) return unchanged.
    if !d128_isFinite(x) || d128_qExp(x) >= 0 {
        return x;
    }

    let x_sign = d128_signFlag(x);

    // Signed zero rounds to a zero with qExp = 0, sign preserved. Exact.
    if d128_isZero(x) {
        return d128_zero(x_sign, 0);
    }

    // x is FNZ with qExp < 0 (at least one fractional digit).
    let x_digit_len = d128_digitLen(x);
    let frac_digit_len = -d128_qExp(x);

    // Case A: all digits are fractional (|x| < 1) -> zero or ±1.
    if frac_digit_len >= x_digit_len {
        let residue = if frac_digit_len > x_digit_len {
            RESIDUE_LT_HALF
        } else {
            let x_u128 = d128_u128(x);
            let r = residueFromDecadeWithDigitLen_128(x_u128.dw0(), x_u128.dw1(), x_digit_len);
            verify!("", r != RESIDUE_EXACT);
            r
        };
        let is_odd = false;
        let round_up = needsRoundUp(rounding, x_sign, is_odd, residue);
        let z = if round_up {
            decimalFNZ_64x64(x_sign, 0, 1, 0)
        } else {
            d128_zero(x_sign, 0)
        };
        if !suppressInexact {
            if let Some(ctx) = ctxnull {
                return ctxSignalInexact_ctxnull(ctx, z);
            }
        }
        return z;
    }

    // Case B: mixed integral and fractional digits. Scale down by fracDigitLen
    // to an integer coefficient at qExp = 0, then finalize with the residue.
    let qr = div_128_pow10_q128res(d128_u128(x), frac_digit_len);
    let coeff = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;
    let ctx_for_finalize: Option<&Context> = if suppressInexact { None } else { ctxnull };
    finalize_128_ctxnull(x_sign, 0, coeff, residue, rounding, ctx_for_finalize)
}

// MARK: - convertToInteger64 — quiet + ctx-optional

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTiesToEven`.
pub(crate) fn d128_toInt64TiesToEven_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TIES_TO_EVEN, true, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTiesToAway`.
pub(crate) fn d128_toInt64TiesToAway_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TIES_TO_AWAY, true, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardZero`.
pub(crate) fn d128_toInt64TowardZero_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_ZERO, true, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardPositive`.
pub(crate) fn d128_toInt64TowardPositive_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, true, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardNegative`.
pub(crate) fn d128_toInt64TowardNegative_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, true, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTiesToEven`.
pub(crate) fn d128_toInt64TiesToEvenSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TIES_TO_EVEN, false, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTiesToAway`.
pub(crate) fn d128_toInt64TiesToAwaySignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TIES_TO_AWAY, false, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardZero`.
pub(crate) fn d128_toInt64TowardZeroSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_ZERO, false, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardPositive`.
pub(crate) fn d128_toInt64TowardPositiveSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, false, ctxnull)
}
/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardNegative`.
pub(crate) fn d128_toInt64TowardNegativeSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, false, ctxnull)
}

/// `convertToInteger` (signed) in any rounding direction, including the GDAS
/// extensions that have no IEEE 754 named operation (round-up, round-05up).
pub(crate) fn d128_toInt64_rnd_ctxnull(x: D128, rounding: Round, ctxnull: Option<&Context>) -> i64 {
    d128ConvertToInt64_ctxnull(x, rounding, true, ctxnull)
}

/// `convertToIntegerExact` (signed) in any rounding direction.
pub(crate) fn d128_toInt64SignalInexact_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> i64 {
    d128ConvertToInt64_ctxnull(x, rounding, false, ctxnull)
}

// MARK: - convertToInteger64 core

/// Core implementation for all decimal-to-i64 conversions.
///
/// Implements the IEEE 754-2019 `convertToInteger` family for signed
/// 64-bit integers. The invalid sentinel `i64::MIN` matches Intel's
/// `bid128_to_int64_*` convention.
///
/// - Parameters:
///   - x: The operand.
///   - rounding: Round mode applied when `x` has a fractional part.
///   - suppressInexact: If `true`, the `inexact` flag is not raised even
///     when rounding discards non-zero fractional digits (used by the
///     non-`Exact` IEEE 754 variants). `invalidOperation` is always
///     raised regardless of this flag.
///   - ctx: If non-nil, flags are accumulated into `ctx.flags`. If nil,
///     no flags are signaled (Quiet).
/// - Returns: The converted `i64`, or `i64::MIN` if `x` is NaN,
///   infinite, or out of range.
fn d128ConvertToInt64_ctxnull(
    x: D128,
    rounding: Round,
    suppressInexact: bool,
    ctxnull: Option<&Context>,
) -> i64 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: round to an integral value in round-05up, then convert
        // that value, which is exact. A value that rounds out of range is
        // invalid only, so the rounding step's inexact is dropped then.
        let c05 = Context::with_rounding(Round::ROUND_05_UP);
        let t = roundToIntegral128_ctxnull(x, Round::ROUND_05_UP, Some(&c05), false);
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let r = d128ConvertToInt64_ctxnull(t, Round::ROUND_TOWARD_ZERO, true, Some(&tz));
        if tz.isSet(Exception754::INVALID_OPERATION) {
            round05Up_mergeFlags_ctxnull(&tz, ctxnull);
            return r;
        }
        if suppressInexact {
            c05.clear_exception(Exception754::INEXACT);
        }
        round05Up_mergeFlags_ctxnull(&c05, ctxnull);
        return r;
    }
    if d128_isFinite(x) {
        // signMask is 0 (positive) or -1 (negative): (u ^ signMask) - signMask
        // negates u iff the sign was set.
        let sign_mask = d128_signMask(x);
        let sign = d128_signFlag(x);
        let q_exp = d128_qExp(x);
        let dw0 = x.ubdLo64;

        if d128_isZero(x) {
            return 0;
        }

        if q_exp == 0 {
            // Pure integer. Fits in low 64 bits if u128 < 2^64.
            let coeff = d128_u128(x);
            if cmp_int_128x128(coeff.dw0(), coeff.dw1(), 0, 1) < 0 {
                let w0 = coeff.dw0();
                if w0 >= 0 {
                    return (w0 ^ sign_mask).wrapping_sub(sign_mask);
                }
                if w0 == i64::MIN && sign {
                    return i64::MIN;
                }
            }
            // Falls through to signalInvalid.
        } else if q_exp > 0 {
            // Integer with trailing zeros: coefficient × 10^qExp.
            let digit_len = d128_digitLen(x);
            if digit_len + q_exp <= 19 {
                let scaled = dw0.wrapping_mul(pow10_128_dw0(q_exp));
                if scaled >= 0 {
                    return (scaled ^ sign_mask).wrapping_sub(sign_mask);
                }
            }
            // Falls through to signalInvalid.
        } else {
            // qExp < 0: at least one fractional digit.
            let x_digit_len = d128_digitLen(x);
            let frac_digit_len = -q_exp;

            if frac_digit_len >= x_digit_len {
                // All digits fractional: |x| < 1.
                let residue = if frac_digit_len > x_digit_len {
                    RESIDUE_LT_HALF
                } else {
                    let x_u128 = d128_u128(x);
                    let r =
                        residueFromDecadeWithDigitLen_128(x_u128.dw0(), x_u128.dw1(), x_digit_len);
                    verify!("", r != RESIDUE_EXACT);
                    r
                };
                let is_odd = false;
                let round_up = needsRoundUp(rounding, sign, is_odd, residue);
                let ret = if !round_up { 0 } else { (sign_mask << 1) | 1 };
                if !suppressInexact {
                    if let Some(ctx) = ctxnull {
                        let _ = ctxSignalInexact_ctxnull(ctx, x);
                    }
                }
                return ret;
            }

            // Mixed integer and fractional digits.
            let int_digit_len = x_digit_len - frac_digit_len;
            if int_digit_len <= 19 {
                let qr = div_128_pow10_q128res(d128_u128(x), frac_digit_len);
                let residue = qr.residue;
                verify!("", qr.quotDw1 == 0);
                let r0_initial = qr.quotDw0;
                let is_odd = (r0_initial & 1) != 0;
                let round_up = needsRoundUp(rounding, sign, is_odd, residue);
                let r0 = if round_up {
                    r0_initial.wrapping_add(1)
                } else {
                    r0_initial
                };
                if r0 >= 0 || (r0 == i64::MIN && sign) {
                    let ret = (r0 ^ sign_mask).wrapping_sub(sign_mask);
                    if !suppressInexact && residue != RESIDUE_EXACT {
                        if let Some(ctx) = ctxnull {
                            let _ = ctxSignalInexact_ctxnull(ctx, x);
                        }
                    }
                    return ret;
                }
            }
            // Falls through to signalInvalid.
        }
    }

    // signalInvalid: NaN, Infinity, or out-of-range finite.
    let _ = ctxSignalInvalidOperation_ctxnull(
        ctxnull,
        InvalidCause::CONVERT_NON_FINITE_TO_INTEGER,
        D128_QNAN0,
    );
    i64::MIN
}

/// `true` iff `x` is finite and `i64::MIN <= x <= i64::MAX`.
pub(crate) fn d128_fitsInt64(x: D128) -> bool {
    if !d128_isFinite(x) {
        return false;
    }
    let lo = d128_fromInt64(i64::MIN);
    let hi = d128_fromInt64(i64::MAX);
    d128_isLessEqual(lo, x) && d128_isLessEqual(x, hi)
}

/// `true` iff `x` is finite, non-negative in value, and `x <= u64::MAX`.
/// Non-negativity is `isZero || !isNegative` (cheap bit tests -- no compare
/// against a constructed zero), so negative zero (`-0`) fits (it converts to
/// `0`); only a negative *nonzero* value is rejected.
pub(crate) fn d128_fitsUInt64(x: D128) -> bool {
    if !d128_isFinite(x) {
        return false;
    }
    let non_negative = d128_isZero(x) || !d128_isSignMinus(x);
    let hi = d128_fromUInt64(u64::MAX);
    non_negative && d128_isLessEqual(x, hi)
}

// MARK: - convertToUInteger64 — quiet + ctx-optional
//
// The unsigned counterpart of the signed `convertToInteger` family, mirroring
// it one-to-one: a directed form per rounding direction plus a `SignalInexact`
// (IEEE 754-2019 §5.4.1 "Exact") twin for each. Naming follows the Intel libbid
// op surface:
//   bid128_to_uint64_rnint   -> toUInt64TiesToEven
//   bid128_to_uint64_rninta  -> toUInt64TiesToAway
//   bid128_to_uint64_int     -> toUInt64TowardZero
//   bid128_to_uint64_ceil    -> toUInt64TowardPositive
//   bid128_to_uint64_floor   -> toUInt64TowardNegative
//   bid128_to_uint64_xrnint  -> toUInt64TiesToEvenSignalInexact
//   ... and similarly for the other four "x"-prefixed (exact) variants.
//
// On invalid range (NaN, infinity, a negative value whose rounded magnitude is
// >= 1, or a magnitude >= 2^64) the result is `0` and `invalidOperation` is
// raised (matching Intel's bid128_to_uint64_* sentinel convention).

/// IEEE 754-2019 Section 5.4.1 `convertToInteger` for unsigned 64-bit integers.
///
/// Rounds `x` to an integral value in `rounding`'s direction, then requires the
/// result to lie in `[0, u64::MAX]`. Rounding first makes the range test
/// exact and *direction-dependent*: e.g. a value in `(-1, 0]` rounds to `0`
/// (valid) while `-0.7` toward-negative rounds to `-1` (invalid), and
/// `2^64 - 0.5` fits toward-zero but overflows toward-positive.
///
/// - Parameters:
///   - x: The operand.
///   - rounding: Round mode applied when `x` has a fractional part.
///   - suppressInexact: If `true`, `inexact` is not raised even when rounding
///     discards a non-zero fraction (the non-`Exact` IEEE 754 variants).
///     `invalidOperation` is always raised on the out-of-range/non-finite path,
///     and -- matching IEEE's mutual exclusion -- `inexact` is never raised there.
///   - ctxnull: If non-nil, flags accumulate into `ctxnull.flags`; if nil, no
///     flags are signaled (Quiet).
/// - Returns: The converted `u64`, or `0` if `x` is NaN, infinite, or out of
///   range.
fn d128ConvertToUInt64_ctxnull(
    x: D128,
    rounding: Round,
    suppressInexact: bool,
    ctxnull: Option<&Context>,
) -> u64 {
    // Round to integral QUIETLY in the requested direction (no flags yet), then
    // range-check the rounded result. NaN/infinity survive rounding as
    // non-finite and are rejected by `fitsUInt64`, so the out-of-range branch is
    // the single INVALID signal (an sNaN is quieted here without a separate
    // signal — the invalid it deserves is raised below).
    // Round-05up needs no route of its own here: d128_roundToIntegral_rnd routes
    // it, and every later step is exact.
    let t = d128_roundToIntegral_rnd(x, rounding);
    if !d128_fitsUInt64(t) {
        let _ = ctxSignalInvalidOperation_ctxnull(
            ctxnull,
            InvalidCause::CONVERT_NON_FINITE_TO_INTEGER,
            D128_QNAN0,
        );
        return 0;
    }
    // In range. For the `Exact` variants, signal `inexact` iff a fraction was
    // discarded — i.e. the integral result differs in value from the operand.
    // `isEqual` compares values (not cohorts), so `5.00 -> 5` is exact.
    if !suppressInexact {
        if let Some(ctx) = ctxnull {
            if !d128_isEqual(t, x) {
                let _ = ctxSignalInexact_ctxnull(ctx, x);
            }
        }
    }
    // t is an integral value in [0, u64::MAX]; its magnitude is coeff × 10^qExp
    // with qExp >= 0, and it is < 2^64, so the product stays in the low dword.
    let cu = d128_u128(t);
    let q_exp = d128_qExp(t);
    // A zero coefficient is zero at any exponent, and a zero can carry a large
    // qExp (e.g. 0E+100) that fitsUInt64 still accepts -> short-circuit before
    // scaling, since pow10_128_dw0 is only defined over the coefficient's digit
    // range. A NONZERO value that fitsUInt64 has qExp <= 19, always in range.
    if cu.dw0() == 0 && cu.dw1() == 0 {
        return 0;
    }
    let mag = if q_exp == 0 {
        cu.dw0()
    } else {
        cu.dw0().wrapping_mul(pow10_128_dw0(q_exp))
    };
    mag as u64
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTiesToEven` (unsigned).
pub(crate) fn d128_toUInt64TiesToEven_ctxnull(x: D128, ctxnull: Option<&Context>) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TIES_TO_EVEN, true, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTiesToAway` (unsigned).
pub(crate) fn d128_toUInt64TiesToAway_ctxnull(x: D128, ctxnull: Option<&Context>) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TIES_TO_AWAY, true, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardZero` (unsigned).
///
/// Truncate `x` toward zero to a `u64`; `0` + `invalidOperation` when NaN,
/// infinite, negative (magnitude >= 1), or `>= 2^64`.
pub(crate) fn d128_toUInt64TowardZero_ctxnull(x: D128, ctxnull: Option<&Context>) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_ZERO, true, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardPositive` (unsigned).
pub(crate) fn d128_toUInt64TowardPositive_ctxnull(x: D128, ctxnull: Option<&Context>) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, true, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerTowardNegative` (unsigned).
pub(crate) fn d128_toUInt64TowardNegative_ctxnull(x: D128, ctxnull: Option<&Context>) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, true, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTiesToEven` (unsigned).
pub(crate) fn d128_toUInt64TiesToEvenSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TIES_TO_EVEN, false, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTiesToAway` (unsigned).
pub(crate) fn d128_toUInt64TiesToAwaySignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TIES_TO_AWAY, false, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardZero` (unsigned).
pub(crate) fn d128_toUInt64TowardZeroSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_ZERO, false, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardPositive` (unsigned).
pub(crate) fn d128_toUInt64TowardPositiveSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_POSITIVE, false, ctxnull)
}

/// IEEE 754-2019 Section 5.4.1 `convertToIntegerExactTowardNegative` (unsigned).
pub(crate) fn d128_toUInt64TowardNegativeSignalInexact_ctxnull(
    x: D128,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, Round::ROUND_TOWARD_NEGATIVE, false, ctxnull)
}

/// `convertToInteger` (unsigned) in any rounding direction, including the GDAS
/// extensions that have no IEEE 754 named operation (round-up, round-05up).
pub(crate) fn d128_toUInt64_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, rounding, true, ctxnull)
}

/// `convertToIntegerExact` (unsigned) in any rounding direction.
pub(crate) fn d128_toUInt64SignalInexact_rnd_ctxnull(
    x: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> u64 {
    d128ConvertToUInt64_ctxnull(x, rounding, false, ctxnull)
}

// MARK: - fits{Int64,UInt64} — range predicates

// `d128_fitsInt64` / `d128_fitsUInt64` report whether `x` is finite and lies
// within the target integer type's range, so a `convertToInt64` / `UInt64`
// cannot overflow. The comparison is on the *real* value against the closed
// interval [MIN, MAX]. Because MIN and MAX are integers, `MIN <= x <= MAX`
// implies both `floor(x)` and `ceil(x)` are in range, so the converted result
// stays in range under *every* rounding direction — no rounding parameter is
// needed. A value strictly between MAX and MAX+1 therefore reports `false` even
// though truncation alone would fit: the conservative, rounding-independent
// guarantee. NaN / infinity report `false`; `d128_fitsUInt64` also rejects
// negatives.
