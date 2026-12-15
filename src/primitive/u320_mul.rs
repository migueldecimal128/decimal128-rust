// U320 multiplies (nothing in the library uses them now; they are kept, with their
// tests, from the D48 work). In every port but Zig, each product is written
// out as 64x64 -> 128 limb products in comba (column) order into an accumulator wide
// enough that a column sum never loses a carry -- the shape of mul512_256x256
// (DivPow10RecipMul256).
//
// In Rust: an (acc_lo: u128, acc_hi: u64) accumulator. Native u128 is a language type
// on every Rust target, so there is one body (no C-style synth twin).

use super::primitive_tables::{
    pow10_128_dw0, pow10_128_dw1, pow10_256_dw0, pow10_256_dw1, pow10_256_dw2, pow10_256_dw3,
    pow10_320_dw0, pow10_320_dw1, pow10_320_dw2, pow10_320_dw3, pow10_320_dw4,
};
use super::u320::{U192, U320, fromLimbs_320, limbLen_320, limbs_320};

// The comba column over the accumulator (acc_lo, acc_hi): `mac!` adds one
// 64x64 product, `emit!` takes the column's low limb and moves the carry down.
macro_rules! mac {
    ($lo:ident, $hi:ident, $a:expr, $b:expr) => {{
        let prod = ($a as u128) * ($b as u128);
        let (s, ov) = $lo.overflowing_add(prod);
        $lo = s;
        $hi += ov as u64;
    }};
}
macro_rules! emit {
    ($lo:ident, $hi:ident) => {{
        let r = $lo as u64;
        $lo = ($lo >> 64) | (($hi as u128) << 64);
        $hi = 0;
        r
    }};
}

/// x * y for two 48-digit coefficients (each < 2^160, so the product is < 2^320):
/// the 3x3 comba, nine limb products.
#[inline]
#[allow(unused_assignments)] // the final emit! clears acc_hi, never re-read
pub(crate) fn mul_320_192x192(x: U192, y: U192) -> U320 {
    let (a0, a1, a2) = (x.dw0 as u64, x.dw1 as u64, x.dw2 as u64);
    let (b0, b1, b2) = (y.dw0 as u64, y.dw1 as u64, y.dw2 as u64);
    let mut acc_lo: u128 = 0;
    let mut acc_hi: u64 = 0;

    mac!(acc_lo, acc_hi, a0, b0);
    let r0 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b1);
    mac!(acc_lo, acc_hi, a1, b0);
    let r1 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b2);
    mac!(acc_lo, acc_hi, a1, b1);
    mac!(acc_lo, acc_hi, a2, b0);
    let r2 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a1, b2);
    mac!(acc_lo, acc_hi, a2, b1);
    let r3 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a2, b2);
    let r4 = emit!(acc_lo, acc_hi);
    let r5 = acc_lo as u64;
    verify!("mul_320_192x192 overflow", r5 == 0);
    let _ = r5;
    U320::new(r0 as i64, r1 as i64, r2 as i64, r3 as i64, r4 as i64)
}

/// The full 640-bit product x * y as (lo, hi) halves: the 5x5 comba, 25 limb
/// products. The recipmul divPow10 kernel's reciprocal multiply.
#[allow(unused_assignments)] // the final emit! clears acc_hi, never re-read
pub(crate) fn mulWide_640_320x320(x: U320, y: U320) -> (U320, U320) {
    let [a0, a1, a2, a3, a4] = limbs_320(x);
    let [b0, b1, b2, b3, b4] = limbs_320(y);
    let mut acc_lo: u128 = 0;
    let mut acc_hi: u64 = 0;

    mac!(acc_lo, acc_hi, a0, b0);
    let r0 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b1);
    mac!(acc_lo, acc_hi, a1, b0);
    let r1 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b2);
    mac!(acc_lo, acc_hi, a1, b1);
    mac!(acc_lo, acc_hi, a2, b0);
    let r2 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b3);
    mac!(acc_lo, acc_hi, a1, b2);
    mac!(acc_lo, acc_hi, a2, b1);
    mac!(acc_lo, acc_hi, a3, b0);
    let r3 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a0, b4);
    mac!(acc_lo, acc_hi, a1, b3);
    mac!(acc_lo, acc_hi, a2, b2);
    mac!(acc_lo, acc_hi, a3, b1);
    mac!(acc_lo, acc_hi, a4, b0);
    let r4 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a1, b4);
    mac!(acc_lo, acc_hi, a2, b3);
    mac!(acc_lo, acc_hi, a3, b2);
    mac!(acc_lo, acc_hi, a4, b1);
    let r5 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a2, b4);
    mac!(acc_lo, acc_hi, a3, b3);
    mac!(acc_lo, acc_hi, a4, b2);
    let r6 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a3, b4);
    mac!(acc_lo, acc_hi, a4, b3);
    let r7 = emit!(acc_lo, acc_hi);
    mac!(acc_lo, acc_hi, a4, b4);
    let r8 = emit!(acc_lo, acc_hi);
    let r9 = acc_lo as u64;
    (
        fromLimbs_320([r0, r1, r2, r3, r4]),
        fromLimbs_320([r5, r6, r7, r8, r9]),
    )
}

// MARK: - Width-aware multiply by 10^k (D-4)

/// x * 10^k, 0 <= k <= 96; the product must fit 320 bits.
///
/// 10^k is read at its own width, never built as a five-limb value: 1 limb for
/// k <= 19 (10^19 < 2^64), 2 for k <= 38 (region A), 3 for k <= 57 (10^57 <
/// 2^192; region B's top dword is zero), 4 for k <= 77 (region B), 5 for
/// 78..96 (region C). Only x's nonzero limbs take part, so a three-limb 48-digit
/// coefficient times 10^k (k <= 19) costs three limb products, not fifteen.
/// Region B's zero low dword for k >= 64 is part of the value (2^64 divides
/// 10^k), not padding, and is not special-cased.
#[inline]
pub(crate) fn mulPow10_320(x: U320, k: i64) -> U320 {
    verify!("", (k >= 0) && (k <= 96));
    if k == 0 {
        return x;
    }
    let mut m = [0u64; 5];
    let m_len: usize;
    if k <= 38 {
        m[0] = pow10_128_dw0(k) as u64;
        m[1] = pow10_128_dw1(k) as u64;
        m_len = if k <= 19 { 1 } else { 2 };
    } else if k <= 77 {
        let i = k - 39;
        m[0] = pow10_256_dw0(i) as u64;
        m[1] = pow10_256_dw1(i) as u64;
        m[2] = pow10_256_dw2(i) as u64;
        m[3] = pow10_256_dw3(i) as u64;
        m_len = if k <= 57 { 3 } else { 4 };
    } else {
        let i = k - 78;
        m[0] = pow10_320_dw0(i) as u64;
        m[1] = pow10_320_dw1(i) as u64;
        m[2] = pow10_320_dw2(i) as u64;
        m[3] = pow10_320_dw3(i) as u64;
        m[4] = pow10_320_dw4(i) as u64;
        m_len = 5;
    }
    mulTrunc_320(x, m, m_len)
}

/// x * m for an mLen-limb m, the product known to fit 320 bits: operand-scanning
/// schoolbook over x's nonzero limbs and m's limbs only.
#[inline(always)]
pub(crate) fn mulTrunc_320(x: U320, m: [u64; 5], mLen: usize) -> U320 {
    let a = limbs_320(x);
    let x_len = limbLen_320(x);
    verify!("mulPow10_320 overflow", (x_len == 0) || (x_len + mLen <= 6));
    let mut r = [0u64; 5];
    let mut i = 0;
    while i < x_len {
        let mut carry: u64 = 0;
        let mut j = 0;
        while (j < mLen) && (i + j < 5) {
            let p = (a[i] as u128) * (m[j] as u128);
            let (s1, o1) = (p as u64).overflowing_add(r[i + j]);
            let (s2, o2) = s1.overflowing_add(carry);
            r[i + j] = s2;
            carry = ((p >> 64) as u64)
                .wrapping_add(o1 as u64)
                .wrapping_add(o2 as u64);
            j += 1;
        }
        if i + mLen < 5 {
            r[i + mLen] = carry;
        } else {
            verify!("mulPow10_320 overflow", carry == 0);
        }
        i += 1;
    }
    fromLimbs_320(r)
}

/// x * y for a one-limb y; the product must fit 320 bits (exp's range
/// reduction n * ln10).
#[inline]
pub(crate) fn mul_320_320x64(x: U320, y: i64) -> U320 {
    let mut m = [0u64; 5];
    m[0] = y as u64;
    mulTrunc_320(x, m, if y == 0 { 0 } else { 1 })
}
