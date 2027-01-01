// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Base2Float: radix-2 floating point whose significand is bn 64-bit words, bn = 4, 6 or 12 (256,
// 384 or 768 bits). A number is (-1)^neg * 0.w * 2^e, with the top bit of w[bn - 1] set, or
// zero, with w all 0; e has no fixed range, and there are no subnormals, infinities or NaNs.
// Not an IEEE 754 format. The operations: add, multiply, divide, square root and times a power
// of ten, each right to a few last bits. Every function takes the word count bn; a number
// holds 12 words whatever its bn, and only the low bn are in use. base2_float_kernel.rs calls
// with bn = 6, then 12; fixed_point_hyperbolic.rs and fixed_point_trig.rs with bn = 4. Ported
// from decimal128-c (core/src/Base2FloatArithmetic.h), which ported it from
// decimal128-c-libbid 648b420 (src/bid_wide_impl.h).
//
// In Rust: C's functions name_base2Float(bn, ...) are methods of Base2Float that take bn
// first and keep C's names; C's temporary arrays are sized by the widest number here too. C's
// double functions are the same operations here: floor, frexp and ldexp in whole numbers
// (exact, as C's are for these values), sqrt, log and atan through f64::sqrt, f64::ln and
// f64::atan with std, and without it (the crate is no_std without libm) the correctly rounded
// square root of d128_hypot.rs and series for the logarithm and the arctangent, only seeds,
// close to the libm values.

#[cfg(not(feature = "std"))]
use super::d128_hypot::sqrtDoubleInWholeNumbers;
use super::fixed_point_exp_log::{mul_u64Array, neg_u64Array, shr_u64Array, sqr_u64Array};
use super::*;
use crate::primitive::*;

/// The words of the widest number: what a number holds, and the temporary arrays are sized by.
pub(crate) const BASE2_FLOAT_MOST_WORD_COUNT: usize = 12;

/// (-1)^neg * 0.w * 2^e, w least significant word first (C's Base2Float).
#[derive(Clone, Copy)]
pub(crate) struct Base2Float {
    pub(crate) w: [u64; BASE2_FLOAT_MOST_WORD_COUNT],
    pub(crate) e: i64,
    pub(crate) neg: bool,
}

// MARK: - C's double functions

/// (int)floor(v), for the |v| below 2^52 here.
#[inline(always)]
pub(crate) fn floorToInteger(v: f64) -> i64 {
    let t = v as i64;
    t - (((t as f64) > v) as i64)
}

/// x * 2^e, as C's ldexp for a normal result.
#[inline(always)]
fn scaleByPowerOfTwo(x: f64, e: i64) -> f64 {
    let mut v = x;
    let mut k = e;
    while k > 1000 {
        v *= f64::from_bits((1000 + 1023) << 52);
        k -= 1000;
    }
    while k < -1000 {
        v *= f64::from_bits((1023 - 1000) << 52);
        k += 1000;
    }
    v * f64::from_bits(((k + 1023) as u64) << 52)
}

/// d as m * 2^e with |m| in [1/2, 1), or 0 and 0 (C's frexp), for a normal or zero d.
#[inline(always)]
fn fractionAndExponent(d: f64) -> (f64, i64) {
    if d == 0.0 {
        return (d, 0);
    }
    let bits = d.to_bits();
    let ex = ((bits >> 52) & 0x7ff) as i64;
    (
        f64::from_bits((bits & !(0x7ffu64 << 52)) | (1022u64 << 52)),
        ex - 1022,
    )
}

/// The correctly rounded square root of a positive normal double: f64::sqrt with std.
#[cfg(feature = "std")]
#[inline(always)]
pub(crate) fn sqrtDouble(v: f64) -> f64 {
    v.sqrt()
}

/// The correctly rounded square root of a positive normal double, in whole numbers.
#[cfg(not(feature = "std"))]
#[inline(always)]
pub(crate) fn sqrtDouble(v: f64) -> f64 {
    sqrtDoubleInWholeNumbers(v)
}

/// The natural logarithm of a positive double, a seed: f64::ln (the platform's libm log, as
/// C's) with std.
#[cfg(feature = "std")]
#[inline(always)]
pub(crate) fn logDouble(v: f64) -> f64 {
    v.ln()
}

/// The natural logarithm of a positive normal double, a seed, without libm: v = m 2^k with
/// m in [sqrt(1/2), sqrt(2)), ln m = 2 (s + s^3/3 + s^5/5 + ...) for s = (m - 1)/(m + 1),
/// |s| below 0.172, sixteen terms; within a few last bits of the libm value.
#[cfg(not(feature = "std"))]
pub(crate) fn logDouble(v: f64) -> f64 {
    let (mut m, mut k) = fractionAndExponent(v);
    if m < core::f64::consts::FRAC_1_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut sum = 0.0;
    for n in (0..16).rev() {
        sum = 1.0 / ((2 * n + 1) as f64) + s2 * sum;
    }
    (k as f64) * core::f64::consts::LN_2 + 2.0 * s * sum
}

/// The arctangent of a double from 0 to 1, a seed: f64::atan (the platform's libm atan, as
/// C's) with std.
#[cfg(feature = "std")]
#[inline(always)]
pub(crate) fn atanDouble(v: f64) -> f64 {
    v.atan()
}

/// The arctangent of a double from 0 to 1, a seed, without libm: atan v = 4 atan s for
/// s = v / ((1 + sqrt(1 + v^2)) (1 + sqrt(1 + w^2))), w = v / (1 + sqrt(1 + v^2)), s below
/// 0.2, and atan s = s - s^3/3 + s^5/5 - ..., sixteen terms; within a few last bits of the
/// libm value.
#[cfg(not(feature = "std"))]
pub(crate) fn atanDouble(v: f64) -> f64 {
    let w = v / (1.0 + sqrtDouble(1.0 + v * v));
    let s = w / (1.0 + sqrtDouble(1.0 + w * w));
    let s2 = s * s;
    let mut sum = 0.0;
    for n in (0..16).rev() {
        let t = 1.0 / ((2 * n + 1) as f64);
        sum = t - s2 * sum;
    }
    4.0 * s * sum
}

/// hi:lo / d and the remainder, hi below d (C's udiv128).
#[inline(always)]
pub(crate) fn divideTwoWords(hi: u64, lo: u64, d: u64) -> (u64, u64) {
    let n = ((hi as u128) << 64) | lo as u128;
    ((n / d as u128) as u64, (n % d as u128) as u64)
}

// MARK: - bn-word arithmetic

impl Base2Float {
    #[inline(always)]
    pub(crate) fn isZero(&self, bn: usize) -> bool {
        self.w[bn - 1] == 0
    }

    /// The number w[0 .. n) * 2^(e - 64 n), n at least bn + 1, normalized.
    #[inline(always)]
    pub(crate) fn norm(bn: usize, w: &[u64], n: usize, e: i64, neg: bool) -> Base2Float {
        let mut r = Base2Float {
            w: [0u64; BASE2_FLOAT_MOST_WORD_COUNT],
            e: 0,
            neg: false,
        };
        let mut top = n as i64 - 1;
        while (top >= 0) && (w[top as usize] == 0) {
            top -= 1;
        }
        if top < 0 {
            return r;
        }
        let sh = 64 - bitLen_u64(w[top as usize]);
        for i in 0..bn as i64 {
            let hi = if top - i >= 0 {
                w[(top - i) as usize]
            } else {
                0
            };
            let lo = if top - i > 0 {
                w[(top - i - 1) as usize]
            } else {
                0
            };
            r.w[bn - 1 - i as usize] = if sh == 0 {
                hi
            } else {
                (hi << sh) | (lo >> (64 - sh))
            };
        }
        r.e = e - 64 * (n as i64 - 1 - top) - sh;
        r.neg = neg;
        r
    }

    #[inline(always)]
    pub(crate) fn of(bn: usize, v: i64) -> Base2Float {
        let mut w = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 1];
        w[bn] = v.unsigned_abs();
        Base2Float::norm(bn, &w, bn + 1, 64, v < 0)
    }

    #[inline(always)]
    pub(crate) fn of128(bn: usize, c: u128) -> Base2Float {
        let mut w = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 1];
        w[bn] = (c >> 64) as u64;
        w[bn - 1] = c as u64;
        Base2Float::norm(bn, &w, bn + 1, 128, false)
    }

    /// The top bn words of a 12-word constant, times 2^e.
    #[inline(always)]
    pub(crate) fn load(bn: usize, c: &[u64; 12], e: i64) -> Base2Float {
        let mut r = Base2Float {
            w: [0u64; BASE2_FLOAT_MOST_WORD_COUNT],
            e,
            neg: false,
        };
        r.w[..bn].copy_from_slice(&c[12 - bn..]);
        r
    }

    #[inline(always)]
    pub(crate) fn mul(self, bn: usize, b: Base2Float) -> Base2Float {
        let mut p = [0u64; 2 * BASE2_FLOAT_MOST_WORD_COUNT];
        mul_u64Array(&mut p, &self.w, bn, &b.w, bn);
        Base2Float::norm(bn, &p, 2 * bn, self.e + b.e, self.neg != b.neg)
    }

    /// self^2, the same as self.mul(bn, self): the exact square, normalized (C's sqr_base2Float).
    #[inline(always)]
    pub(crate) fn sqr(self, bn: usize) -> Base2Float {
        let mut p = [0u64; 2 * BASE2_FLOAT_MOST_WORD_COUNT];
        sqr_u64Array(&mut p, &self.w, bn);
        Base2Float::norm(bn, &p, 2 * bn, 2 * self.e, false)
    }

    #[inline(always)]
    pub(crate) fn mulw(self, bn: usize, m: u64) -> Base2Float {
        let mut p = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 1];
        mul_u64Array(&mut p, &[m], 1, &self.w, bn);
        Base2Float::norm(bn, &p, bn + 1, self.e + 64, self.neg)
    }

    #[inline(always)]
    pub(crate) fn divw(self, bn: usize, d: u64) -> Base2Float {
        let mut q = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 2];
        let mut r: u64 = 0;
        for i in (0..bn + 2).rev() {
            (q[i], r) = divideTwoWords(r, if i >= 2 { self.w[i - 2] } else { 0 }, d);
        }
        Base2Float::norm(bn, &q, bn + 2, self.e, self.neg)
    }

    #[inline(always)]
    pub(crate) fn negate(mut self) -> Base2Float {
        self.neg = !self.neg;
        self
    }

    #[inline(always)]
    pub(crate) fn scale(mut self, n: i64) -> Base2Float {
        self.e += n;
        self
    }

    pub(crate) fn add(self, bn: usize, b: Base2Float) -> Base2Float {
        if self.isZero(bn) {
            return b;
        }
        if b.isZero(bn) {
            return self;
        }
        let (a, b) = if self.e < b.e { (b, self) } else { (self, b) };
        if a.e - b.e > 64 * (bn as i64 + 1) {
            return a;
        }
        let mut x = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 2];
        let mut y = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 2];
        let mut z = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 2];
        x[1..bn + 1].copy_from_slice(&a.w[..bn]);
        y[1..bn + 1].copy_from_slice(&b.w[..bn]);
        shr_u64Array(&mut z, bn + 2, &y, bn + 2, a.e - b.e);
        let mut c: u64 = 0;
        if a.neg == b.neg {
            for i in 0..bn + 2 {
                (x[i], c) = add64(x[i], z[i], c);
            }
            return Base2Float::norm(bn, &x, bn + 2, a.e + 64, a.neg);
        }
        for i in 0..bn + 2 {
            (x[i], c) = sub64(x[i], z[i], c);
        }
        if c != 0 {
            neg_u64Array(&mut x, bn + 2);
        }
        Base2Float::norm(bn, &x, bn + 2, a.e + 64, a.neg != (c != 0))
    }

    #[inline(always)]
    pub(crate) fn sub(self, bn: usize, b: Base2Float) -> Base2Float {
        self.add(bn, b.negate())
    }

    /// For |exponent| below 1000.
    #[inline(always)]
    pub(crate) fn toDouble(self, bn: usize) -> f64 {
        let d = scaleByPowerOfTwo(
            self.w[bn - 1] as f64 + self.w[bn - 2] as f64 * f64::from_bits((1023 - 64) << 52),
            self.e - 64,
        );
        if self.neg { -d } else { d }
    }

    #[inline(always)]
    pub(crate) fn ofDouble(bn: usize, d: f64) -> Base2Float {
        let (m, e) = fractionAndExponent(d);
        Base2Float::of(bn, (m * f64::from_bits((1023 + 53) << 52)) as i64).scale(e - 53)
    }

    pub(crate) fn inv(mut self, bn: usize) -> Base2Float {
        let e = self.e;
        self.e = 0;
        let mut r = Base2Float::ofDouble(bn, 1.0 / self.toDouble(bn));
        let mut bits = 50;
        while bits < 64 * bn {
            r = r.add(
                bn,
                r.mul(bn, Base2Float::of(bn, 1).sub(bn, self.mul(bn, r))),
            );
            bits *= 2;
        }
        r.scale(-e)
    }

    #[inline(always)]
    pub(crate) fn div(self, bn: usize, b: Base2Float) -> Base2Float {
        self.mul(bn, b.inv(bn))
    }

    /// self / 10^k, k from 0 to 19: divw by 10^k with reciprocal multiplies, no divide
    #[inline(always)]
    pub(crate) fn divPow10w(self, bn: usize, k: i64) -> Base2Float {
        let mut q = [0u64; BASE2_FLOAT_MOST_WORD_COUNT + 2];
        let mut r: u64 = 0;
        for i in (0..bn + 2).rev() {
            (q[i], r) = udiv128_pow10(r, if i >= 2 { self.w[i - 2] } else { 0 }, k);
        }
        Base2Float::norm(bn, &q, bn + 2, self.e, self.neg)
    }

    /// self * 10^j
    pub(crate) fn pow10(self, bn: usize, j: i64) -> Base2Float {
        let mut a = self;
        let mut n = if j < 0 { -j } else { j };
        if n <= 76 {
            while n > 0 {
                let t = if n < 19 { n } else { 19 };
                a = if j < 0 {
                    a.divPow10w(bn, t)
                } else {
                    a.mulw(bn, p10lo(t))
                };
                n -= 19;
            }
            return a;
        }
        let mut r = Base2Float::of(bn, 1);
        let mut p = Base2Float::of(bn, 10);
        while n > 0 {
            if (n & 1) != 0 {
                r = r.mul(bn, p);
            }
            p = p.sqr(bn);
            n >>= 1;
        }
        if j < 0 { a.div(bn, r) } else { a.mul(bn, r) }
    }

    /// self >= 0
    pub(crate) fn sqrt(mut self, bn: usize) -> Base2Float {
        if self.isZero(bn) {
            return self;
        }
        let half = self.e >> 1;
        self.e &= 1;
        let mut r = Base2Float::ofDouble(bn, 1.0 / sqrtDouble(self.toDouble(bn)));
        let mut bits = 50;
        while bits < 64 * bn {
            let t = Base2Float::of(bn, 1).sub(bn, self.mul(bn, r.sqr(bn)));
            r = r.add(bn, r.mul(bn, t).scale(-1));
            bits *= 2;
        }
        self.mul(bn, r).scale(half)
    }
}
