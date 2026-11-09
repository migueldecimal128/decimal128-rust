// The 128-bit divRem family (PrimitiveLayer.md §4.2).

use super::quot128_rem64::Quot128Rem64;
use super::quot128_rem128::Quot128Rem128;
use super::reciprocal_div_mg::{divRem_q64r64_128x64x64_v_mg, vReciprocal_64_64_mg};
use super::u128::U128;
use super::u128_arith::fromLoHi_128_64x64;
use crate::verify::demand;

/// Returns `(x / y, x % y)` for a 64-bit divisor; `y` nonzero.
///
/// Mirrors the Swift two-step (`xDw1 / y`, then a 128÷64 of the carried
/// remainder joined with `xDw0`). Because `r1 < y`, the joined `(r1:xDw0)`
/// quotient fits in 64 bits, so the native `u128` divide reproduces
/// `dividingFullWidth` exactly.
#[inline(always)]
pub(crate) fn divRem_q128r64_128x64(xDw0: i64, xDw1: i64, y: i64) -> Quot128Rem64 {
    let xd0 = xDw0 as u64;
    let xd1 = xDw1 as u64;
    let yu = y as u64;
    demand("division by zero", yu != 0);
    let q1 = xd1 / yu;
    let r1 = xd1 % yu;
    let num = ((r1 as u128) << 64) | (xd0 as u128);
    let q0 = (num / (yu as u128)) as u64;
    let r0 = (num % (yu as u128)) as u64;
    Quot128Rem64::new(q0 as i64, q1 as i64, r0 as i64)
}

/// Returns `(x / y, x % y)` for a 192-bit dividend `(xDw2:xDw1:xDw0)` and a 64-bit
/// divisor, when the quotient fits 128 bits (PrimitiveLayer.md D54). Precondition:
/// `xDw2 <u y`, which is exactly that bound and also excludes `y == 0`. Two quotient
/// words, high first: one M&G reciprocal build + two DIV2BY1 steps (the native
/// `u128 / u64` lowers to a `__udivti3` call on arm64, measured slower).
#[inline(always)]
pub(crate) fn divRem_q128r64_192x64(xDw0: i64, xDw1: i64, xDw2: i64, y: i64) -> Quot128Rem64 {
    verify!("quotient exceeds 128 bits", (xDw2 as u64) < (y as u64));
    let d = y as u64;
    let shift = d.leading_zeros();
    let dn = d << shift;
    let v = vReciprocal_64_64_mg(dn as i64);
    let (x0, x1, x2) = (xDw0 as u64, xDw1 as u64, xDw2 as u64);
    let (mut u2, mut u1, mut u0) = (x2, x1, x0);
    if shift != 0 {
        u2 = (x2 << shift) | (x1 >> (64 - shift));
        u1 = (x1 << shift) | (x0 >> (64 - shift));
        u0 = x0 << shift;
    }
    let s1 = divRem_q64r64_128x64x64_v_mg(u2 as i64, u1 as i64, dn as i64, v);
    let s0 = divRem_q64r64_128x64x64_v_mg(s1.remDw0, u0 as i64, dn as i64, v);
    Quot128Rem64::new(s0.quotDw0, s1.quotDw0, ((s0.remDw0 as u64) >> shift) as i64)
}

/// Returns `(x / y, x % y)`; `y` nonzero (D15). The native `u128` divide
/// subsumes the Swift JVM-family Knuth-D dispatch.
#[inline(always)]
pub(crate) fn divRem_q128r128_128x128(xDw0: i64, xDw1: i64, yDw0: i64, yDw1: i64) -> Quot128Rem128 {
    let y = fromLoHi_128_64x64(yDw0, yDw1).0;
    demand("division by zero", y != 0);
    let x = fromLoHi_128_64x64(xDw0, xDw1).0;
    let q = x / y;
    let r = x % y;
    Quot128Rem128::from_quot_rem(U128(q), U128(r))
}
