// The wide-precision kernel: binary floating point of 6, then 12, 64-bit words, for the
// results the fixed-point paths cannot decide. Slow, simple and right: ported from
// decimal128-c e8ef54e (core/src/WidePrecisionKernel.c, core/src/WidePrecisionKernelBody.h),
// which ported it from decimal128-c-libbid 648b420 (src/bid_wide.c, src/bid_wide_impl.h),
// which checks it against a 20,000-bit oracle: exp, ln, the rounding test and the hyperbolic
// functions; its trig functions follow with their own step.
// Each operation is right to a few last bits; WIDE_SAFE (64 BN - 80) leaves 80 bits for all
// of them.
//
// In Rust: C's body, included for BN 6 and 12 with its functions named name_wBN, is methods
// of WideFloat<BN> (wide_precision_arithmetic.rs) and the generic hyperbolicInWords; C's
// out-parameter is the Option returned.

use super::fixed_point_exp_log::{fixedTen, wordsShiftRight, wordsToUnsigned128};
use super::wide_precision_arithmetic::{WideFloat, floorToInteger, logDouble};
use super::wide_precision_tables::WIDE_LN2;
use super::*;
use crate::primitive::*;

/// The function of wide_precision_kernel.rs and fixed_point_hyperbolic.rs (C's WideHyperbolic).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WideHyperbolic {
    WIDE_SINH,
    WIDE_COSH,
    WIDE_TANH,
    WIDE_ASINH,
    WIDE_ACOSH,
    WIDE_ATANH,
}

impl<const BN: usize> WideFloat<BN> {
    /// e^self, |self| below 2^20
    fn exp(self) -> WideFloat<BN> {
        let a = self;
        if a.isZero() || (a.e < -64 * BN as i64) {
            return WideFloat::of(1).add(a);
        }
        // C: 1.4426950408889634, the same double
        let k = floorToInteger(
            (if a.e < -900 { WideFloat::of(0) } else { a }).toDouble() * core::f64::consts::LOG2_E
                + 0.5,
        );
        let mut r = a.sub(
            WideFloat::load(&WIDE_LN2, 0)
                .mulw(k.unsigned_abs())
                .scale(0),
        );
        if k < 0 {
            r = a.add(WideFloat::load(&WIDE_LN2, 0).mulw((-k) as u64));
        }
        r.e -= 12;
        let mut s = WideFloat::of(1);
        for n in (1..=(64 * BN / 12) as u64).rev() {
            s = WideFloat::of(1).add(s.mul(r).divw(n));
        }
        for _ in 0..12 {
            s = s.mul(s);
        }
        s.scale(k)
    }

    /// ln self, self > 0
    fn ln(self) -> WideFloat<BN> {
        let mut a = self;
        let mut k = a.e;
        a.e = 0;
        if a.toDouble() < 0.7 {
            a.e = 1;
            k -= 1;
        }
        let y = WideFloat::ofDouble(logDouble(a.toDouble()));
        let t = a.mul(y.negate().exp()).sub(WideFloat::of(1));
        let mut s = WideFloat::of(0);
        if !t.isZero() {
            for n in (1..=(64 * BN as i64 / -t.e + 2)).rev() {
                s = WideFloat::of(1).divw(n as u64).sub(t.mul(s));
            }
            s = s.mul(t);
        }
        let mut l = WideFloat::load(&WIDE_LN2, 0).mulw(k.unsigned_abs());
        l.neg = k < 0;
        // Near 1, where they would cancel, k is 0.
        l.add(y.add(s))
    }

    /// self rounded, its error being below 2^(self.e - safe). None when undecided; 12 words
    /// take the result as it is.
    fn round(self, safe: i64, rounding: Round, ctxnull: Option<&Context>) -> Option<D128> {
        let mut v = self;
        if v.isZero() || ((safe < 130) && (BN != 12)) {
            return None;
        }
        let neg = v.neg;
        v.neg = false;
        // C: 0.30102999566398120, the same double
        let mut d = floorToInteger(((v.e as f64) - 1.0) * core::f64::consts::LOG10_2);
        for _ in 0..4 {
            let y = v.pow10(33 - d);
            if (y.e < 100) || (y.e > 127) {
                return None; // y is near 10^33 to 10^34
            }
            let mut o = [0u64; 14];
            let mut a = [0u64; 14];
            a[..BN].copy_from_slice(&y.w);
            // the value is a / 2^(64 BN - y.e): the integer, and the 256 bits below it
            let shift = 64 * BN as i64 - y.e - 256;
            wordsShiftRight(&mut o, 6, &a, BN, if shift < 0 { 0 } else { shift });
            let z = wordsToUnsigned128(o[5], o[4]);
            if z >= fixedTen(34) {
                d += 1;
                continue;
            }
            if z < fixedTen(33) {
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
            if ((window < 8) || (all0 == 0) || (all1 == ones)) && (BN != 12) {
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
}

/// fn of |x| = c 10^q, below 10^5 for sinh and cosh, in BN words (C's hyperbolic_wBN).
fn hyperbolicInWords<const BN: usize>(
    fn_: WideHyperbolic,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> Option<D128> {
    let x = WideFloat::<BN>::of128(c).pow10(q);
    let one = WideFloat::<BN>::of(1);
    let mut v: WideFloat<BN>;
    let mut safe = 64 * BN as i64 - 80; // WIDE_SAFE
    if (fn_ == WideHyperbolic::WIDE_SINH)
        || (fn_ == WideHyperbolic::WIDE_COSH)
        || (fn_ == WideHyperbolic::WIDE_TANH)
    {
        let e = x.exp();
        let i = e.inv();
        let sum = e.add(i);
        let diff = e.sub(i);
        if fn_ != WideHyperbolic::WIDE_COSH {
            safe -= e.e - diff.e; // for a small x
        }
        v = if fn_ == WideHyperbolic::WIDE_TANH {
            diff.div(sum)
        } else {
            (if fn_ == WideHyperbolic::WIDE_SINH {
                diff
            } else {
                sum
            })
            .scale(-1)
        };
    } else {
        // |x - 1| exactly, for x near 1
        let unit: u128 = if (q <= 0) && (q >= -34) {
            fixedTen(-q)
        } else {
            0
        };
        let mut less = if unit != 0 {
            WideFloat::<BN>::of128(unit.abs_diff(c)).pow10(q)
        } else {
            x.sub(one)
        };
        less.neg = false;
        if fn_ == WideHyperbolic::WIDE_ATANH {
            v = one.add(x).div(less).ln().scale(-1);
        } else {
            let sq = if fn_ == WideHyperbolic::WIDE_ACOSH {
                less.mul(x.add(one))
            } else {
                x.mul(x).add(one)
            };
            v = x.add(sq.sqrt()).ln();
        }
        if v.e < 0 {
            safe += v.e - 1; // the logarithm of a value near 1
        }
    }
    v.neg = neg;
    v.round(safe, rounding, ctxnull)
}

/// fn of x = (-1)^neg c 10^q, correctly rounded, with every flag. |x| below 10^5 for sinh
/// and cosh; not 0, and inside the domain (acosh: x > 1; atanh: |x| < 1); not an exact
/// result.
pub(crate) fn widePrecisionHyperbolic(
    fn_: WideHyperbolic,
    neg: bool,
    c: u128,
    q: i64,
    rounding: Round,
    ctxnull: Option<&Context>,
) -> D128 {
    if let Some(r) = hyperbolicInWords::<6>(fn_, neg, c, q, rounding, ctxnull) {
        return r;
    }
    if let Some(r) = hyperbolicInWords::<12>(fn_, neg, c, q, rounding, ctxnull) {
        return r;
    }
    verify!("12 words round every result", false);
    D128_QNAN0
}
