// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The trigonometric functions in fixed point. The half-revolution kernels: sin and cos of pi g
// from a table of step 1/1024 and short series in 192 bits; for g below 2^-12 the series
// alone, on pi g normalized; tan and cot as sin times a Newton reciprocal of cos, and the
// reverse. sin, cos and tan of x through |x| / pi with 512 bits of 1/pi, its integer part
// split off exactly and its fraction folded as d128_trig_pi.rs does, then the same kernels; a
// 4-word series near 0. The inverse functions: the angle of a point (x, y) from a table of
// atan((2j + 1)/128), j from 0 to 63, one division and a short series; for y/x below 2^-11
// the series alone; asin and acos through the root of 1 - a^2 by a Newton reciprocal root.
// Like fixed_point_hyperbolic.rs's function, each returns Some(the correctly rounded result),
// with its flags in ctxnull, when its error bound decides the rounding, and None, with no
// result and no flags, when it does not; the caller then takes the base-2 float kernel
// (base2_float_kernel.rs).
//
// Ported from decimal128-c c8ddff1, 4c4a943, 853412f and e54a7fb (core/src/FixedPointTrig.c,
// core/include/FixedPointTrig.h).
//
// In Rust: C's out-parameters are return values (Option of the result), C's F3 is
// FixedThreeWords and its f3_* functions those of fixed_point_exp_log.rs, C's Base2Float256 is
// Base2Float<4>, and C's word pointers are slices.

use super::base2_float_arithmetic::{Base2Float, floorToInteger, sqrtDouble};
use super::base2_float_kernel::{TrigFunction, TrigPiFunction};
use super::base2_float_tables::BASE2_FLOAT_PI;
use super::elementary_tables::{FIXED_FACT, FIXED_P10, FIXED_P10_SHIFT};
use super::fixed_point_elementary::{fixedDecimal, fixedNudge, roundFixed};
use super::fixed_point_exp_log::{
    FixedThreeWords, fixedAdd, fixedLoad, fixedMultiply, fixedSquare, fixedSubtract, fixedTen,
    fixedThree, unsigned128DividedByPow10, wordsDecimal, wordsMultiply, wordsShiftRight,
    wordsToUnsigned128,
};
use super::fixed_point_trig_tables::{
    TRIG_ATAN_MID, TRIG_INV_PI, TRIG_ODD_INV, TRIG_PI_OVER_4, TRIG_SIN, TRIG_VERS,
};
use super::*;
use crate::primitive::*;

/// The 4-word binary floating point (C's Base2Float256).
type Base2Float256 = Base2Float<4>;

/// 2^-64, 2^-128 and 2^64 (C's 0x1p-64, 0x1p-128 and 0x1p64).
const TWO_TO_MINUS_64: f64 = f64::from_bits((1023 - 64) << 52);
const TWO_TO_MINUS_128: f64 = f64::from_bits((1023 - 128) << 52);
const TWO_TO_64: f64 = f64::from_bits((1023 + 64) << 52);

/// v times 10^e10, v at least 10^-42 and below 2^128, rounded, its relative error being
/// below 2^-(window + 114) (a 34-digit value is below 2^113 units).
#[inline(always)]
fn roundValue(
    v: Base2Float256,
    e10: i64,
    window: i64,
    neg: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let m = [0, v.w[0], v.w[1], v.w[2], v.w[3]]; // v = m / 2^(320 - v.e)
    // C: 0.30102999566398120, the same double
    let guess = floorToInteger(((v.e as f64) - 1.0) * core::f64::consts::LOG10_2);
    let (z, aboveHalf, d) = fixedDecimal(&m, 5, 320 - v.e, guess, window)?;
    Some(roundFixed(
        neg,
        z,
        aboveHalf,
        d - 33 + e10,
        rounding,
        ctxnull,
    ))
}

/// sin t / t = 1 - t^2/3! + t^4/5! - ..., for t below 2^-9.9: ten terms leave out less than
/// 2^-250.
#[inline(always)]
fn sinOverT(t2: Base2Float256) -> Base2Float256 {
    let one = Base2Float256::of(1);
    let mut s = one;
    for n in (1..=10u64).rev() {
        s = one.sub(t2.mul(s).divw((2 * n) * (2 * n + 1)));
    }
    s
}

/// cos t = 1 - t^2/2! + t^4/4! - ...
#[inline(always)]
fn cosSeries(t2: Base2Float256) -> Base2Float256 {
    let one = Base2Float256::of(1);
    let mut s = one;
    for n in (1..=10u64).rev() {
        s = one.sub(t2.mul(s).divw((2 * n - 1) * (2 * n)));
    }
    s
}

/// The 192-bit fraction a shifted left by 2, its top 2 bits being 0.
#[inline(always)]
fn fixedShiftLeft2(a: FixedThreeWords) -> FixedThreeWords {
    fixedThree(
        a.w0 << 2,
        (a.w1 << 2) | (a.w0 >> 62),
        (a.w2 << 2) | (a.w1 >> 62),
    )
}

#[inline(always)]
fn fixedShiftLeft1(a: FixedThreeWords) -> FixedThreeWords {
    fixedThree(
        a.w0 << 1,
        (a.w1 << 1) | (a.w0 >> 63),
        (a.w2 << 1) | (a.w1 >> 63),
    )
}

/// a shifted left by z, 0 <= z < 64, its top z bits being 0.
#[inline(always)]
fn fixedShiftLeft(a: FixedThreeWords, z: i64) -> FixedThreeWords {
    if z == 0 {
        return a;
    }
    fixedThree(
        a.w0 << z,
        (a.w1 << z) | (a.w0 >> (64 - z)),
        (a.w2 << z) | (a.w1 >> (64 - z)),
    )
}

/// a shifted right by s, s at least 0 (C's f3_shr).
#[inline(always)]
fn fixedShiftRight(a: FixedThreeWords, s: i64) -> FixedThreeWords {
    let mut r = [0u64; 3];
    wordsShiftRight(&mut r, 3, &[a.w0, a.w1, a.w2], 3, s);
    fixedThree(r[0], r[1], r[2])
}

/// 1/(2d) for d in [0.5, 1), in (0.5, 1): two Newton steps from a double, 53 -> 106 -> 212
/// bits. Each step is at most the true value (1/d (1 - (1 - dY)^2)), and the products are
/// low, so Y never passes 1. The result is low by below 4 last bits.
#[inline(always)]
fn halfReciprocal(d: FixedThreeWords) -> FixedThreeWords {
    let y = 0.5 / ((d.w2 as f64) * TWO_TO_MINUS_64 + (d.w1 as f64) * TWO_TO_MINUS_128);
    let mut r = fixedThree(
        0,
        0,
        if y >= 1.0 {
            u64::MAX
        } else {
            (y * TWO_TO_64) as u64
        },
    );
    let half = fixedThree(0, 0, 1u64 << 63);
    for _ in 0..2 {
        // r += 2 r (1/2 - d r)
        let p = fixedMultiply(d, r);
        if (p.w2 >> 63) != 0 {
            r = fixedSubtract(r, fixedShiftLeft1(fixedMultiply(r, fixedSubtract(p, half))));
        } else {
            r = fixedAdd(r, fixedShiftLeft1(fixedMultiply(r, fixedSubtract(half, p)))).0;
        }
    }
    r
}

/// From s2 = s^2, below 2^-16.7: p = 1/3! - s^2/5! + ... + s^14/17! and q = 1/2! - s^2/4! +
/// ... + s^14/16!, so that sin s = s - s s^2 p and vers s = 1 - cos s = s^2 q. They leave out
/// s^19/19! and s^18/18!, below 2^-215 and 2^-202, and are low by below 4 last bits. Returns
/// (p, q).
#[inline(always)]
fn sinVersSeries(s2: FixedThreeWords) -> (FixedThreeWords, FixedThreeWords) {
    let mut p = fixedLoad(&FIXED_FACT[17]);
    let mut q = fixedLoad(&FIXED_FACT[16]);
    let mut i = 15;
    while i >= 3 {
        p = fixedSubtract(fixedLoad(&FIXED_FACT[i]), fixedMultiply(s2, p));
        i -= 2;
    }
    i = 14;
    while i >= 2 {
        q = fixedSubtract(fixedLoad(&FIXED_FACT[i]), fixedMultiply(s2, q));
        i -= 2;
    }
    (p, q)
}

/// The rotation by an angle A of the table: from sin s and vers s = 1 - cos s to sin(A + s)
/// and vers(A + s), with sin A and vers A from the table.
///   sin(A + s) = sin A - sin A vers s + sin s - vers A sin s
///   vers(A + s) = vers A + vers s - vers A vers s + sin A sin s
/// Every term is in [0, 1), and the sums are too; the arithmetic wraps, so the order is free.
#[inline(always)]
fn rotate(sinA: &[u64; 3], versA: &[u64; 3], sn: &mut FixedThreeWords, vs: &mut FixedThreeWords) {
    let sa = fixedLoad(sinA);
    let va = fixedLoad(versA);
    let s = fixedAdd(
        fixedSubtract(sa, fixedMultiply(sa, *vs)),
        fixedSubtract(*sn, fixedMultiply(va, *sn)),
    )
    .0;
    let v = fixedAdd(
        fixedSubtract(fixedAdd(va, *vs).0, fixedMultiply(va, *vs)),
        fixedMultiply(sa, *sn),
    )
    .0;
    *sn = s;
    *vs = v;
}

/// m / 2^sh times 10^e10, m three words, rounded: sh at least 0 is made at least 192 by three
/// words below m. A negative sh (from a large tan or cot) leaves m / 2^sh a whole number, with no
/// fraction bits to round by: fixedDecimal, which cannot take that shift, would decline it,
/// below 10^34 as within any window of 0 and above it as more than 34 digits. It is declined
/// here.
#[inline(always)]
fn roundWords(
    m: FixedThreeWords,
    sh: i64,
    e10: i64,
    window: i64,
    neg: bool,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    if sh < 0 {
        return None;
    }
    let w = [0, 0, 0, m.w0, m.w1, m.w2];
    let top = if m.w2 != 0 {
        128 + bitLen_u64(m.w2)
    } else if m.w1 != 0 {
        64 + bitLen_u64(m.w1)
    } else {
        bitLen_u64(m.w0)
    };
    // C: 0.30102999566398120, the same double
    let guess = floorToInteger(((top - sh - 1) as f64) * core::f64::consts::LOG10_2);
    let (z, aboveHalf, d) = fixedDecimal(&w, 6, sh + 192, guess, window)?;
    Some(roundFixed(
        neg,
        z,
        aboveHalf,
        d - 33 + e10,
        rounding,
        ctxnull,
    ))
}

/// fn of pi g for the g that base2FloatTrigPi takes: for cos, at least 10^-18.
pub(crate) fn fixedPointTrigPi(
    fn_: TrigPiFunction,
    neg: bool,
    n: u128,
    k: i64,
    a: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let sci = digitLen_u128(n as u64, (n >> 64) as u64) - k; // g is below 10^sci
    if sci <= -40 {
        // the series' second term is below 10^-79 of the first
        if (fn_ != TrigPiFunction::TRIG_PI_FUNCTION_SIN)
            && (fn_ != TrigPiFunction::TRIG_PI_FUNCTION_TAN)
        {
            return None; // not taken: see the caller
        }
        // pi n / 2^a / 100, times 10^(2 - k), below 10^33 for fixedDecimal: sin a little
        // below, tan a little above
        let v = Base2Float256::load(&BASE2_FLOAT_PI, 2)
            .mul(Base2Float256::of128(n))
            .scale(-a)
            .divPow10w(2);
        return roundValue(v, 2 - k, 130, neg, rounding, ctxnull);
    }
    let mut o = [0u64; 7];
    let sh = wordsDecimal(&mut o, n, -k) + a; // g = o / 2^sh, o at least 2^255
    trigPiOfWords(fn_, neg, &o, 7, sh, 250, rounding, ctxnull)
}

/// fn of pi g, g = o / 2^sh in (0, 1/4], o of no words (at most 10) and at least 2^255, its
/// relative error below 2^-rel.
fn trigPiOfWords(
    fn_: TrigPiFunction,
    neg: bool,
    o: &[u64],
    no: usize,
    sh: i64,
    rel: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    // sin pi g = sn / 2^(192 + zs), vers pi g = vs / 2^192
    let mut sn: FixedThreeWords;
    let mut vs: FixedThreeWords;
    let zs: i64;
    let mut top = no - 1;
    while o[top] == 0 {
        top -= 1;
    }
    let bits = 64 * top as i64 + bitLen_u64(o[top]); // g in [2^(bits - 1 - sh), 2^(bits - sh))
    let zg = sh - bits; // g = G 2^-zg, G in [1/2, 1)
    if (fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS) && (zg >= 61) {
        // 1 - (pi g)^2/2, below a tenth of a unit from 1
        return Some(fixedNudge(neg, 1, 0, false, rounding, ctxnull));
    }
    if zg >= 13 {
        // g below 2^-12: t = pi g = T 2^(2 - zg), T = (pi/4) G in [0.39, 0.79)
        let mut gw = [0u64; 3];
        wordsShiftRight(&mut gw, 3, o, no, bits - 192); // G's 192 bits, low by below 1
        let t = fixedMultiply(fixedLoad(&TRIG_PI_OVER_4), fixedThree(gw[0], gw[1], gw[2]));
        let tt = fixedSquare(t); // t^2 = tt 2^(4 - 2 zg), 2 zg - 4 at least 22
        let t2 = fixedShiftRight(tt, 2 * zg - 4);
        let (p, q) = sinVersSeries(t2);
        sn = fixedSubtract(t, fixedMultiply(t, fixedMultiply(t2, p)));
        vs = fixedMultiply(t2, q);
        zs = zg - 2;
    } else {
        // g = j/1024 + h, h below 2^-10, and s = pi h below 2^-8.3
        let mut f = [0u64; 4];
        wordsShiftRight(&mut f, 4, o, no, sh - 256); // g's 256 fraction bits
        let j = (f[3] >> 54) as usize;
        let h = fixedThree(f[1], f[2], f[3] & ((1u64 << 54) - 1));
        let s = fixedMultiply(fixedLoad(&TRIG_PI_OVER_4), fixedShiftLeft2(h));
        let s2 = fixedSquare(s);
        let (p, q) = sinVersSeries(s2);
        sn = fixedSubtract(s, fixedMultiply(s, fixedMultiply(s2, p)));
        vs = fixedMultiply(s2, q);
        rotate(&TRIG_SIN[j], &TRIG_VERS[j], &mut sn, &mut vs);
        zs = 0;
    }
    // Error. Table: g's 192 bits are low by below 1 last bit (2^-192), so s is by below 1 +
    // pi/4 + 1; the series are low by below 4; the rotation adds 0.5 for each table value and
    // below 1 for each product: sin and vers are within 16 last bits, 2^-188, and sin is at
    // least sin(pi 2^-12), above 2^-10.4: within 2^-177.6 of it. Series: T is within 3 of its
    // last bits and T at least 0.39, so sin is within 2^-188 of it, vers within 2^-190. cos =
    // 1 - vers is at least cos(pi/4), above 2^-0.6: within 2^-187.4 of it. The reciprocals are
    // low by below 4 last bits of 1/2 and the products by 1: tan and cot are within 2^-177.4
    // of them.
    // Windows: R - 114, R being 177 or 187. An error of g below 2^-rel of it adds below
    // 2^(1 - rel) to each result (sin pi g, cos pi g, tan pi g and cot pi g change by at most
    // 1.6 times as much as g, relatively, for g in (0, 1/4]): the windows are at most rel -
    // 116.
    let cap = rel - 116;
    if cap < 20 {
        return None;
    }
    // 1 - vers; for a g below about 2^-96 vers is 0 in 192 bits, and 1 - 2^-192 stands for 1
    let c = if (vs.w0 | vs.w1 | vs.w2) == 0 {
        fixedThree(u64::MAX, u64::MAX, u64::MAX)
    } else {
        fixedSubtract(fixedThree(0, 0, 0), vs)
    };
    let cap62 = if cap < 62 { cap } else { 62 };
    match fn_ {
        TrigPiFunction::TRIG_PI_FUNCTION_SIN => {
            roundWords(sn, 192 + zs, 0, cap62, neg, rounding, ctxnull)
        }
        TrigPiFunction::TRIG_PI_FUNCTION_COS => roundWords(
            c,
            192,
            0,
            if cap < 72 { cap } else { 72 },
            neg,
            rounding,
            ctxnull,
        ),
        TrigPiFunction::TRIG_PI_FUNCTION_TAN => {
            // sin / cos = 2 sin (1/(2 cos))
            roundWords(
                fixedMultiply(sn, halfReciprocal(c)),
                191 + zs,
                0,
                cap62,
                neg,
                rounding,
                ctxnull,
            )
        }
        TrigPiFunction::TRIG_PI_FUNCTION_COT => {
            // cos / sin, sin normalized to [1/2, 1) by z
            let z = 64 - bitLen_u64(sn.w2);
            roundWords(
                fixedMultiply(c, halfReciprocal(fixedShiftLeft(sn, z))),
                191 - z - zs,
                0,
                cap62,
                neg,
                rounding,
                ctxnull,
            )
        }
    }
}

/// c mod 10^k, and whether c / 10^k, rounded down, is odd: k from 1 to 34, c below 10^34.
pub(crate) fn fixedFractionOfTen(c: u128, k: i64) -> (u128, bool) {
    let t = p10lo(if k < 19 { k } else { 19 });
    let (q, r) = unsigned128DividedByPow10(c, if k < 19 { k } else { 19 });
    if k <= 19 {
        return (r as u128, ((q as u64) & 1) != 0);
    }
    let (q2, r2) = udiv128_pow10(0, q as u64, k - 19); // q is below 10^15
    (
        ((r2 as u128) * (t as u128)).wrapping_add(r as u128),
        (q2 & 1) != 0,
    )
}

// Ten-word numbers, least significant word first.

#[inline(always)]
fn tenWordsShiftLeft1(a: &[u64; 10]) -> [u64; 10] {
    let mut r = [0u64; 10];
    for i in (1..10).rev() {
        r[i] = (a[i] << 1) | (a[i - 1] >> 63);
    }
    r[0] = a[0] << 1;
    r
}

#[inline(always)]
fn tenWordsLess(a: &[u64; 10], b: &[u64; 10]) -> bool {
    for i in (0..10).rev() {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
    }
    false
}

#[inline(always)]
fn tenWordsSubtract(a: &[u64; 10], b: &[u64; 10]) -> [u64; 10] {
    let mut r = [0u64; 10];
    let mut borrow: u64 = 0;
    for i in 0..10 {
        (r[i], borrow) = sub64(a[i], b[i], borrow);
    }
    r
}

/// fn of pi g for g = G / (2^(512 + a) 10^k), G of ten words, whose error is below 2^(128 +
/// a) of its last places: G scaled by 10^-k as wordsDecimal does (fixed_point_exp_log.rs), its
/// relative error then 2^-250 more.
fn trigPiOfFraction(
    fn_: TrigPiFunction,
    neg: bool,
    g: &[u64; 10],
    a: i64,
    k: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let mut top: i64 = 9;
    while (top >= 0) && (g[top as usize] == 0) {
        top -= 1;
    }
    if top < 0 {
        return None;
    }
    let bits = 64 * top + bitLen_u64(g[top as usize]);
    if bits < 256 {
        return None; // too near a multiple of pi/2 for 192 bits
    }
    let mut rel = bits - 1 - 128 - a;
    if rel > 250 {
        rel = 250;
    }
    let mut a4 = [0u64; 4];
    let mut o = [0u64; 9];
    wordsShiftRight(&mut a4, 4, g, 10, bits - 256); // the top 256 bits, low by below 2^-255 of them
    if k == 0 {
        return trigPiOfWords(fn_, neg, &a4, 4, 768 + a - bits, rel, rounding, ctxnull);
    }
    let j = ((15 + k) >> 4) as usize;
    let m = p10lo(16 * j as i64 - k);
    let mut t5 = [0u64; 5];
    wordsMultiply(&mut t5, &a4, 4, &[m], 1);
    wordsMultiply(&mut o, &t5, 5, &FIXED_P10[j], 4);
    trigPiOfWords(
        fn_,
        neg,
        &o,
        9,
        FIXED_P10_SHIFT[j] as i64 + 768 + a - bits,
        rel,
        rounding,
        ctxnull,
    )
}

/// sin, cos or tan of x = (-1)^xneg c 10^q, |x| at least 10^-20 and, for q above 0, c 10^q
/// below 2^128: |x| / pi with 512 bits of 1/pi, its integer part split off exactly and its
/// fraction folded as fixedPointTrigPi's caller does, then the same kernels. The bits a
/// fraction loses near a multiple of pi/2 narrow the rounding window, so that a result it
/// cannot decide goes to the base-2 float kernel (base2FloatTrig).
pub(crate) fn fixedPointTrig(
    fn_: TrigFunction,
    xneg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    // |x| / pi = c 10^q / pi = y / (2^512 10^k): y low by below X 2^-512 of a unit, below
    // 2^128 last places.
    let mut x = c;
    let mut i = q;
    while i > 0 {
        let t = p10lo(if i < 19 { i } else { 19 });
        x = ((x as u64 as u128) * (t as u128))
            .wrapping_add((((x >> 64) as u64).wrapping_mul(t) as u128) << 64);
        i -= 19;
    }
    let k = if q < 0 { -q } else { 0 };
    let mut y = [0u64; 10];
    let xw = [x as u64, (x >> 64) as u64];
    wordsMultiply(&mut y, &TRIG_INV_PI, 8, &xw, 2);
    if k > 34 {
        // |x| below 1/10: g = |x| / pi
        let kn = match fn_ {
            TrigFunction::TRIG_FUNCTION_SIN => TrigPiFunction::TRIG_PI_FUNCTION_SIN,
            TrigFunction::TRIG_FUNCTION_COS => TrigPiFunction::TRIG_PI_FUNCTION_COS,
            TrigFunction::TRIG_FUNCTION_TAN => TrigPiFunction::TRIG_PI_FUNCTION_TAN,
        };
        return trigPiOfFraction(
            kn,
            if fn_ == TrigFunction::TRIG_FUNCTION_COS {
                false
            } else {
                xneg
            },
            &y,
            0,
            k,
            rounding,
            ctxnull,
        );
    }
    // |x| / pi = m + N / D, D = 10^k 2^512, m odd or even: the integer part of y, below
    // 2^112, split exactly by 10^k
    let odd: bool;
    let yi = wordsToUnsigned128(y[9], y[8]);
    let mut ri: u128 = 0;
    if k == 0 {
        odd = (y[8] & 1) != 0;
    } else {
        (ri, odd) = fixedFractionOfTen(yi, k);
    }
    let ten = fixedTen(k);
    let mut n = [
        y[0],
        y[1],
        y[2],
        y[3],
        y[4],
        y[5],
        y[6],
        y[7],
        ri as u64,
        (ri >> 64) as u64,
    ];
    let d = [0, 0, 0, 0, 0, 0, 0, 0, ten as u64, (ten >> 64) as u64];
    // sin pi (m + f) = (-1)^m sin pi f, cos likewise; tan has the period 1
    let mut neg = match fn_ {
        TrigFunction::TRIG_FUNCTION_SIN => xneg != odd,
        TrigFunction::TRIG_FUNCTION_COS => odd,
        TrigFunction::TRIG_FUNCTION_TAN => xneg,
    };
    let mut n2 = tenWordsShiftLeft1(&n);
    if tenWordsLess(&d, &n2) {
        // f above 1/2: sin pi (1 - f) = sin pi f, cos and tan change sign
        n = tenWordsSubtract(&d, &n);
        n2 = tenWordsShiftLeft1(&n);
        if fn_ != TrigFunction::TRIG_FUNCTION_SIN {
            neg = !neg;
        }
    }
    let n4 = tenWordsShiftLeft1(&n2);
    let near = !tenWordsLess(&d, &n4); // f at most 1/4
    let kn = match fn_ {
        TrigFunction::TRIG_FUNCTION_SIN => {
            if near {
                TrigPiFunction::TRIG_PI_FUNCTION_SIN
            } else {
                TrigPiFunction::TRIG_PI_FUNCTION_COS
            }
        }
        TrigFunction::TRIG_FUNCTION_COS => {
            if near {
                TrigPiFunction::TRIG_PI_FUNCTION_COS
            } else {
                TrigPiFunction::TRIG_PI_FUNCTION_SIN
            }
        }
        TrigFunction::TRIG_FUNCTION_TAN => {
            if near {
                TrigPiFunction::TRIG_PI_FUNCTION_TAN
            } else {
                TrigPiFunction::TRIG_PI_FUNCTION_COT
            }
        }
    };
    if near {
        return trigPiOfFraction(kn, neg, &n, 0, k, rounding, ctxnull);
    }
    let g = tenWordsSubtract(&d, &n2); // 1/2 - f, times 2
    trigPiOfFraction(kn, neg, &g, 1, k, rounding, ctxnull)
}

/// The same for |x| from 10^-20 to below 10^-3, in a 4-word binary floating point and a
/// window of 130 bits, for the short x whose series' first terms are exact in 34 digits and so
/// leave the result too near a rounding boundary for fixedPointTrig.
pub(crate) fn fixedPointTrigNearZero(
    fn_: TrigFunction,
    xneg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    // The series in x itself, each 4-word step within 2^-252 of it: R above 244, so the
    // window can be 130, as for the hyperbolic functions near 0. It must be that wide for a
    // short x, whose first terms can be exact in 34 digits: cos 1E-15 = 1 - 5E-31 + 4.2E-62.
    let x = Base2Float256::of128(c).pow10(q);
    let x2 = x.sqr();
    let v = match fn_ {
        TrigFunction::TRIG_FUNCTION_SIN => x.mul(sinOverT(x2)),
        TrigFunction::TRIG_FUNCTION_COS => cosSeries(x2),
        TrigFunction::TRIG_FUNCTION_TAN => x.mul(sinOverT(x2)).div(cosSeries(x2)),
    };
    roundValue(
        v,
        0,
        130,
        if fn_ == TrigFunction::TRIG_FUNCTION_COS {
            false
        } else {
            xneg
        },
        rounding,
        ctxnull,
    )
}

// MARK: - The inverse functions: the angle of a point (x, y), from atan((2j + 1)/128) and one
// division.

// The terms of the arctangent series: for r below 2^-6.9 (the table's steps), 14 leave out
// below r^31/31 < 2^-216 of r; for t below 2^-11 (the small arguments), 9 leave out below
// t^20 < 2^-220.
const ATAN_TABLE_TERMS: usize = 14;
const ATAN_SMALL_TERMS: usize = 9;

/// atan r = r - r r^2 (1/3 - r^2/5 + ...), from r and r^2, low by below 4 last bits.
#[inline(always)]
fn atanSeries(r: FixedThreeWords, r2: FixedThreeWords, terms: usize) -> FixedThreeWords {
    let mut p = fixedLoad(&TRIG_ODD_INV[terms]);
    for k in (1..terms).rev() {
        p = fixedSubtract(fixedLoad(&TRIG_ODD_INV[k]), fixedMultiply(r2, p));
    }
    fixedSubtract(r, fixedMultiply(r, fixedMultiply(r2, p)))
}

/// c 10^q, c nonzero and q from -80 to 76, as m 2^(e - 192), m's top bit set: within 2^-189
/// of it. Returns (m, e).
fn decimalToBinary(c: u128, q: i64) -> (FixedThreeWords, i64) {
    let mut m = [0u64; 3];
    if q < 0 {
        // c 10^q = p / 2^sh, p at least 2^255 (c at least 1, 10^q's words normalized)
        let mut p = [0u64; 7];
        let sh = wordsDecimal(&mut p, c, q);
        let mut top = 6;
        while p[top] == 0 {
            top -= 1;
        }
        let bits = 64 * top as i64 + bitLen_u64(p[top]);
        wordsShiftRight(&mut m, 3, &p, 7, bits - 192);
        return (fixedThree(m[0], m[1], m[2]), bits - sh);
    }
    if (q == 0) && (c == 1) {
        // 1, as atan's x
        return (fixedThree(0, 0, 1u64 << 63), 1);
    }
    let mut w = [0u64; 9]; // the value is w / 2^192: three zero words, then c 10^q
    let mut t = fixedTen(if q < 38 { q } else { 38 });
    let cw = [c as u64, (c >> 64) as u64];
    let mut tw = [t as u64, (t >> 64) as u64];
    wordsMultiply(&mut w[3..], &cw, 2, &tw, 2);
    if q > 38 {
        let u = [w[3], w[4], w[5], w[6]];
        t = fixedTen(q - 38);
        tw[0] = t as u64;
        tw[1] = (t >> 64) as u64;
        wordsMultiply(&mut w[3..], &u, 4, &tw, 2);
    }
    let mut top = 8;
    while w[top] == 0 {
        top -= 1;
    }
    let bits = 64 * top as i64 + bitLen_u64(w[top]);
    wordsShiftRight(&mut m, 3, &w, 9, bits - 192);
    (fixedThree(m[0], m[1], m[2]), bits - 192)
}

/// atan(y/x) for y/x from 2^-12 to 1 (and a little beyond, from a rounded y or x), x in
/// [1/4, 1/2) and y at most x, in 192 fraction bits: j from the doubles of y/x, c = (2j +
/// 1)/128 and atan(y/x) = atan c + atan r, r = (y - c x)/(x + c y), |r| at most 1/128 and a
/// little.
#[inline(always)]
fn atanOfTable(y: FixedThreeWords, x: FixedThreeWords) -> FixedThreeWords {
    let t = ((y.w2 as f64) + (y.w1 as f64) * TWO_TO_MINUS_64)
        / ((x.w2 as f64) + (x.w1 as f64) * TWO_TO_MINUS_64);
    let mut j = (t * 64.0) as u32 as usize;
    if j > 63 {
        j = 63;
    }
    let c = fixedThree(0, 0, ((2 * j + 1) as u64) << 57);
    let mut num = fixedSubtract(y, fixedMultiply(c, x));
    let below = (num.w2 >> 63) != 0; // y/x below c
    if below {
        num = fixedSubtract(fixedThree(0, 0, 0), num);
    }
    let mut den = fixedAdd(x, fixedMultiply(c, y)).0; // in [1/4, 1)
    let mut s = 1;
    if (den.w2 >> 63) == 0 {
        den = fixedShiftLeft1(den);
        s = 2;
    }
    let r = fixedShiftLeft(fixedMultiply(num, halfReciprocal(den)), s);
    let a = atanSeries(r, fixedSquare(r), ATAN_TABLE_TERMS);
    if below {
        fixedSubtract(fixedLoad(&TRIG_ATAN_MID[j]), a)
    } else {
        fixedAdd(fixedLoad(&TRIG_ATAN_MID[j]), a).0
    }
}

/// The angle of the point (x, y) or, if left, (-x, y), x = xm 2^(ex - 192) and y = ym 2^(ey -
/// 192) above 0, xm and ym with their top bits set, each within 2^-186 of it; in radians, or
/// divided by pi if pi; times 10^e10, with the sign neg, rounded.
fn angleRound(
    pi: bool,
    neg: bool,
    left: bool,
    ym: FixedThreeWords,
    ey: i64,
    xm: FixedThreeWords,
    ex: i64,
    e10: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let (mut ym, mut ey, mut xm, mut ex) = (ym, ey, xm, ex);
    let swap = (ey > ex)
        || ((ey == ex)
            && ((ym.w2 > xm.w2)
                || ((ym.w2 == xm.w2)
                    && ((ym.w1 > xm.w1) || ((ym.w1 == xm.w1) && (ym.w0 > xm.w0))))));
    if swap {
        // the angle is pi/2 less atan(x/y)
        core::mem::swap(&mut ym, &mut xm);
        core::mem::swap(&mut ey, &mut ex);
    }
    let d = ey - ex; // y/x below 2^(d + 1)
    let zt: i64;
    let phi: FixedThreeWords; // atan(y/x) = phi 2^-(192 + zt)
    if d <= -12 {
        // below 2^-11: the series alone, on y/x normalized
        let mut t = fixedMultiply(ym, halfReciprocal(xm)); // ym / (2 xm) in (1/4, 1)
        let s = if (t.w2 >> 63) != 0 { 0 } else { 1 };
        t = fixedShiftLeft(t, s);
        zt = s - d - 1; // y/x = t 2^-zt, zt at least 11
        phi = atanSeries(t, fixedShiftRight(fixedSquare(t), 2 * zt), ATAN_SMALL_TERMS);
    } else {
        phi = atanOfTable(fixedShiftRight(ym, 1 - d), fixedShiftRight(xm, 1));
        zt = 0;
    }
    let mut v: FixedThreeWords;
    let sh: i64;
    if !swap && !left {
        v = phi;
        sh = 192 + zt;
    } else {
        // 190 fraction bits: TRIG_PI_OVER_4 is pi in them
        let pi190 = fixedLoad(&TRIG_PI_OVER_4);
        let p = fixedShiftRight(phi, zt + 2);
        v = if swap {
            fixedSubtract(fixedShiftRight(pi190, 1), p)
        } else {
            p
        };
        if left {
            v = fixedSubtract(pi190, v);
        }
        sh = 190;
    }
    if pi {
        // 1/pi in 192 bits, low by below 1
        v = fixedMultiply(
            v,
            fixedThree(TRIG_INV_PI[5], TRIG_INV_PI[6], TRIG_INV_PI[7]),
        );
    }
    // Error. y/x is within 2^-185 of it (each part within 2^-186), and atan changes
    // relatively less than its argument; the series and the reductions add below 8 last bits
    // of 2^-192 and of the table value, and phi is at least atan 2^-12 on the table: phi is
    // within 2^-172.9 of it. After a subtraction from pi/2 or pi, at least pi/4, below 2^-185;
    // the product by 1/pi adds 2^-189: R is at least 172, and the window, R - 114, 56 leaves a
    // margin.
    roundWords(v, sh, e10, 56, neg, rounding, ctxnull)
}

/// The angle of the point (xc, yc 10^q) or, if left, (-xc, yc 10^q), yc and xc nonzero, in
/// radians or, if pi, in half-revolutions, times 10^e10, with the sign neg. q from -73 to 73.
pub(crate) fn fixedPointAngle(
    pi: bool,
    neg: bool,
    left: bool,
    yc: u128,
    xc: u128,
    q: i64,
    e10: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let (ym, ey) = decimalToBinary(yc, q);
    let (xm, ex) = decimalToBinary(xc, 0);
    angleRound(pi, neg, left, ym, ey, xm, ex, e10, rounding, ctxnull)
}

/// 1/(2 sqrt v) for v in [1/4, 1), in (1/2, 1]: two Newton steps from a double, 53 -> 106 ->
/// 212 bits, s += 2 s (1/4 - v s^2). Within 4 last bits.
#[inline(always)]
fn halfRootReciprocal(v: FixedThreeWords) -> FixedThreeWords {
    let y = 0.5 / sqrtDouble((v.w2 as f64) * TWO_TO_MINUS_64 + (v.w1 as f64) * TWO_TO_MINUS_128);
    let mut s = fixedThree(
        0,
        0,
        if y >= 1.0 {
            u64::MAX
        } else {
            (y * TWO_TO_64) as u64
        },
    );
    let quarter = fixedThree(0, 0, 1u64 << 62);
    for _ in 0..2 {
        let e = fixedSubtract(fixedMultiply(v, fixedSquare(s)), quarter); // v s^2 - 1/4, small
        if (e.w2 >> 63) != 0 {
            s = fixedAdd(
                s,
                fixedShiftLeft1(fixedMultiply(s, fixedSubtract(fixedThree(0, 0, 0), e))),
            )
            .0;
        } else {
            s = fixedSubtract(s, fixedShiftLeft1(fixedMultiply(s, e)));
        }
    }
    s
}

/// asin (or acos, if acos) of a = (-1)^neg c 10^q, |a| from 10^-74 to below 1, in radians or,
/// if pi, in half-revolutions.
pub(crate) fn fixedPointArcSinCos(
    acos: bool,
    pi: bool,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let (am, ea) = decimalToBinary(c, q);
    // 1 - a^2 = vm 2^(ev - 192)
    let mut vm: FixedThreeWords;
    let mut ev: i64;
    if q + digitLen_u128(c as u64, (c >> 64) as u64) == 0 {
        // a from 1/10 to 1: (1 - a)(1 + a), 1 - a exact
        let one = fixedTen(-q);
        let (um, eu) = decimalToBinary(one.wrapping_sub(c), q);
        let (wm, ew) = decimalToBinary(one.wrapping_add(c), q);
        vm = fixedMultiply(um, wm);
        ev = eu + ew;
        if (vm.w2 >> 63) == 0 {
            vm = fixedShiftLeft1(vm);
            ev -= 1;
        }
    } else {
        // a below 1/10, a^2 below 1/100; for an a below about 2^-96, a^2 is 0 in 192 bits,
        // and 1 - 2^-192 stands for 1
        let a2 = fixedShiftRight(fixedSquare(am), -2 * ea);
        vm = if (a2.w0 | a2.w1 | a2.w2) == 0 {
            fixedThree(u64::MAX, u64::MAX, u64::MAX)
        } else {
            fixedSubtract(fixedThree(0, 0, 0), a2)
        };
        ev = 0;
    }
    // its root, rm 2^(er - 192): v in [1/4, 1) times 2^(an even power)
    if (ev & 1) != 0 {
        vm = fixedShiftRight(vm, 1);
        ev += 1;
    }
    let mut rm = fixedShiftLeft1(fixedMultiply(vm, halfRootReciprocal(vm))); // 2 v / (2 sqrt v), in [1/2, 1)
    let mut er = ev / 2;
    if (rm.w2 >> 63) == 0 {
        // only for a v of 1/4 less its last bits
        rm = fixedShiftLeft1(rm);
        er -= 1;
    }
    // asin a = atan2(a, root), acos a = atan2(root, a)
    if acos {
        return angleRound(pi, false, neg, rm, er, am, ea, 0, rounding, ctxnull);
    }
    angleRound(pi, neg, false, am, ea, rm, er, 0, rounding, ctxnull)
}

/// asin (if asin) or atan of t = (yc / xc) 10^q, |t| from 10^-41 to below 10^-3, with the
/// sign neg, in a 4-word binary floating point and a window of 130 bits, for the short t that
/// leave the result too near a rounding boundary for fixedPointAngle and fixedPointArcSinCos.
pub(crate) fn fixedPointArcNearZero(
    asin: bool,
    neg: bool,
    yc: u128,
    xc: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    // As fixedPointTrigNearZero: the series in t = y/x itself, for a short t whose first terms
    // can be exact in 34 digits (asin 6E-16 = 6E-16 + 3.6E-47 + ...). t below 10^-3: 13 terms
    // leave out below t^28 < 2^-279 of it; each 4-word step is within 2^-252, so R is above
    // 244 and the window 130.
    let t = Base2Float256::of128(yc)
        .pow10(q)
        .div(Base2Float256::of128(xc));
    let t2 = t.sqr();
    let one = Base2Float256::of(1);
    let mut s: Base2Float256;
    if asin {
        // asin t = t (1 + t^2/6 (1 + 9 t^2/20 (1 + ...))), the ratios (2k - 1)^2 / (2k (2k + 1))
        s = one;
        for k in (1..=13u64).rev() {
            s = one.add(
                t2.mul(s)
                    .mulw((2 * k - 1) * (2 * k - 1))
                    .divw((2 * k) * (2 * k + 1)),
            );
        }
    } else {
        // atan t = t (1 - t^2/3 + t^4/5 - ...)
        s = one.divw(27);
        for k in (0..=12u64).rev() {
            s = one.divw(2 * k + 1).sub(t2.mul(s));
        }
    }
    roundValue(t.mul(s), 0, 130, neg, rounding, ctxnull)
}
