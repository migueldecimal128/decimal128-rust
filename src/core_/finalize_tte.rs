// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The reciprocals of 10^j, j in [1, 76] (recip10_128_m / recip10_128_s, in
// PrimitiveTables), for the ties-to-even roundings that divide a wide value by a power of
// ten in one multiply (d128_multiply_tte, d128_add_tte, d128_fma_tte;
// GoUbdKernelGapWorkOrder.md L1, L5, FMA).
//
// The division by d = 10^j (1 <= j <= 76) is by a reciprocal. With l = bitLen(d) - 1,
// s = max(l - 6, 0) and m = floor(2^(128+s) / d), for a dividend p < d * 2^120 and
// a = floor(p / 2^s), the estimate qe = floor(a * m / 2^128) is q = floor(p / d) or
// q - 1:
//   - a < 2^127: for s = l - 6, a < d * 2^(120-s) < 2^(l+1+120-l+6); for s = 0,
//     d <= 100 < 2^7 and a = p < 2^127.
//   - m < 2^125, since m <= 2^(128+s) / 2^l.
//   - qe <= p / d, since a <= p / 2^s and m <= 2^(128+s) / d.
//   - p / d - a * m / 2^128 < (a + m + 1) / 2^128 < 1, so q < qe + 2.
// For j <= 34 the remainder p - qe * d is in [0, 2d), below 2^128 (2 * 10^34 < 2^115),
// so it is exact from the low 128 bits alone, and one comparison with d corrects qe.
// Past j = 34 (divRemPow10_256) the divisor and the remainder take four words; the
// bound on m and the proof are unchanged. The quotients here are below
// 10^34 + 1 < 2^120, inside the bound.
//
// mul64/add64/sub64 are Go's bits.Mul64/Add64/Sub64, so the ties-to-even kernels read
// as the Go reference does.
//
// In Rust: the helpers are #[inline(always)]: Go writes them into their callers by
// hand (its inliner stops at cost 80); Rust keeps them shared (WorkOrder section 5).
// shl64 gives 0 for a shift by 64, as Go's shifts do (Rust's panics or masks).

use crate::primitive::*;

/// a * b as (hi, lo): Go's bits.Mul64.
#[inline(always)]
pub(crate) fn mul64(a: u64, b: u64) -> (u64, u64) {
    let p = (a as u128) * (b as u128);
    ((p >> 64) as u64, p as u64)
}

/// a + b + c and its carry: Go's bits.Add64, c in {0, 1}.
#[inline(always)]
pub(crate) fn add64(a: u64, b: u64, c: u64) -> (u64, u64) {
    let (s1, c1) = a.overflowing_add(b);
    let (s2, c2) = s1.overflowing_add(c);
    (s2, (c1 | c2) as u64)
}

/// a - b - c and its borrow: Go's bits.Sub64, c in {0, 1}.
#[inline(always)]
pub(crate) fn sub64(a: u64, b: u64, c: u64) -> (u64, u64) {
    let (d1, b1) = a.overflowing_sub(b);
    let (d2, b2) = d1.overflowing_sub(c);
    (d2, (b1 | b2) as u64)
}

/// The number of significant bits of w (0 for 0): Go's bits.Len64.
#[inline(always)]
pub(crate) fn bitLen_u64(w: u64) -> i64 {
    64 - w.leading_zeros() as i64
}

/// x << n, 0 for n == 64 (Go's shift; Rust's panics or masks).
#[inline(always)]
pub(crate) fn shl64(x: u64, n: u32) -> u64 {
    x.checked_shl(n).unwrap_or(0)
}

#[inline(always)]
pub(crate) fn p10lo(p: i64) -> u64 {
    pow10_128_dw0(p) as u64
}
#[inline(always)]
pub(crate) fn p10hi(p: i64) -> u64 {
    pow10_128_dw1(p) as u64
}

/// pow10_4 returns 10^t, t in [0, 77], as four words.
#[inline(always)]
pub(crate) fn pow10_4(t: i64) -> (u64, u64, u64, u64) {
    if t <= 38 {
        return (p10lo(t), p10hi(t), 0, 0);
    }
    (
        pow10_256_dw0(t - 39) as u64,
        pow10_256_dw1(t - 39) as u64,
        pow10_256_dw2(t - 39) as u64,
        pow10_256_dw3(t - 39) as u64,
    )
}

/// digitLen_u128 is the number of decimal digits of (hi:lo) (0 for 0): the estimate
/// from the bit length is the count or one short, and it is short exactly when the
/// value less 10^t does not borrow. No data-dependent branch.
#[inline(always)]
pub(crate) fn digitLen_u128(lo: u64, hi: u64) -> i64 {
    let n = if hi != 0 {
        64 + bitLen_u64(hi)
    } else {
        bitLen_u64(lo)
    };
    let t = (n * 1233) >> 12;
    let (_, b0) = sub64(lo, p10lo(t), 0);
    let (_, b) = sub64(hi, p10hi(t), b0);
    t + 1 - b as i64
}

/// digitLen_u256 is the number of decimal digits of (p3:p2:p1:p0), at most 77 (0 for
/// 0): the estimate from the bit length is the count or one short, and it is short
/// exactly when the value less 10^t does not borrow. The bit length is taken by
/// selects: the values of one band vary in which word is the top one.
#[inline(always)]
pub(crate) fn digitLen_u256(p0: u64, p1: u64, p2: u64, p3: u64) -> i64 {
    let mut n = bitLen_u64(p0);
    n = if p1 != 0 { 64 + bitLen_u64(p1) } else { n };
    n = if p2 != 0 { 128 + bitLen_u64(p2) } else { n };
    n = if p3 != 0 { 192 + bitLen_u64(p3) } else { n };
    let t = (n * 1233) >> 12;
    let (w0, w1, w2, w3) = pow10_4(t);
    let (_, b) = sub64(p0, w0, 0);
    let (_, b) = sub64(p1, w1, b);
    let (_, b) = sub64(p2, w2, b);
    let (_, b) = sub64(p3, w3, b);
    t + 1 - b as i64
}

/// divRemPow10_recip128 returns (hi:lo) / 10^j and its remainder, for j in [1, 34] and
/// a quotient below 2^120, by the reciprocal above and one correction.
#[inline(always)]
pub(crate) fn divRemPow10_recip128(lo: u64, hi: u64, j: i64) -> (u64, u64, u64, u64) {
    let (d0, d1) = (p10lo(j), p10hi(j));
    let s = recip10_128_s(j & 63) as u32;
    let sh = s & 63;
    let (mut a0, mut a1) = ((lo >> sh) | shl64(hi, 64 - sh), hi >> sh);
    if s >= 64 {
        a0 = hi >> sh;
        a1 = 0;
    }
    let m0 = recip10_128_m((j << 1) & 127);
    let m1 = recip10_128_m(((j << 1) | 1) & 127);
    let (h00, _) = mul64(a0, m0);
    let (h01, l01) = mul64(a0, m1);
    let (h10, l10) = mul64(a1, m0);
    let (h11, l11) = mul64(a1, m1);
    let (mid, c1) = add64(h00, l01, 0);
    let (_, c2) = add64(mid, l10, 0);
    let (q0, c1) = add64(h01, h10, c1);
    let (q0, c2) = add64(q0, l11, c2);
    let q1 = h11.wrapping_add(c1).wrapping_add(c2);
    let (rh, rl) = mul64(q0, d0);
    let rh = rh
        .wrapping_add(q0.wrapping_mul(d1))
        .wrapping_add(q1.wrapping_mul(d0));
    let (r0, c) = sub64(lo, rl, 0);
    let (r1, _) = sub64(hi, rh, c);
    let (_, lt) = sub64(r0, d0, 0);
    let (_, lt) = sub64(r1, d1, lt);
    let ge = lt ^ 1; // 1 when the remainder reaches d
    let (q0, c) = add64(q0, ge, 0);
    let q1 = q1.wrapping_add(c);
    let (r0, c) = sub64(r0, d0 & ge.wrapping_neg(), 0);
    let (r1, _) = sub64(r1, d1 & ge.wrapping_neg(), c);
    (q0, q1, r0, r1)
}

/// divRemPow10_256 returns (p3:p2:p1:p0) / 10^j and the remainder, for j in [1, 76] and
/// a quotient below 2^120: the reciprocal above, with the divisor and the remainder in
/// four words, and one correction.
#[inline(always)]
pub(crate) fn divRemPow10_256(
    p0: u64,
    p1: u64,
    p2: u64,
    p3: u64,
    j: i64,
) -> (u64, u64, u64, u64, u64, u64) {
    let (d0, d1, d2, d3) = pow10_4(j);
    // a = p >> s, below 2^127: words w and w + 1 of p shifted by sh (s < 248, so
    // w <= 3; the words past p3 are zero).
    let s = recip10_128_s(j & 127) as u32;
    let (w, sh) = (s >> 6, s & 63);
    let uw0 = if w == 0 {
        p0
    } else if w == 1 {
        p1
    } else if w == 2 {
        p2
    } else {
        p3
    };
    let uw1 = if w == 0 {
        p1
    } else if w == 1 {
        p2
    } else if w == 2 {
        p3
    } else {
        0
    };
    let uw2 = if w == 0 {
        p2
    } else if w == 1 {
        p3
    } else {
        0
    };
    let a0 = (uw0 >> sh) | shl64(uw1, 64 - sh);
    let a1 = (uw1 >> sh) | shl64(uw2, 64 - sh);
    let m0 = recip10_128_m((j << 1) & 255);
    let m1 = recip10_128_m(((j << 1) | 1) & 255);
    let (h00, _) = mul64(a0, m0);
    let (h01, l01) = mul64(a0, m1);
    let (h10, l10) = mul64(a1, m0);
    let (h11, l11) = mul64(a1, m1);
    let (mid, c1) = add64(h00, l01, 0);
    let (_, c2) = add64(mid, l10, 0);
    let (q0, c1) = add64(h01, h10, c1);
    let (q0, c2) = add64(q0, l11, c2);
    let q1 = h11.wrapping_add(c1).wrapping_add(c2);
    // r = p - q * d, modulo 2^256.
    let (t1, t0) = mul64(q0, d0);
    let (g1, f1) = mul64(q0, d1);
    let (g2, f2) = mul64(q0, d2);
    let (e1, k1) = mul64(q1, d0);
    let (e2, k2) = mul64(q1, d1);
    let (x1, c) = add64(t1, f1, 0);
    let (x2, c3) = add64(g1, f2, c);
    let x3 = g2.wrapping_add(q0.wrapping_mul(d3)).wrapping_add(c3);
    let (x1, c) = add64(x1, k1, 0);
    let (x2, c3) = add64(x2, e1, c);
    let x3 = x3.wrapping_add(c3);
    let (x2, c) = add64(x2, k2, 0);
    let x3 = x3
        .wrapping_add(e2)
        .wrapping_add(q1.wrapping_mul(d2))
        .wrapping_add(c);
    let (r0, c) = sub64(p0, t0, 0);
    let (r1, c) = sub64(p1, x1, c);
    let (r2, c) = sub64(p2, x2, c);
    let (r3, _) = sub64(p3, x3, c);
    let (_, lt) = sub64(r0, d0, 0);
    let (_, lt) = sub64(r1, d1, lt);
    let (_, lt) = sub64(r2, d2, lt);
    let (_, lt) = sub64(r3, d3, lt);
    let ge = lt ^ 1; // 1 when the remainder reaches d
    let (q0, c) = add64(q0, ge, 0);
    let q1 = q1.wrapping_add(c);
    let (r0, c) = sub64(r0, d0 & ge.wrapping_neg(), 0);
    let (r1, c) = sub64(r1, d1 & ge.wrapping_neg(), c);
    let (r2, c) = sub64(r2, d2 & ge.wrapping_neg(), c);
    let (r3, _) = sub64(r3, d3 & ge.wrapping_neg(), c);
    (q0, q1, r0, r1, r2, r3)
}
