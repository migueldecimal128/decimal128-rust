// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// IEEE 754 add. `d128_add_rnd_ctxnull` is the general body; the `_tte` (bare), `_rnd`,
// and `_ctx` forms are thin specializations of it (rounding/ctx folded in). Its fast
// entry returns directly, with no rounding and no flags, for the same sign, the same
// exponent and coefficients that each fit in 64 bits; every other case tail-calls
// the out-of-line `d128_add_slow_rnd_ctxnull`. Subtract reaches the shared
// `addFnzFnz_rnd_ctxnull` for its aligned magnitude-add subcase.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

/// The ties-to-even add without a context. One exponent and one sign, coefficients of
/// one word: the sum and its carry into x's high word, inline in the caller as Rust's
/// other fast entries are. Everything else goes to d128_add_slow_tte. Go writes both
/// into one frame (GoUbdKernelGapWorkOrder.md L4, L5).
#[inline(always)]
pub(crate) fn d128_add_tte(x: D128, y: D128) -> D128 {
    if ((x.ubdHi64 ^ y.ubdHi64) | (x.ubdHi64 << 15)) == 0 {
        let (lo, c) = add64(x.ubdLo64 as u64, y.ubdLo64 as u64, 0);
        return D128::new(lo as i64, x.ubdHi64 + c as i64);
    }
    d128_add_slow_tte(x, y)
}

/// The ties-to-even add past its first path: the word paths of the shared body
/// addSub_slow_tte, in a frameless leaf. Everything else goes on to d128_add_rest_tte.
#[inline(never)]
pub(crate) fn d128_add_slow_tte(x: D128, y: D128) -> D128 {
    addSub_slow_tte(x, y, false)
}

/// The ties-to-even add past its word paths, in one frame: the shared body
/// addSub_rest_tte.
#[inline(never)]
pub(crate) fn d128_add_rest_tte(x: D128, y: D128) -> D128 {
    addSub_rest_tte(x, y, false)
}

const ADDSUB_TTE_SIGN: i64 = 1 << 49;
const ADDSUB_TTE_HI49: u64 = (1 << 49) - 1;
const ADDSUB_TTE_EXP_MASK: i64 = !((1i64 << 50) - 1); // the qExp field of a high word

/// The ties-to-even add and subtract without a context past their inline first path
/// (GoUbdKernelGapWorkOrder.md L4, L5): the word paths, inlined into d128_add_slow_tte
/// and d128_subtract_slow_tte. Go writes the body twice (its inliner stops at cost 80);
/// Rust shares it. is_sub flips y's sign (x - y = x + (-y)) and picks the subtract
/// entries; both callers pass a constant.
///
/// The word paths take two finite operands with one-word coefficients (their high
/// words hold no coefficient bits, which also excludes the specials): one exponent (a
/// sum, or a difference chosen by a select), or exponents at most 19 apart. There the
/// operand with the larger exponent is scaled by 10^gap, one 64x64 multiply, and the
/// other added or subtracted: no magnitude comparison and no digit count. The result
/// is at the smaller exponent, the preferred one, so it is exact; one that needs 35
/// digits or more (it would round) goes on. An exact cancellation is +0, as rounding
/// ties to even gives.
///
/// Everything else is one tail call to d128_add_rest_tte or d128_subtract_rest_tte, a
/// frame of its own: the word paths need no callee-saved registers, so the slow entries
/// stay frameless leaves and do not pay the general body's register saves
/// (DecimalAnnexComparisonWorkOrder.md §3.2). On same-exponent data the word paths are
/// most of the slow-path traffic.
#[inline(always)]
pub(crate) fn addSub_slow_tte(x: D128, y: D128, is_sub: bool) -> D128 {
    let xh = x.ubdHi64;
    let yh = if is_sub {
        y.ubdHi64 ^ ADDSUB_TTE_SIGN
    } else {
        y.ubdHi64
    };
    // One exponent and one sign with one-word coefficients (the sum and its carry) is
    // taken by the inline entry (d128_add_tte, d128_subtract_tte) before this.
    if (((xh | yh) as u64) << 15) == 0 {
        // Both coefficients one word (which excludes the specials).
        if ((xh ^ yh) as u64) >> 50 == 0 {
            // One exponent, opposite signs: the difference that did not borrow, chosen
            // by a select (either way about half the time). An exact zero is +0.
            let (mut d, bw) = sub64(x.ubdLo64 as u64, y.ubdLo64 as u64, 0);
            if bw != 0 {
                d = (y.ubdLo64 as u64).wrapping_sub(x.ubdLo64 as u64);
            }
            let mut sign = (xh ^ ((bw as i64) << 49)) & ADDSUB_TTE_SIGN;
            if d == 0 {
                sign = 0;
            }
            return D128::new(d as i64, (xh & !ADDSUB_TTE_SIGN) | sign);
        }
        // a has the larger exponent (the high words order by it), b the other, whose
        // exponent is the result's. Which one it is goes with the kind of data, so it
        // is a branch.
        let (al, ah, bl, bh) = if xh < yh {
            (y.ubdLo64 as u64, yh, x.ubdLo64 as u64, xh)
        } else {
            (x.ubdLo64 as u64, xh, y.ubdLo64 as u64, yh)
        };
        // A zero a with b not zero: the exact sum is b as it is, whose exponent is the
        // smaller, the preferred one (a zero line plus an amount, as in the tax
        // application). Tested here, where only the gap path pays for it. Two zeros go
        // on below: the difference gives +0 for opposite signs, and the sum keeps a
        // shared sign.
        if al == 0 && bl != 0 {
            return D128::new(bl as i64, bh);
        }
        let gap = ((ah >> 50) - (bh >> 50)) as u64;
        if gap <= 19 {
            let (mut hi, mut lo) = mul64(al, pow10_128_dw0(gap as i64) as u64);
            let mut sign = ah & ADDSUB_TTE_SIGN;
            if (ah ^ bh) & ADDSUB_TTE_SIGN == 0 {
                let (l, c) = add64(lo, bl, 0);
                lo = l;
                hi = hi.wrapping_add(c);
            } else {
                // a * 10^gap - b is negative only when a * 10^gap is below 2^64: then
                // b's magnitude, the larger, less it, by a select.
                let (d, b) = sub64(lo, bl, 0);
                let (h, bw) = sub64(hi, 0, b);
                hi = h;
                lo = d;
                if bw != 0 {
                    lo = d.wrapping_neg();
                    hi = 0;
                    sign ^= ADDSUB_TTE_SIGN;
                }
                if hi | lo == 0 {
                    sign = 0; // an exact cancellation: +0
                }
            }
            // Below 10^34: the borrow of the subtraction.
            let (_, bw) = sub64(lo, pow10_128_dw0(34) as u64, 0);
            let (_, bw) = sub64(hi, pow10_128_dw1(34) as u64, bw);
            if bw != 0 {
                return D128::new(lo as i64, (bh & ADDSUB_TTE_EXP_MASK) | sign | hi as i64);
            }
        }
    }
    if is_sub {
        d128_subtract_rest_tte(x, y)
    } else {
        d128_add_rest_tte(x, y)
    }
}

/// The ties-to-even add and subtract past the word paths of addSub_slow_tte: one body,
/// inlined into d128_add_rest_tte and d128_subtract_rest_tte. is_sub flips y's sign, as
/// there. First coefficients of up to two words at one exponent: the two-word sum, or
/// the two-word difference chosen by selects, which cannot reach 10^34. Then those whose
/// exponents are close enough that the scaled operand still has at most 34 digits: the
/// same arithmetic in two words, also exact. Then the rounding case (L5). Everything
/// else goes to the general slow entry, which gets y itself: a NaN y never reaches the
/// paths here (its high word holds coefficient bits), so subtract's flip never changes
/// which NaN is returned.
#[inline(always)]
pub(crate) fn addSub_rest_tte(x: D128, y: D128, is_sub: bool) -> D128 {
    let xh = x.ubdHi64;
    let yh = if is_sub {
        y.ubdHi64 ^ ADDSUB_TTE_SIGN
    } else {
        y.ubdHi64
    };
    'slow: {
        if !d128_bothFinite(x, y) {
            break 'slow;
        }
        // Coefficients of up to two words, exponents close enough that the one with
        // the larger exponent, scaled to the other's, still has at most 34 digits: the
        // sum or difference is exact at the smaller exponent, the preferred one, unless
        // it reaches 10^34.
        if ((xh ^ yh) as u64) >> 49 == 0 {
            // One exponent and one sign: the two-word sum, exact below 10^34.
            let (lo, c) = add64(x.ubdLo64 as u64, y.ubdLo64 as u64, 0);
            let hi = ((xh as u64) & ADDSUB_TTE_HI49) + ((yh as u64) & ADDSUB_TTE_HI49) + c;
            let (_, bw) = sub64(lo, pow10_128_dw0(34) as u64, 0);
            let (_, bw) = sub64(hi, pow10_128_dw1(34) as u64, bw);
            if bw != 0 {
                return D128::new(lo as i64, (xh & !(ADDSUB_TTE_HI49 as i64)) | hi as i64);
            }
        } else if ((xh ^ yh) as u64) >> 50 == 0 {
            // One exponent, opposite signs: the two-word difference that did not borrow,
            // chosen by selects. Its magnitude is at most the larger operand's, below
            // 10^34, so it is exact: no digit count and no 10^34 check. An exact zero is
            // +0.
            let (lo, b) = sub64(x.ubdLo64 as u64, y.ubdLo64 as u64, 0);
            let (hi, bw) = sub64(
                (xh as u64) & ADDSUB_TTE_HI49,
                (yh as u64) & ADDSUB_TTE_HI49,
                b,
            );
            let m = 0u64.wrapping_sub(bw); // all ones when y's magnitude was the larger
            let (nlo, nb) = sub64(0, lo, 0);
            let (nhi, _) = sub64(0, hi, nb);
            let lo = (lo & !m) | (nlo & m);
            let hi = (hi & !m) | (nhi & m);
            let mut sign = (xh ^ ((bw as i64) << 49)) & ADDSUB_TTE_SIGN;
            if (hi | lo) == 0 {
                sign = 0; // an exact cancellation: +0
            }
            return D128::new(lo as i64, (xh & ADDSUB_TTE_EXP_MASK) | sign | hi as i64);
        }
        let (al, ah, bl, bh) = if xh < yh {
            (y.ubdLo64 as u64, yh, x.ubdLo64 as u64, xh)
        } else {
            (x.ubdLo64 as u64, xh, y.ubdLo64 as u64, yh)
        };
        let (a1, b1) = ((ah as u64) & ADDSUB_TTE_HI49, (bh as u64) & ADDSUB_TTE_HI49);
        let gap = (ah >> 50) - (bh >> 50);
        let mut da = 0; // a's digits; a gap of 0 always fits, so it is not counted then
        if gap != 0 {
            da = digitLen_u128(al, a1);
        }
        if gap <= 34 - da {
            let (t0, t1) = (pow10_128_dw0(gap) as u64, pow10_128_dw1(gap) as u64);
            let (hi, lo) = mul64(al, t0);
            let mut hi = hi
                .wrapping_add(al.wrapping_mul(t1))
                .wrapping_add(a1.wrapping_mul(t0));
            let mut lo = lo;
            let mut sign = ah & ADDSUB_TTE_SIGN;
            if (ah ^ bh) & ADDSUB_TTE_SIGN == 0 {
                let (l, c) = add64(lo, bl, 0);
                let (h, _) = add64(hi, b1, c);
                lo = l;
                hi = h;
            } else {
                let (l, b) = sub64(lo, bl, 0);
                let (h, b) = sub64(hi, b1, b);
                // A borrow means b's magnitude was the larger: the negation and b's
                // sign, by selects (the borrow goes either way on aligned data).
                let (nl, nb) = sub64(0, l, 0);
                let (nh, _) = sub64(0, h, nb);
                lo = if b != 0 { nl } else { l };
                hi = if b != 0 { nh } else { h };
                sign ^= (b as i64) << 49;
                if hi | lo == 0 {
                    sign = 0; // an exact cancellation: +0
                }
            }
            let (_, bw) = sub64(lo, pow10_128_dw0(34) as u64, 0);
            let (_, bw) = sub64(hi, pow10_128_dw1(34) as u64, bw);
            if bw != 0 {
                return D128::new(lo as i64, (bh & ADDSUB_TTE_EXP_MASK) | sign | hi as i64);
            }
        } else if da != 0 {
            // The result rounds (GoUbdKernelGapWorkOrder.md L5). a is scaled to 34
            // digits, p = a * 10^m, and the result is p + or - b / 10^d at the exponent
            // exp = bExp + d. b / 10^d is rounded half up by adding half of 10^d first:
            // q, and the remainder rb of b + half, which is 0 exactly at a tie. Past
            // d = 34, b is below half a unit: q = 0 and it only says the result is
            // inexact.
            let m = 34 - da;
            let d = gap - m;
            let mut exp = (bh >> 50) + d;
            let (t0, t1) = (pow10_128_dw0(m) as u64, pow10_128_dw1(m) as u64);
            let (sh, sl) = mul64(al, t0);
            let mut sh = sh
                .wrapping_add(al.wrapping_mul(t1))
                .wrapping_add(a1.wrapping_mul(t0));
            let mut sl = sl;
            let (mut q0, mut q1, mut rb0, mut rb1, mut h0, mut h1) =
                (0u64, 0u64, 1u64, 0u64, 0u64, 0u64);
            if d <= 34 {
                let (d0, d1) = (pow10_128_dw0(d) as u64, pow10_128_dw1(d) as u64);
                h0 = (d0 >> 1) | (d1 << 63);
                h1 = d1 >> 1;
                let (tl, c) = add64(bl, h0, 0);
                let (th, _) = add64(b1, h1, c);
                // (th:tl) / 10^d by the reciprocal (finalize_tte.rs).
                (q0, q1, rb0, rb1) = divRemPow10_recip128(tl, th, d);
            }
            let tie = rb0 | rb1 == 0;
            let sign = ah & ADDSUB_TTE_SIGN; // p is the larger magnitude
            if (ah ^ bh) & ADDSUB_TTE_SIGN == 0 {
                let (l, c) = add64(sl, q0, 0);
                sl = l;
                sh = sh.wrapping_add(q1).wrapping_add(c);
                let (_, bw) = sub64(sl, pow10_128_dw0(34) as u64, 0);
                let (_, bw) = sub64(sh, pow10_128_dw1(34) as u64, bw);
                if bw == 0 {
                    // 35 digits: round once more, at exp + 1, from the truncated sum
                    // (less the unit q's rounding added) and whether anything below it
                    // is nonzero.
                    let (_, lt) = sub64(rb0, h0, 0);
                    let (_, lt) = sub64(rb1, h1, lt);
                    if d <= 34 && lt != 0 {
                        let (l, c) = sub64(sl, 1, 0);
                        sl = l;
                        sh = sh.wrapping_sub(c);
                    }
                    let sticky = d > 34 || rb0 != h0 || rb1 != h1;
                    let (l, h, u, _) = divRemPow10_recip128(sl, sh, 1);
                    sl = l;
                    sh = h;
                    if u > 5 || (u == 5 && (sticky || sl & 1 != 0)) {
                        let (l, c) = add64(sl, 1, 0);
                        sl = l;
                        sh = sh.wrapping_add(c);
                    }
                    exp += 1;
                } else if tie {
                    sl &= !1; // a tie: the even neighbour
                }
            } else {
                let (l, c) = sub64(sl, q0, 0);
                sl = l;
                sh = sh.wrapping_sub(q1).wrapping_sub(c);
                if tie {
                    // p - b / 10^d lies halfway between s and s + 1: the even one.
                    let (l, c) = add64(sl, sl & 1, 0);
                    sl = l;
                    sh = sh.wrapping_add(c);
                }
                let (_, bw) = sub64(pow10_128_dw0(33) as u64, sl, 0);
                let (_, bw) = sub64(pow10_128_dw1(33) as u64, sh, bw);
                if bw == 0 {
                    // At most 10^33: a digit was lost to the scale. For d up to 4 the
                    // exact difference at bExp still fits two words; it is rounded to 34
                    // digits from there.
                    if d > 4 {
                        break 'slow;
                    }
                    let (g0, g1) = (pow10_128_dw0(gap) as u64, pow10_128_dw1(gap) as u64);
                    let (h, l) = mul64(al, g0);
                    let h = h
                        .wrapping_add(al.wrapping_mul(g1))
                        .wrapping_add(a1.wrapping_mul(g0));
                    let (l, c) = sub64(l, bl, 0);
                    let (h, _) = sub64(h, b1, c);
                    sl = l;
                    sh = h;
                    exp = bh >> 50;
                    let j = digitLen_u128(sl, sh) - 34;
                    if j > 0 {
                        let (j0, j1) = (pow10_128_dw0(j) as u64, pow10_128_dw1(j) as u64);
                        let (l, c) = add64(sl, (j0 >> 1) | (j1 << 63), 0);
                        let h = sh.wrapping_add(j1 >> 1).wrapping_add(c);
                        let (l, h, r0, r1) = divRemPow10_recip128(l, h, j);
                        sl = l;
                        sh = h;
                        if r0 | r1 == 0 {
                            sl &= !1; // a tie: the even neighbour
                        }
                        exp += j;
                    }
                }
            }
            let (_, bw) = sub64(sl, pow10_128_dw0(34) as u64, 0);
            let (_, bw) = sub64(sh, pow10_128_dw1(34) as u64, bw);
            if bw != 0 && exp <= 6111 {
                return D128::new(sl as i64, (exp << 50) | sign | sh as i64);
            }
        }
    }
    if is_sub {
        d128_subtract_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
    } else {
        d128_add_slow_rnd_ctxnull(x, y, Round::ROUND_TIES_TO_EVEN, None)
    }
}
#[inline(always)]
pub(crate) fn d128_add_rnd(x: D128, y: D128, rnd: Round) -> D128 {
    d128_add_rnd_ctxnull(x, y, rnd, None)
}
#[inline(always)]
pub(crate) fn d128_add_ctx(x: D128, y: D128, ctx: &Context) -> D128 {
    d128_add_rnd_ctxnull(x, y, ctx.round, Some(ctx))
}

// Fast entry: same sign and exponent, and both coefficients below 2^64,
// returns directly (no rounding, no flags). Every other case tail-calls the
// out-of-line d128_add_slow_rnd_ctxnull.
#[inline(always)]
pub(crate) fn d128_add_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // The slow entry is #[inline(never)]; this body stays tiny and inlines (via
    // _tte/_rnd/_ctx) into the operator.
    // One test: (xHi ^ yHi) | xHi << 15 == 0 holds exactly when the high words
    // are equal (same qExp and sign) and hold no coefficient bits, which also
    // excludes the non-finite values (their coefficient bits are set).
    if ((x.ubdHi64 ^ y.ubdHi64) | (x.ubdHi64 << 15)) == 0 {
        // The sum is below 2^65, so canonical; its carry goes into x's high
        // word, whose qExp and sign carry through unchanged.
        let sum = add_128_128x128(x.ubdLo64, x.ubdHi64, y.ubdLo64, 0);
        return D128::new(sum.dw0(), sum.dw1());
    }
    if rounding == Round::ROUND_TIES_TO_EVEN && ctxnull.is_none() {
        // A caller whose rounding direction is a variable: ties to even without a
        // context takes d128_add_tte's word paths (its inline test is the one above).
        return d128_add_slow_tte(x, y);
    }
    if rounding == Round::ROUND_05_UP {
        // Checked here, not in the slow entry, so that entry stays as it was.
        return d128_add05Up_ctxnull(x, y, ctxnull);
    }
    d128_add_slow_rnd_ctxnull(x, y, rounding, ctxnull)
}

/// Slow entry: the non-finite, zero, and general finite-nonzero cases. Kept out
/// of line so the fast entry stays small.
#[inline(never)]
pub(crate) fn d128_add_slow_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // Aligned operands whose coefficients sum below 2^112, ahead of the cold
    // ladder. hi49_sum fitting in 48 bits proves BOTH operands finite (nonfinite
    // coefficients are >= 10^34, whose bit 48 is set). The same sign adds the
    // two-word coefficients; otherwise the signs differ and the magnitudes
    // subtract. Both coefficients are canonical and unscaled, so the
    // difference is < 10^34 and packs raw; swapped means |x| < |y|, and the
    // result takes the larger magnitude's sign. Mirror of the subtract slow
    // entry's first test.
    let x_hi49 = d128_hi49(x);
    let y_hi49 = d128_hi49(y);
    let hi49_sum = x_hi49.wrapping_add(y_hi49);
    if ushr_64_64(hi49_sum, 48) == 0 && d128_qExp(x) == d128_qExp(y) {
        if d128_qExpAndSignBit(x) == d128_qExpAndSignBit(y) {
            // Same sign, coefficients of up to 112 bits: the two-word sum.
            // hi49_sum < 2^48, so the sum never carries into the qExp field and
            // x's qExp and sign carry through in its high word.
            let sum = add_128_128x128(x.ubdLo64, x.ubdHi64, y.ubdLo64, y_hi49);
            return D128::new(sum.dw0(), sum.dw1());
        }
        verify!("", d128_signFlag(x) != d128_signFlag(y));
        let ds = subAbs_d128swap_128x128(x.ubdLo64, x_hi49, y.ubdLo64, y_hi49);
        if isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1()) {
            return d128_zero(rounding == Round::ROUND_TOWARD_NEGATIVE, d128_qExp(x));
        }
        let result_qexp_and_sign = d128_qExpAndSignBit(x) ^ (ds.swap as i64);
        return D128::from_qexpsign_coeff(result_qexp_and_sign, ds.diff128());
    }
    if d128_isNotFinite(x) || d128_isNotFinite(y) {
        return addNonFinite_rnd_ctxnull(x, y, ctxnull);
    }
    if d128_isZero(x) {
        if d128_isZero(y) {
            let result_sign = (d128_signFlag(x) && d128_signFlag(y))
                || (d128_signFlag(x) != d128_signFlag(y)
                    && rounding == Round::ROUND_TOWARD_NEGATIVE);
            return d128_zero(result_sign, d128_qExp(x).min(d128_qExp(y)));
        }
        return preferMinimumQExp_exact(y, d128_qExp(x));
    }
    if d128_isZero(y) {
        return preferMinimumQExp_exact(x, d128_qExp(y));
    }
    addFnzFnz_rnd_ctxnull(x, y, rounding, ctxnull)
}

// Finite-nonzero + finite-nonzero add core: nearly aligned operands are
// aligned exactly, the rest go to the unaligned kernels. Subtract delegates
// here through subtract(x, y) = add(x, negate(y)), so it is module-internal
// rather than file-private.
#[inline(never)]
pub(crate) fn addFnzFnz_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    // pub(crate) (was file-private) so d128_arith_sub.rs's negate-and-add path can
    // reach it.
    let q_aligned = d128_qExp(x).min(d128_qExp(y));
    let abs_x_shift = d128_qExp(x) - q_aligned; // one is zero
    let abs_y_shift = d128_qExp(y) - q_aligned; // one is zero
    if abs_x_shift + abs_y_shift <= 4 {
        // nearly aligned — align without overflowing the 128-bit coefficient.
        let x_coeff_aligned = if abs_x_shift == 0 {
            d128_u128(x)
        } else {
            mulPow10_128_128(x.ubdLo64, d128_hi49(x), abs_x_shift)
        };
        let y_coeff_aligned = if abs_y_shift == 0 {
            d128_u128(y)
        } else {
            mulPow10_128_128(y.ubdLo64, d128_hi49(y), abs_y_shift)
        };

        let result_sign: bool;
        let result_coeff: U128;
        if d128_signFlag(x) == d128_signFlag(y) {
            result_sign = d128_signFlag(x);
            result_coeff = add_128_128x128(
                x_coeff_aligned.dw0(),
                x_coeff_aligned.dw1(),
                y_coeff_aligned.dw0(),
                y_coeff_aligned.dw1(),
            );
        } else {
            let ds = subAbs_d128swap_128x128(
                x_coeff_aligned.dw0(),
                x_coeff_aligned.dw1(),
                y_coeff_aligned.dw0(),
                y_coeff_aligned.dw1(),
            );
            if isZero_bool_128(ds.diff128().dw0(), ds.diff128().dw1()) {
                return d128_zero(rounding == Round::ROUND_TOWARD_NEGATIVE, q_aligned);
            }
            result_sign = d128_signFlag(x) != ds.swap;
            result_coeff = ds.diff128();
        }
        if isLt_pow10_34_bool_128(result_coeff.dw0(), result_coeff.dw1()) {
            return D128::from_sign_qexp_coeff(result_sign, q_aligned, result_coeff);
        }
        return finalize_128_ctxnull(
            result_sign,
            q_aligned,
            result_coeff,
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    // unaligned
    if d128_signFlag(x) == d128_signFlag(y) {
        addFnzFnzUnalignedLikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    } else {
        addFnzFnzUnalignedUnlikeSign_rnd_ctxnull(x, y, rounding, ctxnull)
    }
}

#[inline(never)]
fn addFnzFnzUnalignedLikeSign_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    let x_q = d128_qExp(x);
    let y_q = d128_qExp(y);
    verify!("", x_q != y_q);
    verify!("", d128_signFlag(x) == d128_signFlag(y));

    let m: D128;
    let n: D128;
    let m_q: i64;
    let n_q: i64;
    if x_q > y_q {
        m = x;
        n = y;
        m_q = x_q;
        n_q = y_q;
    } else {
        m = y;
        n = x;
        m_q = y_q;
        n_q = x_q;
    }
    let m_digit_len = d128_digitLen(m);
    let q_delta = m_q - n_q;
    verify!("", q_delta > 0);
    let headroom = 34 - m_digit_len;
    let shift_left = headroom.max(0).min(q_delta);
    let mut z_coeff = if shift_left == 0 {
        d128_u128(m)
    } else {
        mulPow10_128_128(m.ubdLo64, d128_hi49(m), shift_left)
    };
    let q_align = m_q - shift_left;
    let shift_right = q_align - n_q;
    // MQ FAST TAIL: gap fully absorbed into m's headroom (shift_right == 0), so n
    // already sits at the result scale and, being the same sign, its coefficient
    // simply adds. The sum is EXACT: skip the div-by-zero and residue finalize.
    if shift_right == 0 {
        let n_coeff = d128_u128(n);
        let sum = add_128_128x128(z_coeff.dw0(), z_coeff.dw1(), n_coeff.dw0(), n_coeff.dw1());
        if isLt_pow10_34_bool_128(sum.dw0(), sum.dw1()) {
            return D128::from_sign_qexp_coeff(d128_signFlag(m), q_align, sum);
        }
        return finalize_128_ctxnull(
            d128_signFlag(m),
            q_align,
            sum,
            RESIDUE_EXACT,
            rounding,
            ctxnull,
        );
    }
    // Fully Swamped fast path: n lies strictly below the result's least-
    // significant digit (shift_right > digitLen(n)), so its whole value is a
    // strictly-less-than-half sticky residue and adds nothing to the coefficient.
    // This is the dominant (~95%) far case; skip the wide divide and the add.
    // Output is identical to the divide path, which returns quot=0 / RESIDUE_LT_HALF.
    // (Borderline Swamped — shift_right == digitLen(n) — is NOT taken here: its
    // residue is leading-digit-derived, so it falls through to the divide path.)
    if shift_right >= 35 || shift_right > d128_digitLen(n) {
        // z_coeff is m filled to <= 34 digits (< 10^34, nonzero); take the
        // specialized no-trim Fully Swamped entry. The discarded n is strictly
        // less than half a ULP, so the residue is LT_HALF.
        return finalizeSwampedFnz_128_ctxnull(
            d128_signFlag(m),
            q_align,
            z_coeff,
            RESIDUE_LT_HALF,
            rounding,
            ctxnull,
        );
    }
    let qr = div_128_pow10_checked_q128res(d128_u128(n), shift_right);
    let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
    let residue = qr.residue;
    z_coeff = add_128_128x128(z_coeff.dw0(), z_coeff.dw1(), q.dw0(), q.dw1());
    finalizeAddSubFnz_128_ctxnull(
        d128_signFlag(m),
        q_align,
        z_coeff,
        residue,
        rounding,
        ctxnull,
    )
}

fn addFnzFnzUnalignedUnlikeSign_rnd_ctxnull(
    x: D128,
    y: D128,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    verify!("", d128_qExp(x) != d128_qExp(y));
    verify!("", d128_signFlag(x) != d128_signFlag(y));
    let cmp = cmpMagFnzFnz(x, y);
    if cmp > 0 {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(x), x, y, rounding, ctxnull)
    } else if cmp < 0 {
        subMagUnalignedFnzFnz_rnd_ctxnull(d128_signFlag(y), y, x, rounding, ctxnull)
    } else {
        d128_zero(
            rounding == Round::ROUND_TOWARD_NEGATIVE,
            d128_qExp(x).min(d128_qExp(y)),
        )
    }
}

fn addNonFinite_rnd_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    if d128_isNaN(x) || d128_isNaN(y) {
        return ctxNanOperand2_ctxnull(ctxnull, x, y);
    }
    // at least one is Infinite
    verify!("", d128_isInfinite(x) || d128_isInfinite(y));
    if d128_isFinite(x) {
        return y;
    }
    if d128_isFinite(y) {
        return x;
    }
    if d128_signFlag(x) == d128_signFlag(y) {
        return x;
    }
    ctxSignalInvalidOperation_ctxnull(
        ctxnull,
        InvalidCause::MAGNITUDE_SUBTRACTION_OF_INFINITIES,
        D128_QNAN0,
    )
}

// MARK: - Shared helpers

/// Lowers x's exponent toward otherExp by scaling its coefficient up into the
/// free digits, exactly (the value is unchanged). Returns x unchanged when
/// there is no headroom or otherExp >= qExp(x). Shared with fma.
pub(crate) fn preferMinimumQExp_exact(x: D128, otherExp: i64) -> D128 {
    let x_sign = d128_signFlag(x);
    let x_q = d128_qExp(x);
    let x_coeff = d128_u128(x);
    let delta = x_q - otherExp;
    if delta <= 0 {
        return x;
    }
    let headroom = (34 - d128_digitLen(x)).max(0);
    if headroom == 0 {
        return x;
    }
    let exp_room = x_q + 6176;
    let shift_left = headroom.min(delta).min(exp_room);
    let z_coeff = if shift_left == 0 {
        x_coeff
    } else {
        mulPow10_128_128(x_coeff.dw0(), x_coeff.dw1(), shift_left)
    };
    let z_q = x_q - shift_left;
    verify!("", isCanonical34_128(z_q, z_coeff));
    D128::from_sign_qexp_coeff(x_sign, z_q, z_coeff)
}

/// The round-05up route for add (round05_up.rs): toward zero, then fix the last
/// digit.
#[inline(never)]
pub(crate) fn d128_add05Up_ctxnull(x: D128, y: D128, ctxnull: Option<&Context>) -> D128 {
    let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
    let t = d128_add_slow_rnd_ctxnull(x, y, Round::ROUND_TOWARD_ZERO, Some(&tz));
    round05Up_finish_ctxnull(t, &tz, ctxnull)
}
