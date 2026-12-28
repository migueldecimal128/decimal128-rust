// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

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
    if d128_isZero(x) {
        return ctxSignalDivByZero_ctxnull(ctxnull, true);
    }
    if d128_isFiniteNonzero(x) {
        return d128_fromInt64(d128_sciExp(x));
    }
    if d128_isInfinite(x) {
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
    if d128_isFinite(x) {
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
    if d128_isInfinite(x) {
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
    if d128_isFinite(x) {
        return d128_isFinite(other) && d128_qExp(x) == d128_qExp(other);
    }
    if d128_isInfinite(x) {
        return d128_isInfinite(other);
    }
    d128_isNaN(other)
}

/// The quantum (encoded exponent) of a finite x. A non-finite x signals
/// invalidOperation and returns the minimum integer as a sentinel.
pub(crate) fn d128_quantumInt_ctxnull(x: D128, ctxnull: Option<&Context>) -> i64 {
    if d128_isFinite(x) {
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
/// `_rnd_ctxnull` is the one-word entry (rounding as a value, sink optional),
/// inline in the caller with its `_tte` / `_rnd` / `_ctx` rungs below; every other
/// case goes to the out-of-line `d128_quantize_slow_rnd_ctxnull` -- the same
/// factoring as the add and multiply entries. `quantize` is the sole rounding op
/// with a `_rnd` form; the non-rounding neighbours (scaleB/logB/...) keep bare
/// `_ctxnull`.
#[inline(always)]
pub(crate) fn d128_quantize_tte(x: D128, y: D128) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
}
#[inline(always)]
pub(crate) fn d128_quantize_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, rnd, None)
}
#[inline(always)]
pub(crate) fn d128_quantize_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_quantize_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

/// quantize(x, y), its one-word entry inline in the caller as the add and
/// multiply entries are. It takes x finite with a coefficient below 2^64 (which
/// excludes the non-finite values, whose coefficient bits are set), y finite at a
/// quantum of -6143 or more (so the result cannot be subnormal), and a change of
/// quantum of at most 19 digits. To a coarser quantum the coefficient is divided
/// by 10^k with one reciprocal multiply and rounded in the direction given,
/// inexact signaled when digits are dropped; to a finer one it is multiplied by
/// 10^k when the product stays below 2^112, so below 10^34. Round05Up and every
/// other case go to d128_quantize_slow_rnd_ctxnull.
#[inline(always)]
pub(crate) fn d128_quantize_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let q_target = d128_qExp(y);
    let delta = d128_qExp(x) - q_target;
    if d128_hi49(x) == 0 && q_target >= -6143 && ((delta + 19) as u64) <= 38 {
        let sign = d128_signFlag(x);
        let c = x.ubdLo64 as u64;
        if delta < 0 {
            let k = -delta;
            let d = pow10_128_dw0(k) as u64;
            let m = ((c >> k) as u128 * recip5_64_m(k) as u128) >> 64;
            let mut q = (m as u64) >> recip5_64_s(k);
            let r = c - q * d;
            let half = d >> 1;
            let up = match rounding {
                Round::ROUND_TIES_TO_EVEN => r > half || (r == half && (q & 1) != 0),
                Round::ROUND_TIES_TO_AWAY => r >= half && r != 0,
                Round::ROUND_TOWARD_ZERO => false,
                Round::ROUND_TOWARD_POSITIVE => r != 0 && !sign,
                Round::ROUND_TOWARD_NEGATIVE => r != 0 && sign,
                Round::ROUND_AWAY_FROM_ZERO => r != 0,
                _ => return d128_quantize_slow_rnd_ctxnull(x, y, rounding, ctxnull),
            };
            q += up as u64; // q <= (2^64 - 1) / 10 + 1: no carry out of the word
            if let (true, Some(ctx)) = (r != 0, ctxnull) {
                ctx.set_exception(Exception754::INEXACT);
            }
            return D128::from_sign_qexp_coeff(sign, q_target, fromLoHi_128_64x64(q as i64, 0));
        }
        let p = mul_128_64x64(c as i64, pow10_128_dw0(delta));
        if ((p.dw1() as u64) >> 48) == 0 {
            return D128::from_sign_qexp_coeff(sign, q_target, p);
        }
    }
    d128_quantize_slow_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// quantize(x, y), out of line: every case the one-word entry does not take.
/// Both operands finite and y's exponent 1 to 34 places above x's -- a computed
/// value rounded to its unit -- is decided by an exact division by 10^d
/// (quantizeCoarser_ctxnull); the rest is the general body's.
#[inline(never)]
pub(crate) fn d128_quantize_slow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding != Round::ROUND_05_UP && d128_isFinite(x) && d128_isFinite(y) {
        let q_target = d128_qExp(y);
        let d = q_target - d128_qExp(x);
        if ((d - 1) as u64) < 34 {
            return quantizeCoarser_ctxnull(x, q_target, d, rounding, ctxnull);
        }
    }
    d128_quantize_general_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// The general body of quantize, with no coarser-quantum path: what
/// d128_quantize_slow_rnd_ctxnull falls back on, and what tests compare it with.
pub(crate) fn d128_quantize_general_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if rounding == Round::ROUND_05_UP {
        // Cold route: toward zero, then fix the last digit (round05_up.rs).
        let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
        let t = d128_quantize_general_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
        return round05Up_finish_ctxnull(t, &tz, ctxnull);
    }
    if d128_isNaN(x) || d128_isNaN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    let x_inf = d128_isInfinite(x);
    let y_inf = d128_isInfinite(y);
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

/// floor((2^128 - 1) / 10^k), 0 <= k <= 38, generated by a script (not computed
/// at startup); recip10_table in core_/tests/quantize_coarser.rs recomputes it.
#[rustfmt::skip]
pub(crate) const RECIP10_128: [u128; 39] = [
    0xffffffff_ffffffff_ffffffff_ffffffff, // k = 0
    0x19999999_99999999_99999999_99999999, // k = 1
    0x028f5c28_f5c28f5c_28f5c28f_5c28f5c2, // k = 2
    0x00418937_4bc6a7ef_9db22d0e_56041893, // k = 3
    0x00068db8_bac710cb_295e9e1b_089a0275, // k = 4
    0x0000a7c5_ac471b47_84230fcf_80dc3372, // k = 5
    0x000010c6_f7a0b5ed_8d36b4c7_f3493858, // k = 6
    0x000001ad_7f29abca_f485787a_6520ec08, // k = 7
    0x0000002a_f31dc461_1873bf3f_70834acd, // k = 8
    0x00000004_4b82fa09_b5a52cb9_8b405447, // k = 9
    0x00000000_6df37f67_5ef6eadf_5ab9a207, // k = 10
    0x00000000_0afebff0_bcb24aaf_ef78f69a, // k = 11
    0x00000000_01197998_12dea111_97f27f0f, // k = 12
    0x00000000_001c25c2_68497681_c2650cb4, // k = 13
    0x00000000_0002d093_70d42573_603d4e12, // k = 14
    0x00000000_0000480e_be7b9d58_566c87ce, // k = 15
    0x00000000_00000734_aca5f622_6f0ada61, // k = 16
    0x00000000_000000b8_77aa3236_a4b44909, // k = 17
    0x00000000_00000012_725dd1d2_43aba0e7, // k = 18
    0x00000000_00000001_d83c94fb_6d2ac34a, // k = 19
    0x00000000_00000000_2f394219_248446ba, // k = 20
    0x00000000_00000000_04b8ed02_83a6d3df, // k = 21
    0x00000000_00000000_0078e480_405d7b96, // k = 22
    0x00000000_00000000_000c16d9_a0095928, // k = 23
    0x00000000_00000000_0001357c_299a88ea, // k = 24
    0x00000000_00000000_00001ef2_d0f5da7d, // k = 25
    0x00000000_00000000_00000318_481895d9, // k = 26
    0x00000000_00000000_0000004f_3a68dbc8, // k = 27
    0x00000000_00000000_00000007_ec3daf94, // k = 28
    0x00000000_00000000_00000000_cad2f7f5, // k = 29
    0x00000000_00000000_00000000_14484bfe, // k = 30
    0x00000000_00000000_00000000_02073acc, // k = 31
    0x00000000_00000000_00000000_0033ec47, // k = 32
    0x00000000_00000000_00000000_0005313a, // k = 33
    0x00000000_00000000_00000000_000084ec, // k = 34
    0x00000000_00000000_00000000_00000d4a, // k = 35
    0x00000000_00000000_00000000_00000154, // k = 36
    0x00000000_00000000_00000000_00000022, // k = 37
    0x00000000_00000000_00000000_00000003, // k = 38
];

/// q = floor(c / 10^k) and r = c mod 10^k, exactly, for a 128-bit c (words c0
/// low, c1 high) and 0 <= k <= 38, returned as (q0, q1, r0, r1).
///
/// With m_k = floor((2^128 - 1) / 10^k) (RECIP10_128) the estimate
/// floor(c * m_k / 2^128) is q or q - 1, so one comparison of the candidate
/// remainder with 10^k corrects it. For k >= 20, m_k fits one word and so does
/// the quotient (below 2^128/10^20 < 2^62); for k <= 19, 10^k fits one word and
/// so does the remainder.
#[inline(always)]
pub(crate) fn divPow10Recip_128(c0: u64, c1: u64, k: usize) -> (u64, u64, u64, u64) {
    let m = RECIP10_128[k];
    let (m0, m1) = (m as u64, (m >> 64) as u64);
    let (d0, d1) = (
        pow10_128_dw0(k as i64) as u64,
        pow10_128_dw1(k as i64) as u64,
    );
    let c = ((c1 as u128) << 64) | c0 as u128;
    if m1 == 0 {
        let h0 = ((c0 as u128 * m0 as u128) >> 64) as u64;
        let p1 = c1 as u128 * m0 as u128 + h0 as u128;
        let mut q = (p1 >> 64) as u64;
        let d = ((d1 as u128) << 64) | d0 as u128;
        let mut r = c.wrapping_sub((q as u128).wrapping_mul(d));
        if r >= d {
            q += 1;
            r -= d;
        }
        return (q, 0, r as u64, (r >> 64) as u64);
    }
    let p00 = c0 as u128 * m0 as u128;
    let p01 = c0 as u128 * m1 as u128;
    let p10 = c1 as u128 * m0 as u128;
    let p11 = c1 as u128 * m1 as u128;
    // The middle column only for its carries, then the upper two.
    let mid = (p00 >> 64) + (p01 as u64 as u128) + (p10 as u64 as u128);
    let mut q = p11 + (p01 >> 64) + (p10 >> 64) + (mid >> 64);
    let r = c.wrapping_sub(q.wrapping_mul(d0 as u128));
    let (rl, rh) = (r as u64, (r >> 64) as u64);
    let mut rl_out = rl;
    if rh != 0 || rl >= d0 {
        q += 1;
        rl_out = rl.wrapping_sub(d0);
    }
    (q as u64, (q >> 64) as u64, rl_out, 0)
}

/// quantize(x, y) for a finite x and a finite y whose exponent qTarget is d
/// places above x's, 1 <= d <= 34, in any direction but Round05Up: the
/// coefficient loses its d lowest digits, rounded in the direction, and the
/// result takes y's exponent and x's sign.
///
/// Nothing else can happen. The quotient is below 10^(34-d) <= 10^33, so the
/// rounded coefficient is below 10^34, and qTarget is a valid operand's
/// exponent, so nothing overflows or underflows: no digit count and no
/// finalize. A zero x gives the zero of x's sign at qTarget, as the general
/// body does. Inexact is signaled on ctxnull when the discarded digits are not
/// zero. The remainder is exact, so half of 10^d (10^d is even) decides the
/// nearest directions with one comparison.
#[inline(always)]
pub(crate) fn quantizeCoarser_ctxnull(
    x: D128,
    qTarget: i64,
    d: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let sign = d128_signFlag(x);
    let (c0, c1) = (x.ubdLo64 as u64, d128_hi49(x) as u64);
    let (mut q0, mut q1, r0, r1, h0, h1);
    if c1 == 0 && d <= 19 {
        // One word: the entry's exact division, c >> d times the reciprocal of 5^d.
        let p = pow10_128_dw0(d) as u64;
        q0 = ((((c0 >> d) as u128 * recip5_64_m(d) as u128) >> 64) as u64) >> recip5_64_s(d);
        q1 = 0;
        r0 = c0 - q0 * p;
        r1 = 0;
        h0 = p >> 1;
        h1 = 0;
    } else {
        (q0, q1, r0, r1) = divPow10Recip_128(c0, c1, d as usize);
        let (p0, p1) = (pow10_128_dw0(d) as u64, pow10_128_dw1(d) as u64);
        h0 = (p0 >> 1) | (p1 << 63);
        h1 = p1 >> 1;
    }
    let nonzero = (r0 | r1) != 0;
    let above = r1 > h1 || (r1 == h1 && r0 > h0);
    let half = r1 == h1 && r0 == h0;
    let up = match rounding {
        Round::ROUND_TIES_TO_EVEN => above || (half && (q0 & 1) != 0),
        Round::ROUND_TIES_TO_AWAY => above || half,
        Round::ROUND_TOWARD_ZERO => false,
        Round::ROUND_TOWARD_POSITIVE => nonzero && !sign,
        Round::ROUND_TOWARD_NEGATIVE => nonzero && sign,
        _ => nonzero, // ROUND_AWAY_FROM_ZERO
    };
    let (s, carry) = q0.overflowing_add(up as u64);
    q0 = s;
    q1 += carry as u64;
    let z = D128::from_sign_qexp_coeff(sign, qTarget, fromLoHi_128_64x64(q0 as i64, q1 as i64));
    match ctxnull {
        Some(c) if nonzero => ctxSignalInexact_ctxnull(c, z),
        _ => z,
    }
}
