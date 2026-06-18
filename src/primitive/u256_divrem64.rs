// The simple-division unit (PrimitiveLayer.md D3, §4.4): full 256÷64 quotient
// and 64-bit remainder, divisor nonzero. The public dispatcher specializes by
// divisor width (power-of-two / 16-bit / 32-bit / 33–64-bit); the divMod*
// kernels are module-internal long division in 16/32-bit chunks.

use super::primitive_tables::{MASK16L, MASK32L, MASK48L};
use super::quot256_rem64::Quot256Rem64;
use super::u256::{U256, shr_256_256_typed};
use crate::verify::{demand, impossible};

/// `(hi:lo) / y`, `(hi:lo) % y` with `hi < y` so the quotient fits in 64 bits
/// — the Rust spelling of Swift's `UInt64.dividingFullWidth`.
#[inline(always)]
fn div_full_64(hi: u64, lo: u64, y: u64) -> (u64, u64) {
    let num = ((hi as u128) << 64) | (lo as u128);
    let yy = y as u128;
    ((num / yy) as u64, (num % yy) as u64)
}

/// Returns `(x / y0, x % y0)` — full 256÷64 quotient and 64-bit remainder.
pub(crate) fn divRem_q256r64_256x64(
    xDw0: i64,
    xDw1: i64,
    xDw2: i64,
    xDw3: i64,
    y0: i64,
) -> Quot256Rem64 {
    let y0 = y0 as u64;
    let x = U256::new(xDw0, xDw1, xDw2, xDw3);

    if y0 <= 1 {
        if y0 == 0 {
            impossible("division by zero");
        }
        // y0 == 1
        return Quot256Rem64::from_quot_rem(x, 0);
    }

    let dw0 = x.dw0 as u64;
    // bitLen <= 64: single hardware divide
    if x.bitLen() <= 64 {
        let q = dw0 / y0;
        let r = dw0 % y0;
        return Quot256Rem64::from_quot_rem(U256::new(q as i64, 0, 0, 0), r);
    }

    // Power-of-two divisor: shift + mask
    if (y0 & y0.wrapping_sub(1)) == 0 {
        let ntz = y0.trailing_zeros(); // >= 1 since y0 >= 2
        let mask = (1u64 << ntz).wrapping_sub(1);
        let r = dw0 & mask;
        return Quot256Rem64::from_quot_rem(shr_256_256_typed(x, ntz as i64), r);
    }

    // Specialize by divisor width
    if (y0 >> 32) == 0 {
        if (y0 >> 16) == 0 {
            return divRem16(x, y0);
        }
        return divRem32(x, y0);
    }

    // 33–64 bit divisor: 4-step long division using div_full_64.
    divRem256by64_typed(x, y0)
}

/// Direct 4-step long division: U256 ÷ u64, base 2^64 — the 33–64-bit-divisor
/// strategy. Precondition: y > 0.
fn divRem256by64(xDw0: i64, xDw1: i64, xDw2: i64, xDw3: i64, y: i64) -> Quot256Rem64 {
    let x0 = xDw0 as u64;
    let x1 = xDw1 as u64;
    let x2 = xDw2 as u64;
    let x3 = xDw3 as u64;
    let y = y as u64;
    let q3 = x3 / y;
    let r3 = x3 % y;
    let (q2, r2) = div_full_64(r3, x2, y);
    let (q1, r1) = div_full_64(r2, x1, y);
    let (q0, r0) = div_full_64(r1, x0, y);
    Quot256Rem64::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64, r0 as i64)
}

#[inline(always)]
pub(crate) fn divRem256by64_typed(x: U256, y: u64) -> Quot256Rem64 {
    divRem256by64(x.dw0, x.dw1, x.dw2, x.dw3, y as i64)
}

fn divRem32(x: U256, y0: u64) -> Quot256Rem64 {
    if (y0 >> 16) == 0 {
        return divRem16(x, y0);
    }
    verify!("", (y0 >> 32) == 0);

    let bit_len = x.bitLen();
    if bit_len <= 64 {
        return divMod64x32(x.dw0 as u64, y0);
    }
    if bit_len <= 128 {
        return divMod128x32(x.dw1 as u64, x.dw0 as u64, y0);
    }
    if bit_len <= 192 {
        return divMod192x32(x.dw2 as u64, x.dw1 as u64, x.dw0 as u64, y0);
    }
    divMod256x32(x.dw3 as u64, x.dw2 as u64, x.dw1 as u64, x.dw0 as u64, y0)
}

// MARK: - 16-bit divisor dispatch

fn divRem16(x: U256, y0: u64) -> Quot256Rem64 {
    demand("", y0 > 1 && (y0 >> 16) == 0);
    let bit_len = x.bitLen();
    if bit_len <= 64 {
        return divMod64x32(x.dw0 as u64, y0); // intentionally x32
    }
    if bit_len <= 128 {
        return divMod128x16(x.dw1 as u64, x.dw0 as u64, y0);
    }
    if bit_len <= 192 {
        return divMod192x16(x.dw2 as u64, x.dw1 as u64, x.dw0 as u64, y0);
    }
    divMod256x16(x.dw3 as u64, x.dw2 as u64, x.dw1 as u64, x.dw0 as u64, y0)
}

// MARK: - x32 kernels

fn divMod64x32(x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 32) == 0);
    let q0 = x0 / y0;
    let r = x0.wrapping_sub(q0.wrapping_mul(y0));
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, 0, 0, 0), r)
}

fn divMod128x32(x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 32) == 0);

    let q1 = x1 / y0;
    let mut rem = x1.wrapping_sub(q1.wrapping_mul(y0));

    let d1 = (rem << 32) | (x0 >> 32);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 32) | (x0 & MASK32L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q0 = (w1 << 32) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, 0, 0), rem)
}

fn divMod192x32(x2: u64, x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 32) == 0);

    let q2 = x2 / y0;
    let mut rem = x2.wrapping_sub(q2.wrapping_mul(y0));

    let d3 = (rem << 32) | (x1 >> 32);
    let w3 = d3 / y0;
    rem = d3.wrapping_sub(w3.wrapping_mul(y0));
    let d2 = (rem << 32) | (x1 & MASK32L);
    let w2 = d2 / y0;
    rem = d2.wrapping_sub(w2.wrapping_mul(y0));
    let d1 = (rem << 32) | (x0 >> 32);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 32) | (x0 & MASK32L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q1 = (w3 << 32) | w2;
    let q0 = (w1 << 32) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, q2 as i64, 0), rem)
}

fn divMod256x32(x3: u64, x2: u64, x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 32) == 0);

    let q3 = x3 / y0;
    let mut rem = x3.wrapping_sub(q3.wrapping_mul(y0));

    let d5 = (rem << 32) | (x2 >> 32);
    let w5 = d5 / y0;
    rem = d5.wrapping_sub(w5.wrapping_mul(y0));
    let d4 = (rem << 32) | (x2 & MASK32L);
    let w4 = d4 / y0;
    rem = d4.wrapping_sub(w4.wrapping_mul(y0));
    let d3 = (rem << 32) | (x1 >> 32);
    let w3 = d3 / y0;
    rem = d3.wrapping_sub(w3.wrapping_mul(y0));
    let d2 = (rem << 32) | (x1 & MASK32L);
    let w2 = d2 / y0;
    rem = d2.wrapping_sub(w2.wrapping_mul(y0));
    let d1 = (rem << 32) | (x0 >> 32);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 32) | (x0 & MASK32L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q2 = (w5 << 32) | w4;
    let q1 = (w3 << 32) | w2;
    let q0 = (w1 << 32) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64), rem)
}

// MARK: - x16 kernels (48-bit chunking)

fn divMod128x16(x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 16) == 0);

    let q1 = x1 / y0;
    let mut rem = x1.wrapping_sub(q1.wrapping_mul(y0));

    let d1 = (rem << 32) | (x0 >> 32);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 32) | (x0 & MASK32L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q0 = (w1 << 32) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, 0, 0), rem)
}

fn divMod192x16(x2: u64, x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 16) == 0);

    let q2 = x2 / y0;
    let mut rem = x2.wrapping_sub(q2.wrapping_mul(y0));

    let d2 = (rem << 48) | (x1 >> 16);
    let w2 = d2 / y0;
    rem = d2.wrapping_sub(w2.wrapping_mul(y0));
    let d1 = (rem << 48) | ((x1 & MASK16L) << 32) | (x0 >> 32);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 32) | (x0 & MASK32L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q1 = (w2 << 16) | (w1 >> 32);
    let q0 = (w1 << 32) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, q2 as i64, 0), rem)
}

fn divMod256x16(x3: u64, x2: u64, x1: u64, x0: u64, y0: u64) -> Quot256Rem64 {
    verify!("", (y0 >> 16) == 0);

    let q3 = x3 / y0;
    let mut rem = x3.wrapping_sub(q3.wrapping_mul(y0));

    let d3 = (rem << 48) | (x2 >> 16);
    let w3 = d3 / y0;
    rem = d3.wrapping_sub(w3.wrapping_mul(y0));
    let d2 = (rem << 48) | ((x2 & MASK16L) << 32) | (x1 >> 32);
    let w2 = d2 / y0;
    rem = d2.wrapping_sub(w2.wrapping_mul(y0));
    let d1 = (rem << 48) | ((x1 & MASK32L) << 16) | (x0 >> 48);
    let w1 = d1 / y0;
    rem = d1.wrapping_sub(w1.wrapping_mul(y0));
    let d0 = (rem << 48) | (x0 & MASK48L);
    let w0 = d0 / y0;
    rem = d0.wrapping_sub(w0.wrapping_mul(y0));

    let q2 = (w3 << 16) | (w2 >> 32);
    let q1 = (w2 << 32) | (w1 >> 16);
    let q0 = (w1 << 48) | w0;
    Quot256Rem64::from_quot_rem(U256::new(q0 as i64, q1 as i64, q2 as i64, q3 as i64), rem)
}
