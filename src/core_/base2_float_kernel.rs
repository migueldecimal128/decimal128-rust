// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The base-2 float kernel: 6 words, then 12 (base2_float_arithmetic.rs), for the results the
// fixed-point paths cannot decide. Slow, simple and right: ported from decimal128-c
// (core/src/Base2FloatKernel.c), which ported it from decimal128-c-libbid 648b420
// (src/bid_wide.c, src/bid_wide_impl.h), which checks it against a 20,000-bit oracle: exp, ln,
// the rounding test, the hyperbolic functions, its trig functions and its inverse trig
// functions (angle), to which decimal128-c c8ddff1, 4c4a943 and 853412f add the
// half-revolution forms. Each operation is right to a few last bits; base2FloatSafeBitCount
// leaves 80 bits for all of them.
//
// In Rust: C's functions name_base2Float(bn, ...) are methods and associated functions of
// Base2Float (base2_float_arithmetic.rs) that take bn first; C's out-parameter is the Option
// returned.

use super::base2_float_arithmetic::{
    Base2Float, atanDouble, divideTwoWords, floorToInteger, logDouble,
};
use super::base2_float_tables::{
    BASE2_FLOAT_INV_PI, BASE2_FLOAT_INV_PI_WORDS, BASE2_FLOAT_LN2, BASE2_FLOAT_PI,
};
use super::fixed_point_exp_log::{mul_u64Array, neg_u64Array, pack_128_64x64, shr_u64Array};
use super::multi_precision_elementary::powerOfTen128;
use super::*;
use crate::primitive::*;

/// The function of base2_float_kernel.rs and fixed_point_hyperbolic.rs (C's HyperbolicFunction).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum HyperbolicFunction {
    HYPERBOLIC_FUNCTION_SINH,
    HYPERBOLIC_FUNCTION_COSH,
    HYPERBOLIC_FUNCTION_TANH,
    HYPERBOLIC_FUNCTION_ASINH,
    HYPERBOLIC_FUNCTION_ACOSH,
    HYPERBOLIC_FUNCTION_ATANH,
}

/// The half-revolution kernels: sin, cos, tan and cot of pi g, for g in (0, 1/4] after the
/// exact reduction of d128_trig_pi.rs (C's TrigPiFunction).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrigPiFunction {
    TRIG_PI_FUNCTION_SIN,
    TRIG_PI_FUNCTION_COS,
    TRIG_PI_FUNCTION_TAN,
    TRIG_PI_FUNCTION_COT,
}

/// C's TrigFunction.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrigFunction {
    TRIG_FUNCTION_SIN,
    TRIG_FUNCTION_COS,
    TRIG_FUNCTION_TAN,
}

/// C's ArcFunction.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArcFunction {
    ARC_FUNCTION_ATAN2,
    ARC_FUNCTION_ASIN,
    ARC_FUNCTION_ACOS,
}

impl Base2Float {
    /// The bits of a bn-word result that are right: 80 are left for the error of the operations.
    #[inline(always)]
    fn base2FloatSafeBitCount(bn: usize) -> i64 {
        64 * bn as i64 - 80
    }

    /// e^self, |self| below 2^20
    fn exp(self, bn: usize) -> Base2Float {
        let a = self;
        if a.isZero(bn) || (a.e < -64 * bn as i64) {
            return Base2Float::of(bn, 1).add(bn, a);
        }
        // C: 1.4426950408889634, the same double
        let k = floorToInteger(
            (if a.e < -900 { Base2Float::of(bn, 0) } else { a }).toDouble(bn)
                * core::f64::consts::LOG2_E
                + 0.5,
        );
        let mut r = a.sub(
            bn,
            Base2Float::load(bn, &BASE2_FLOAT_LN2, 0)
                .mulw(bn, k.unsigned_abs())
                .scale(0),
        );
        if k < 0 {
            r = a.add(
                bn,
                Base2Float::load(bn, &BASE2_FLOAT_LN2, 0).mulw(bn, (-k) as u64),
            );
        }
        r.e -= 12;
        let mut s = Base2Float::of(bn, 1);
        for n in (1..=(64 * bn / 12) as u64).rev() {
            s = Base2Float::of(bn, 1).add(bn, s.mul(bn, r).divw(bn, n));
        }
        for _ in 0..12 {
            s = s.sqr(bn);
        }
        s.scale(k)
    }

    /// ln self, self > 0
    fn ln(self, bn: usize) -> Base2Float {
        let mut a = self;
        let mut k = a.e;
        a.e = 0;
        if a.toDouble(bn) < 0.7 {
            a.e = 1;
            k -= 1;
        }
        let y = Base2Float::ofDouble(bn, logDouble(a.toDouble(bn)));
        let t = a.mul(bn, y.negate().exp(bn)).sub(bn, Base2Float::of(bn, 1));
        let mut s = Base2Float::of(bn, 0);
        if !t.isZero(bn) {
            for n in (1..=(64 * bn as i64 / -t.e + 2)).rev() {
                s = Base2Float::of(bn, 1)
                    .divw(bn, n as u64)
                    .sub(bn, t.mul(bn, s));
            }
            s = s.mul(bn, t);
        }
        let mut l = Base2Float::load(bn, &BASE2_FLOAT_LN2, 0).mulw(bn, k.unsigned_abs());
        l.neg = k < 0;
        // Near 1, where they would cancel, k is 0.
        l.add(bn, y.add(bn, s))
    }

    /// sin self, for 0 <= self <= pi/2
    fn sin(self, bn: usize) -> Base2Float {
        let q = self.sqr(bn);
        let mut s = Base2Float::of(bn, 1);
        for n in (1..=(12 * bn as u64 + 12)).rev() {
            s = Base2Float::of(bn, 1).sub(bn, q.mul(bn, s).divw(bn, 2 * n * (2 * n + 1)));
        }
        self.mul(bn, s)
    }

    /// atan self, for 0 <= self <= 1: y + atan((t cos y - sin y) / (cos y + t sin y)), y =
    /// atan t in double. A t below 2^-64 bn is its own arctangent to more than bn words (atan t
    /// = t - t^3/3 + ...).
    fn atan(self, bn: usize) -> Base2Float {
        let mut t = self;
        if t.isZero(bn) || (t.e < -64 * bn as i64) {
            return t;
        }
        let y = Base2Float::ofDouble(bn, atanDouble(t.toDouble(bn)));
        if !y.isZero(bn) {
            let sn = y.sin(bn);
            let cs = Base2Float::load(bn, &BASE2_FLOAT_PI, 1).sub(bn, y).sin(bn);
            t = t.mul(bn, cs).sub(bn, sn).div(bn, cs.add(bn, t.mul(bn, sn)));
        }
        if t.isZero(bn) {
            return y;
        }
        let q = t.sqr(bn);
        let mut s = Base2Float::of(bn, 0); // t is below 2^-45
        for n in (0..=(64 * bn as i64 / (-2 * t.e) + 2)).rev() {
            s = Base2Float::of(bn, 1)
                .divw(bn, (2 * n + 1) as u64)
                .sub(bn, q.mul(bn, s));
        }
        y.add(bn, t.mul(bn, s))
    }

    /// self rounded, its error being below 2^(self.e - safe). None when undecided; 12 words
    /// take the result as it is.
    fn round(
        self,
        bn: usize,
        safe: i64,
        rounding: Round,
        ctxnull: Option<&Context>,
    ) -> Option<D128> {
        let mut v = self;
        if v.isZero(bn) || ((safe < 130) && (bn != 12)) {
            return None;
        }
        let neg = v.neg;
        v.neg = false;
        // C: 0.30102999566398120, the same double
        let mut d = floorToInteger(((v.e as f64) - 1.0) * core::f64::consts::LOG10_2);
        for _ in 0..4 {
            let y = v.pow10(bn, 33 - d);
            if (y.e < 100) || (y.e > 127) {
                return None; // y is near 10^33 to 10^34
            }
            let mut o = [0u64; 14];
            let mut a = [0u64; 14];
            a[..bn].copy_from_slice(&y.w[..bn]);
            // the value is a / 2^(64 bn - y.e): the integer, and the 256 bits below it
            let shift = 64 * bn as i64 - y.e - 256;
            shr_u64Array(&mut o, 6, &a, bn, if shift < 0 { 0 } else { shift });
            let z = pack_128_64x64(o[5], o[4]);
            if z >= powerOfTen128(34) {
                d += 1;
                continue;
            }
            if z < powerOfTen128(33) {
                d -= 1;
                continue;
            }
            let f = [
                o[0] << 1,
                (o[1] << 1) | (o[0] >> 63),
                (o[2] << 1) | (o[1] >> 63),
                (o[3] << 1) | (o[2] >> 63),
            ];
            let mut window = safe - y.e;
            if window > 250 {
                window = 250;
            }
            let ones = u64::MAX;
            let mut all0: u64 = 0;
            let mut all1: u64 = ones;
            let mut left = window - 1;
            let mut i: i64 = 3;
            while (left > 0) && (i >= 0) {
                let mask = if left >= 64 { ones } else { !(ones >> left) };
                all0 |= f[i as usize] & mask;
                all1 &= f[i as usize] | !mask;
                left -= 64;
                i -= 1;
            }
            if ((window < 8) || (all0 == 0) || (all1 == ones)) && (bn != 12) {
                return None;
            }
            let residue = if (o[3] >> 63) != 0 {
                RESIDUE_GT_HALF
            } else {
                RESIDUE_LT_HALF
            };
            return Some(finalize_128_ctxnull(
                neg,
                d - 33,
                U128(z),
                residue,
                rounding,
                ctxnull,
            ));
        }
        None
    }

    /// fn of |x| = c 10^q, below 10^5 for sinh and cosh, in bn words (C's hyperbolic_base2Float).
    fn hyperbolic(
        bn: usize,
        fn_: HyperbolicFunction,
        neg: bool,
        c: u128,
        q: i64,
        rounding: Round,
        ctxnull: Option<&Context>,
    ) -> Option<D128> {
        let x = Base2Float::of128(bn, c).pow10(bn, q);
        let one = Base2Float::of(bn, 1);
        let mut v: Base2Float;
        let mut safe = Base2Float::base2FloatSafeBitCount(bn);
        if (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH)
            || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH)
            || (fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH)
        {
            let e = x.exp(bn);
            let i = e.inv(bn);
            let sum = e.add(bn, i);
            let diff = e.sub(bn, i);
            if fn_ != HyperbolicFunction::HYPERBOLIC_FUNCTION_COSH {
                safe -= e.e - diff.e; // for a small x
            }
            v = if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_TANH {
                diff.div(bn, sum)
            } else {
                (if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_SINH {
                    diff
                } else {
                    sum
                })
                .scale(-1)
            };
        } else {
            // |x - 1| exactly, for x near 1
            let unit: u128 = if (q <= 0) && (q >= -34) {
                powerOfTen128(-q)
            } else {
                0
            };
            let mut less = if unit != 0 {
                Base2Float::of128(bn, unit.abs_diff(c)).pow10(bn, q)
            } else {
                x.sub(bn, one)
            };
            less.neg = false;
            if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ATANH {
                v = one.add(bn, x).div(bn, less).ln(bn).scale(-1);
            } else {
                let sq = if fn_ == HyperbolicFunction::HYPERBOLIC_FUNCTION_ACOSH {
                    less.mul(bn, x.add(bn, one))
                } else {
                    x.sqr(bn).add(bn, one)
                };
                v = x.add(bn, sq.sqrt(bn)).ln(bn);
            }
            if v.e < 0 {
                safe += v.e - 1; // the logarithm of a value near 1
            }
        }
        v.neg = neg;
        v.round(bn, safe, rounding, ctxnull)
    }

    /// fn of pi g, g = n 10^-k / 2^a in (0, 1/4]: sin pi g, and cos pi g as sin pi (1/2 - g)
    /// (C's trigPi_base2Float).
    fn trigPi(
        bn: usize,
        fn_: TrigPiFunction,
        neg: bool,
        n: u128,
        k: i64,
        a: i64,
        rounding: Round,
        ctxnull: Option<&Context>,
    ) -> Option<D128> {
        let g = Base2Float::of128(bn, n).pow10(bn, -k).scale(-a);
        let pi = Base2Float::load(bn, &BASE2_FLOAT_PI, 2);
        let sn = pi.mul(bn, g).sin(bn);
        let mut v = sn;
        if fn_ != TrigPiFunction::TRIG_PI_FUNCTION_SIN {
            let cs = pi
                .mul(bn, Base2Float::of(bn, 1).scale(-1).sub(bn, g))
                .sin(bn);
            v = if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_COS {
                cs
            } else if fn_ == TrigPiFunction::TRIG_PI_FUNCTION_TAN {
                sn.div(bn, cs)
            } else {
                cs.div(bn, sn)
            };
        }
        v.neg = neg;
        v.round(bn, 64 * bn as i64 - 80, rounding, ctxnull) // BASE2_FLOAT_SAFE_BIT_COUNT
    }

    /// x / pi, plus 1/2 if asked, is k + f. Returns f's distance to the nearest integer, whether k
    /// is odd, whether f is above 1/2, and 1/2 less that distance. |x| = c 10^q at least 10^-21.
    /// The 7 words beyond bn cover 126 bits that a distance can lose, 70 for a small x, and c's
    /// 113 (C's turns_base2Float).
    fn turns(bn: usize, c: u128, q: i64, plusHalf: bool) -> (Base2Float, bool, bool, Base2Float) {
        let mut w = [0u64; BASE2_FLOAT_INV_PI_WORDS + 2];
        let cw = [c as u64, (c >> 64) as u64];
        // log2(10) / 64 is below 10 / 192
        let n = bn
            + 7
            + (if q > 0 {
                (q * 10 / 192 + 1) as usize
            } else {
                0
            });
        mul_u64Array(
            &mut w,
            &BASE2_FLOAT_INV_PI[BASE2_FLOAT_INV_PI_WORDS - n..],
            n,
            &cw,
            2,
        );
        let mut q = q;
        while q < 0 {
            let t = if q > -19 { -q } else { 19 };
            let mut r: u64 = 0;
            for i in (0..=n + 1).rev() {
                (w[i], r) = udiv128_pow10(r, w[i], t);
            }
            if q > -19 {
                break;
            }
            q += 19;
        }
        while q > 0 {
            // only the lowest word of the integer is kept
            let t = p10lo(if q < 19 { q } else { 19 });
            let mut carry: u64 = 0;
            for wi in w.iter_mut().take(n + 1) {
                let v = (*wi as u128) * (t as u128) + carry as u128;
                *wi = v as u64;
                carry = (v >> 64) as u64;
            }
            q -= 19;
        }
        if plusHalf {
            let (s, carry) = add64(w[n - 1], 1u64 << 63, 0);
            w[n - 1] = s;
            w[n] = w[n].wrapping_add(carry);
        }
        let odd = (w[n] & 1) != 0;
        let above = (w[n - 1] >> 63) != 0;
        if above {
            neg_u64Array(&mut w, n);
        }
        let d = Base2Float::norm(bn, &w, n, 0, false);
        neg_u64Array(&mut w, n);
        w[n - 1] ^= 1u64 << 63;
        let toHalf = Base2Float::norm(bn, &w, n, 0, false);
        (d, odd, above, toHalf)
    }

    /// sin, cos or tan of x = (-1)^xneg c 10^q: decimal128-c-libbid's trig (C's trig_base2Float).
    fn trig(
        bn: usize,
        fn_: TrigFunction,
        xneg: bool,
        c: u128,
        q: i64,
        rounding: Round,
        ctxnull: Option<&Context>,
    ) -> Option<D128> {
        let pi = Base2Float::load(bn, &BASE2_FLOAT_PI, 2);
        let (d, odd, above, toHalf) =
            Base2Float::turns(bn, c, q, fn_ == TrigFunction::TRIG_FUNCTION_COS);
        let mut v = pi.mul(bn, d).sin(bn);
        if fn_ == TrigFunction::TRIG_FUNCTION_TAN {
            v = v.div(bn, pi.mul(bn, toHalf).sin(bn));
        }
        v.neg = match fn_ {
            TrigFunction::TRIG_FUNCTION_SIN => xneg != odd,
            TrigFunction::TRIG_FUNCTION_COS => odd,
            TrigFunction::TRIG_FUNCTION_TAN => xneg != above,
        };
        v.round(bn, 64 * bn as i64 - 80, rounding, ctxnull) // BASE2_FLOAT_SAFE_BIT_COUNT
    }

    /// The angle of the point (xc 10^xq, yc 10^yq), or of (-xc 10^xq, yc 10^yq) if left, in
    /// radians, or divided by pi if pi. Not both are 0. For asin and acos, where one of them is at
    /// most 1 (the other's c and q are not used), the other is the root of 1 less its square,
    /// which is exact for an argument near 1 (C's angle_base2Float).
    fn angle(
        bn: usize,
        fn_: ArcFunction,
        pi: bool,
        neg: bool,
        left: bool,
        yc: u128,
        yq: i64,
        xc: u128,
        xq: i64,
        rounding: Round,
        ctxnull: Option<&Context>,
    ) -> Option<D128> {
        let mut y = Base2Float::of128(bn, yc).pow10(bn, yq);
        let mut x = Base2Float::of128(bn, xc).pow10(bn, xq);
        let one = Base2Float::of(bn, 1);
        if fn_ != ArcFunction::ARC_FUNCTION_ATAN2 {
            let a = if fn_ == ArcFunction::ARC_FUNCTION_ASIN {
                y
            } else {
                x
            };
            let c = if fn_ == ArcFunction::ARC_FUNCTION_ASIN {
                yc
            } else {
                xc
            };
            let q = if fn_ == ArcFunction::ARC_FUNCTION_ASIN {
                yq
            } else {
                xq
            };
            let mut less = one.sub(bn, a);
            if (q <= 0) && (q >= -34) {
                less = Base2Float::of128(bn, powerOfTen128(-q).wrapping_sub(c)).pow10(bn, q); // exact, near 1
            }
            let root = less.mul(bn, one.add(bn, a)).sqrt(bn);
            if fn_ == ArcFunction::ARC_FUNCTION_ASIN {
                x = root;
            } else {
                y = root;
            }
        }
        let d = x.sub(bn, y);
        let half = Base2Float::load(bn, &BASE2_FLOAT_PI, 1);
        let mut v = if d.neg {
            half.sub(bn, x.div(bn, y).atan(bn))
        } else {
            y.div(bn, x).atan(bn)
        };
        if left {
            v = Base2Float::load(bn, &BASE2_FLOAT_PI, 2).sub(bn, v);
        }
        if pi {
            v = v.div(bn, Base2Float::load(bn, &BASE2_FLOAT_PI, 2));
        }
        v.neg = neg;
        v.round(bn, 64 * bn as i64 - 80, rounding, ctxnull) // BASE2_FLOAT_SAFE_BIT_COUNT
    }
}

/// fn of x = (-1)^neg c 10^q, correctly rounded, with every flag. |x| below 10^5 for sinh
/// and cosh; not 0, and inside the domain (acosh: x > 1; atanh: |x| < 1); not an exact
/// result.
pub(crate) fn base2FloatHyperbolic(
    fn_: HyperbolicFunction,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if let Some(r) = Base2Float::hyperbolic(6, fn_, neg, c, q, rounding, ctxnull) {
        return r;
    }
    if let Some(r) = Base2Float::hyperbolic(12, fn_, neg, c, q, rounding, ctxnull) {
        return r;
    }
    verify!("12 words round every result", false);
    D128_QNAN0
}

/// fn of pi g, g = n 10^-k / 2^a (n nonzero, k at least 1, a 0 or 1) in (0, 1/4], with the
/// sign neg, correctly rounded, with every flag. Never an exact result (d128_trig_pi.rs takes
/// those), and for cos, g at least 10^-18 (d128_trig_pi.rs nudges 1 below that).
pub(crate) fn base2FloatTrigPi(
    fn_: TrigPiFunction,
    neg: bool,
    n: u128,
    k: i64,
    a: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if let Some(r) = Base2Float::trigPi(6, fn_, neg, n, k, a, rounding, ctxnull) {
        return r;
    }
    if let Some(r) = Base2Float::trigPi(12, fn_, neg, n, k, a, rounding, ctxnull) {
        return r;
    }
    verify!("12 words round every result", false);
    D128_QNAN0
}

/// sin, cos or tan of x = (-1)^xneg c 10^q, c nonzero and |x| at least 10^-21, correctly
/// rounded, with every flag.
pub(crate) fn base2FloatTrig(
    fn_: TrigFunction,
    xneg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if let Some(r) = Base2Float::trig(6, fn_, xneg, c, q, rounding, ctxnull) {
        return r;
    }
    if let Some(r) = Base2Float::trig(12, fn_, xneg, c, q, rounding, ctxnull) {
        return r;
    }
    verify!("12 words round every result", false);
    D128_QNAN0
}

/// The angle of the point (x, y), x = (-1)^left xc 10^xq and y = yc 10^yq, in radians, or in
/// half-revolutions if pi, with the sign neg, correctly rounded, with every flag: atan2 (atan
/// is atan2(y, 1)); for asin, y = c 10^q is the argument and x the root of 1 - y^2; for acos, x
/// is |argument| and y the root of 1 - x^2. Not both of x and y are 0; asin and acos of an
/// argument below 1 in magnitude; never an exact result.
pub(crate) fn base2FloatAngle(
    fn_: ArcFunction,
    pi: bool,
    neg: bool,
    left: bool,
    yc: u128,
    yq: i64,
    xc: u128,
    xq: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if let Some(r) = Base2Float::angle(6, fn_, pi, neg, left, yc, yq, xc, xq, rounding, ctxnull) {
        return r;
    }
    if let Some(r) = Base2Float::angle(12, fn_, pi, neg, left, yc, yq, xc, xq, rounding, ctxnull) {
        return r;
    }
    verify!("12 words round every result", false);
    D128_QNAN0
}
