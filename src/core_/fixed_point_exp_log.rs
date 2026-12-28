// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Fixed-point exp and ln, for pow (d128_pow_fixed_point.rs) and the elementary functions
// (fixed_point_elementary.rs). Words are least significant first. Products keep the high
// words and drop the rest, so each is low by less than one last bit. Ported from
// decimal128-c (core/include/FixedPointExpLog.h), which copied them from
// decimal128-c-libbid 7180e91 (src/bid_fixed.h and src/bid_explog.h); only expFixed
// differs from there: it returns the digits, the exponent and whether the fraction is
// above a half, which the caller rounds, instead of a BID value. unsigned128DividedBy64
// (C's u128_div64) and unitOverTen_fixed128 are decimal128-c's.
// The tables are in elementary_tables.rs.
//
// In Rust: C's unsigned __int128 is u128, and the arithmetic on it wraps
// (wrapping_add, wrapping_sub), as C's does. Word strings are slices; the C's small
// temporary buffers are local arrays.

use super::*;
use crate::primitive::{divRem_q128r64_128x64, udiv128by64_pow10};

use super::elementary_tables::{
    EXP_T1, EXP_T2, EXP_T3, FIXED_FACT, FIXED_INV, FIXED_LN10, FIXED_P10, FIXED_P10_SHIFT, LOG_A1,
    LOG_A2, LOG_A3, LOG_T1, LOG_T2, LOG_T3,
};

/// A 128-bit fraction: the value is n / 2^128. The same type as u128, which stays the name
/// for whole numbers (coefficients, powers of ten).
pub(crate) type Fixed128 = u128;

/// Three words, least significant first: 192 fraction bits unless said otherwise (C's Fixed192).
#[derive(Clone, Copy)]
pub(crate) struct Fixed192 {
    pub(crate) w0: u64,
    pub(crate) w1: u64,
    pub(crate) w2: u64,
}

#[inline(always)]
pub(crate) fn fixedThree(w0: u64, w1: u64, w2: u64) -> Fixed192 {
    Fixed192 { w0, w1, w2 }
}

/// The u128 with these words.
#[inline(always)]
pub(crate) fn pack_128_64x64(high: u64, low: u64) -> u128 {
    ((high as u128) << 64) | low as u128
}

/// a * b + x + y, which never exceeds 128 bits, as its two words (high, low).
#[inline(always)]
fn mulAdd_128_64x64(a: u64, b: u64, x: u64, y: u64) -> (u64, u64) {
    let p = (a as u128) * (b as u128) + x as u128 + y as u128;
    ((p >> 64) as u64, p as u64)
}

/// 2^k as a u128, for k from 0 to 127.
#[inline(always)]
fn powerOfTwo128(k: i64) -> u128 {
    1u128 << k
}

#[inline(always)]
pub(crate) fn load_fixed192(p: &[u64; 3]) -> Fixed192 {
    fixedThree(p[0], p[1], p[2])
}
#[inline(always)]
fn top128_fixed192(p: &[u64; 3]) -> Fixed128 {
    pack_128_64x64(p[2], p[1])
}
#[inline(always)]
fn of128_fixed192(a: u128) -> Fixed192 {
    fixedThree(0, a as u64, (a >> 64) as u64)
}

/// a + b and the carry out.
#[inline(always)]
pub(crate) fn add_fixed192(a: Fixed192, b: Fixed192) -> (Fixed192, u64) {
    let (s0, c) = add64(a.w0, b.w0, 0);
    let (s1, c) = add64(a.w1, b.w1, c);
    let (s2, c) = add64(a.w2, b.w2, c);
    (fixedThree(s0, s1, s2), c)
}

/// a - b, modulo 2^192.
#[inline(always)]
pub(crate) fn sub_fixed192(a: Fixed192, b: Fixed192) -> Fixed192 {
    let (d0, c) = sub64(a.w0, b.w0, 0);
    let (d1, c) = sub64(a.w1, b.w1, c);
    let (d2, _) = sub64(a.w2, b.w2, c);
    fixedThree(d0, d1, d2)
}

/// The high 192 bits of a * b, without the low partial products' carries.
#[inline(always)]
pub(crate) fn mul_fixed192(a: Fixed192, b: Fixed192) -> Fixed192 {
    let (t0hi, _) = mul64(a.w0, b.w0);
    let (mut th, mut tl) = mulAdd_128_64x64(a.w0, b.w1, t0hi, 0);
    let r1 = tl;
    (th, tl) = mulAdd_128_64x64(a.w0, b.w2, th, 0);
    let mut r2 = tl;
    let mut r3 = th;
    (th, _) = mulAdd_128_64x64(a.w1, b.w0, r1, 0);
    let mut c = th;
    (th, tl) = mulAdd_128_64x64(a.w1, b.w1, r2, c);
    r2 = tl;
    c = th;
    (th, tl) = mulAdd_128_64x64(a.w1, b.w2, r3, c);
    r3 = tl;
    let r4 = th;
    (th, _) = mulAdd_128_64x64(a.w2, b.w0, r2, 0);
    c = th;
    (th, tl) = mulAdd_128_64x64(a.w2, b.w1, r3, c);
    r3 = tl;
    c = th;
    (th, tl) = mulAdd_128_64x64(a.w2, b.w2, r4, c);
    fixedThree(r3, tl, th)
}

/// The high 192 bits of a * a (C's sqr_fixed192).
#[inline(always)]
pub(crate) fn sqr_fixed192(a: Fixed192) -> Fixed192 {
    // The products of two different words, doubled, and the squares of the words.
    let (th, c1) = mul64(a.w0, a.w1);
    let (th, c2) = mulAdd_128_64x64(a.w0, a.w2, th, 0);
    let (c4, c3) = mulAdd_128_64x64(a.w1, a.w2, th, 0);
    let s0 = mul64(a.w0, a.w0);
    let s1 = mul64(a.w1, a.w1);
    let s2 = mul64(a.w2, a.w2);
    let (_, c) = add64(c1 << 1, s0.0, 0);
    let (_, c) = add64((c2 << 1) | (c1 >> 63), s1.1, c);
    let (r0, c) = add64((c3 << 1) | (c2 >> 63), s1.0, c);
    let (r1, c) = add64((c4 << 1) | (c3 >> 63), s2.1, c);
    fixedThree(r0, r1, s2.0.wrapping_add(c4 >> 63).wrapping_add(c))
}

/// The high 128 bits of a * b.
#[inline(always)]
fn mul_fixed128(a: Fixed128, b: Fixed128) -> Fixed128 {
    let (a0, a1, b0, b1) = (a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64);
    let p00 = mul64(a0, b0);
    let p01 = mul64(a0, b1);
    let p10 = mul64(a1, b0);
    let p11 = mul64(a1, b1);
    let (w1, c1) = add64(p00.0, p01.1, 0);
    let (_, c1b) = add64(w1, p10.1, 0);
    let (w2, c2) = add64(p11.1, p01.0, c1);
    let (w2b, c2b) = add64(w2, p10.0, c1b);
    pack_128_64x64(p11.0.wrapping_add(c2).wrapping_add(c2b), w2b)
}

/// r[0 .. na+nb] = a * b
#[inline(always)]
pub(crate) fn mul_u64Array(r: &mut [u64], a: &[u64], na: usize, b: &[u64], nb: usize) {
    r[..na + nb].fill(0);
    for i in 0..na {
        let mut c: u64 = 0;
        for j in 0..nb {
            let (h, l) = mulAdd_128_64x64(a[i], b[j], r[i + j], c);
            r[i + j] = l;
            c = h;
        }
        r[i + nb] = c;
    }
}

/// r[0 .. 2n] = a * a, as mul_u64Array(r, a, n, a, n) gives it: the products of two
/// different words once, doubled, then the squares of the words (C's sqr_u64Array).
#[inline(always)]
pub(crate) fn sqr_u64Array(r: &mut [u64], a: &[u64], n: usize) {
    r[..2 * n].fill(0);
    for i in 0..n {
        let mut c: u64 = 0;
        for j in i + 1..n {
            let (h, l) = mulAdd_128_64x64(a[i], a[j], r[i + j], c);
            r[i + j] = l;
            c = h;
        }
        r[i + n] = c;
    }
    let mut top: u64 = 0;
    for w in r.iter_mut().take(2 * n) {
        let v = *w;
        *w = (v << 1) | top;
        top = v >> 63;
    }
    let mut c: u64 = 0;
    for i in 0..n {
        let (hi, lo) = mul64(a[i], a[i]);
        (r[2 * i], c) = add64(r[2 * i], lo, c);
        (r[2 * i + 1], c) = add64(r[2 * i + 1], hi, c);
    }
}

/// r[0 .. n] = a[0 .. na] >> s
#[inline(always)]
pub(crate) fn shr_u64Array(r: &mut [u64], n: usize, a: &[u64], na: usize, s: i64) {
    let ws = (s >> 6) as usize;
    let bs = (s & 63) as u32;
    for i in 0..n {
        let lo: u64 = if i + ws < na { a[i + ws] } else { 0 };
        let hi: u64 = if i + ws + 1 < na { a[i + ws + 1] } else { 0 };
        r[i] = if bs == 0 {
            lo
        } else {
            (lo >> bs) | (hi << (64 - bs))
        };
    }
}

#[inline(always)]
pub(crate) fn neg_u64Array(a: &mut [u64], n: usize) {
    let mut b: u64 = 0;
    for w in a.iter_mut().take(n) {
        let (d, c) = sub64(0, *w, b);
        *w = d;
        b = c;
    }
}

/// c * 10^q for c < 10^34 and -80 <= q < 0, as p / 2^(the return value).
#[inline(always)]
pub(crate) fn ofDecimal_u64Array(p: &mut [u64], c: u128, q: i64) -> i64 {
    let j = (15 - q) >> 4;
    let m = p10lo(16 * j + q);
    let (t0hi, t0lo) = mul64(c as u64, m);
    let (th, tl) = mulAdd_128_64x64((c >> 64) as u64, m, t0hi, 0);
    let cw = [t0lo, tl, th];
    mul_u64Array(p, &cw, 3, &FIXED_P10[j as usize], 4);
    FIXED_P10_SHIFT[j as usize] as i64
}

/// |c * 10^q|, below 10^18 and at least 10^-35, as 256 fraction bits and an integer word
/// (C's ofDecimal_fixed64_256)
#[inline(always)]
pub(crate) fn ofDecimal_fixed64_256(o: &mut [u64; 5], c: u128, q: i64) {
    if q >= 0 {
        o[0] = 0;
        o[1] = 0;
        o[2] = 0;
        o[3] = 0;
        o[4] = (c as u64).wrapping_mul(p10lo(q));
    } else {
        let mut p = [0u64; 7];
        let sh = ofDecimal_u64Array(&mut p, c, q);
        shr_u64Array(o, 5, &p, 7, sh - 256);
    }
}

/// floor(a / d) and a mod d, d nonzero: the quotient of C's u128_div64, through the
/// port's 128-by-64 division (divRem_q128r64_128x64).
#[inline(always)]
pub(crate) fn unsigned128DividedBy64(a: u128, d: u64) -> (u128, u64) {
    let r = divRem_q128r64_128x64(a as u64 as i64, (a >> 64) as u64 as i64, d as i64);
    (
        pack_128_64x64(r.quotDw1 as u64, r.quotDw0 as u64),
        r.remDw0 as u64,
    )
}

/// floor(a / 10^k) and a mod 10^k, k from 0 to 19: C's divPow10_q128r64_128, reciprocal
/// multiplies, no divide.
#[inline(always)]
pub(crate) fn divPow10_q128r64_128(a: u128, k: i64) -> (u128, u64) {
    let (hi, lo, rem) = udiv128by64_pow10((a >> 64) as u64, a as u64, k);
    (pack_128_64x64(hi, lo), rem)
}

/// floor((2^128 - 1) / 10^m), m from 1 to 38: 10^-m in 128 fraction bits, low by less
/// than a bit (C's unitOverTen_fixed128)
#[inline(always)]
fn unitOverTen_fixed128(m: i64) -> Fixed128 {
    let mut a = u128::MAX;
    let mut m = m;
    if m > 19 {
        a = divPow10_q128r64_128(a, 19).0;
        m -= 19;
    }
    divPow10_q128r64_128(a, m).0
}

/// e^x for |x| = o, at most 14200, as y 10^k: y has 188 fraction bits, its error is
/// below 6 of the last, and it is 1 or a last bit less, to 10. None, never in practice,
/// when r is not below ln 10 as computed. o's fraction words are overwritten.
#[inline(always)]
pub(crate) fn expCore(o: &mut [u64; 5], neg: bool) -> Option<(Fixed192, i64)> {
    let mut whole = o[4] as i64;
    if neg {
        // x, rounded down
        whole = whole
            .wrapping_neg()
            .wrapping_sub(((o[0] | o[1] | o[2] | o[3]) != 0) as i64);
        neg_u64Array(&mut o[..4], 4);
    }
    let f = o;
    // k, then r in [0, ln 10). The estimate of k is off by at most 1.
    let t = (whole as f64 + f[3] as f64 * f64::from_bits(0x3bf0_0000_0000_0000))
        * core::f64::consts::LOG10_E; // C: 0.43429448190325182765, the same double
    let mut k = t as i64;
    k -= ((k as f64) > t) as i64;
    let ak = k.unsigned_abs();
    let ln10 = &FIXED_LN10;
    let mut kl = [0u64; 5];
    let mut r = [0u64; 4];
    mul_u64Array(&mut kl, &[ak], 1, ln10, 4);
    let ki = 2u64.wrapping_mul(ak).wrapping_add(kl[4]) as i64;
    let mut b: u64 = 0;
    if k >= 0 {
        for i in 0..4 {
            (r[i], b) = sub64(f[i], kl[i], b);
        }
        whole = whole.wrapping_sub(ki.wrapping_add(b as i64));
    } else {
        for i in 0..4 {
            (r[i], b) = add64(f[i], kl[i], b);
        }
        whole = whole.wrapping_add(ki.wrapping_add(b as i64));
    }
    if whole < 0 {
        k -= 1;
        b = 0;
        for i in 0..4 {
            (r[i], b) = add64(r[i], ln10[i], b);
        }
        whole = whole.wrapping_add(2i64.wrapping_add(b as i64));
    } else if (whole > 2) || ((whole == 2) && (r[3] > ln10[3])) {
        k += 1;
        b = 0;
        for i in 0..4 {
            (r[i], b) = sub64(r[i], ln10[i], b);
        }
        whole = whole.wrapping_sub(2i64.wrapping_add(b as i64));
    }
    // r = i1/4 + i2/32 + i3/256 + s, the s < 2^-8 being low by at most 1.1 last bits
    let i1 = (((whole as u32 as u64) << 2) & 0xffff_ffff) | (r[3] >> 62);
    let i2 = ((r[3] >> 59) & 7) as usize;
    let i3 = ((r[3] >> 56) & 7) as usize;
    if i1 > 9 {
        return None;
    }
    let s = fixedThree(r[1], r[2], r[3] & ((1u64 << 56) - 1));
    // e = e^s - 1 = s + s^2 (1/2! + s/3! + ... + s^18/20!). The high terms need 128 bits.
    let s2 = pack_128_64x64(s.w2, s.w1);
    let mut h = top128_fixed192(&FIXED_FACT[20]);
    for n in (9..=19).rev() {
        h = top128_fixed192(&FIXED_FACT[n]).wrapping_add(mul_fixed128(h, s2));
    }
    let mut p = of128_fixed192(h);
    for n in (2..=8).rev() {
        p = add_fixed192(load_fixed192(&FIXED_FACT[n]), mul_fixed192(p, s)).0;
    }
    let e = add_fixed192(s, mul_fixed192(sqr_fixed192(s), p)).0;
    // Last bits of error, all told: e below 2.7, m below 4.5 (2^-192); a below 1.9, and
    // y below 6 (2^-188). Times 10^33, that is below 2^-75 of a unit in the last place.
    let mut m = load_fixed192(&EXP_T3[i3]);
    m = add_fixed192(add_fixed192(m, e).0, mul_fixed192(m, e)).0;
    let mut a = load_fixed192(&EXP_T1[i1 as usize]);
    a = add_fixed192(a, mul_fixed192(a, load_fixed192(&EXP_T2[i2]))).0;
    Some((add_fixed192(a, mul_fixed192(a, m)).0, k))
}

/// The same times 10^n or, when less1, minus 1, as its 34 digits z * 10^e10 and whether
/// the fraction after z is above a half; the error is below 2^-window of a unit. With less1
/// the result must be at least 10^33 (x at least 77). None when that does not decide the
/// rounding, or near the ends of the range.
#[inline(always)]
pub(crate) fn expFixed(
    o: &mut [u64; 5],
    neg: bool,
    n: i64,
    less1: bool,
    window: i64,
) -> Option<(u128, bool, i64)> {
    let (y, k) = expCore(o, neg)?;
    let mut w = [0u64; 5];
    let ten = [p10lo(33), p10hi(33)];
    let yw = [y.w0, y.w1, y.w2];
    mul_u64Array(&mut w, &yw, 3, &ten, 2);
    let mut z = pack_128_64x64((w[3] >> 60) | (w[4] << 4), (w[2] >> 60) | (w[3] << 4));
    let mut fr = pack_128_64x64((w[2] << 4) | (w[1] >> 60), (w[1] << 4) | (w[0] >> 60));
    if less1 {
        if k < 33 {
            return None;
        }
        // 1 is 10^(33 - k) of a unit: the whole unit at k = 33, a fraction of 128 bits up
        // to k = 71, and beyond that below the error.
        let mut one: u128 = 0;
        if k == 33 {
            z = z.wrapping_sub(1);
        } else if k - 33 <= 38 {
            one = unitOverTen_fixed128(k - 33);
        }
        if fr < one {
            z = z.wrapping_sub(1);
        }
        fr = fr.wrapping_sub(one);
    }
    let gap = powerOfTwo128(128 - window);
    let half = powerOfTwo128(127);
    if (fr.wrapping_add(gap) < gap.wrapping_mul(2))
        || (fr.wrapping_sub(half).wrapping_add(gap) < gap.wrapping_mul(2))
    {
        return None;
    }
    // The last exponent in range is left out, for rounding up to the next.
    let e10 = k + n - 33;
    let ten33 = powerOfTen128(33);
    if (z < ten33) || (z >= ten33.wrapping_mul(10)) || (e10 < -6176) || (e10 > 6110) {
        return None;
    }
    Some((z, fr >= half, e10))
}

/// s += f
#[inline(always)]
fn addFraction(s: &mut [u64; 4], f0: u64, f1: u64, f2: u64) {
    let (v, c) = add64(s[0], f0, 0);
    s[0] = v;
    let (v, c) = add64(s[1], f1, c);
    s[1] = v;
    let (v, c) = add64(s[2], f2, c);
    s[2] = v;
    s[3] = s[3].wrapping_add(c);
}

/// s += k (whole + f / 2^256), to within a last bit
#[inline(always)]
pub(crate) fn addMultiple(s: &mut [u64; 4], f: &[u64; 4], whole: u64, k: i64) {
    let a = k.unsigned_abs();
    let mut p = [0u64; 5];
    mul_u64Array(&mut p, &[a], 1, f, 4);
    p[4] = p[4].wrapping_add(whole.wrapping_mul(a));
    let mut b: u64 = 0;
    if k >= 0 {
        for i in 0..4 {
            (s[i], b) = add64(s[i], p[i + 1], b);
        }
    } else {
        for i in 0..4 {
            (s[i], b) = sub64(s[i], p[i + 1], b);
        }
    }
}

/// v = (1 + v) a / 2^bits - 1, exactly, with a / 2^bits just above 1 / (1 + v)
#[inline(always)]
fn shrink(v: &mut [u64; 3], a: u64, bits: u32) {
    let mut w = [0u64; 4];
    mul_u64Array(&mut w, &[a], 1, v, 3);
    w[3] = w[3].wrapping_add(a);
    for i in 0..3 {
        v[i] = (w[i] >> bits) | (w[i + 1] << (64 - bits));
    }
}

/// s += ln(1 + v), to within 3 last bits. It overwrites v.
#[inline(always)]
pub(crate) fn lnCore(v: &mut [u64; 3], s: &mut [u64; 4]) {
    let mut i = (v[2] >> 61) as usize;
    let mut t = &LOG_T1[i];
    addFraction(s, t[0], t[1], t[2]);
    shrink(v, LOG_A1[i] as u64, 6);
    i = (v[2] >> 58) as usize;
    t = &LOG_T2[i];
    addFraction(s, t[0], t[1], t[2]);
    shrink(v, LOG_A2[i] as u64, 9);
    i = (v[2] >> 55) as usize;
    t = &LOG_T3[i];
    addFraction(s, t[0], t[1], t[2]);
    shrink(v, LOG_A3[i] as u64, 12);
    // ln(1 + z) = z - z^2 (1/2 - z/3 + ... - z^23/25). The high terms need 128 bits.
    let z = fixedThree(v[0], v[1], v[2]);
    let z2 = pack_128_64x64(z.w2, z.w1);
    let mut h = top128_fixed192(&FIXED_INV[25]);
    for n in (9..=24).rev() {
        h = top128_fixed192(&FIXED_INV[n]).wrapping_sub(mul_fixed128(h, z2));
    }
    let mut p = of128_fixed192(h);
    for n in (2..=8).rev() {
        p = sub_fixed192(load_fixed192(&FIXED_INV[n]), mul_fixed192(p, z));
    }
    let l = sub_fixed192(z, mul_fixed192(sqr_fixed192(z), p));
    addFraction(s, l.w0, l.w1, l.w2);
}

/// |ln(1 + d * 10^q)| or, when neg, |ln(1 - d * 10^q)|, as m / 2^(the return value), for
/// d * 10^q below 2^-16. The error is below 2^-187 of it.
#[inline(always)]
pub(crate) fn lnNear1(d: u128, q: i64, neg: bool, m: &mut [u64; 4]) -> i64 {
    let mut p = [0u64; 7];
    let sh = ofDecimal_u64Array(&mut p, d, q);
    let mut top = 6;
    while p[top] == 0 {
        top -= 1;
    }
    let cut = 64 * top as i64 + bitLen_u64(p[top]) - 192;
    // |x - 1| = z / 2^(192 + g), and the same as a fraction
    let mut zw = [0u64; 3];
    shr_u64Array(&mut zw, 3, &p, 7, cut);
    let g = sh - cut - 192;
    let mut fw = [0u64; 3];
    shr_u64Array(&mut fw, 3, &zw, 3, g);
    let z = fixedThree(zw[0], zw[1], zw[2]);
    let f = fixedThree(fw[0], fw[1], fw[2]);
    let mut h = load_fixed192(&FIXED_INV[13]);
    for n in (2..=12).rev() {
        let t = mul_fixed192(h, f);
        h = if neg {
            add_fixed192(load_fixed192(&FIXED_INV[n]), t).0
        } else {
            sub_fixed192(load_fixed192(&FIXED_INV[n]), t)
        };
    }
    let t = mul_fixed192(z, mul_fixed192(f, h));
    let mut carry: u64 = 0;
    let y: Fixed192;
    if neg {
        (y, carry) = add_fixed192(z, t);
    } else {
        y = sub_fixed192(z, t);
    }
    m[0] = y.w0;
    m[1] = y.w1;
    m[2] = y.w2;
    m[3] = carry;
    192 + g
}
