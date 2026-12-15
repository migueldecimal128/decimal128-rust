// 320/160 division, for isqrt_320. Schoolbook over 64-bit limbs in the
// shape of GMP's mpn_sbpi1_div_qr: normalize, then per quotient limb one
// Moller-Granlund DIV3BY2 estimate on the top three remainder limbs (ReciprocalDivMG),
// a multiply-subtract of the divisor's remaining low limb, and at most one add-back. A
// one-limb divisor takes the DIV2BY1 loop instead. When the top two remainder limbs
// equal the divisor's, DIV3BY2's precondition fails and the quotient limb is 2^64 - 1.
//
// In Rust: the DIV3BY2 step (reciprocal_div_mg.rs) subtracts q*d then d, so it never
// had Swift's q+1 wrap.
//
// Nothing in the library uses it now: its only caller is isqrt_320, whose only caller is
// sqrtFloorScaled48 (u320_sqrt.rs), which nothing calls. It is kept, with its tests,
// from the D48 work.

use super::quot320::Quot320Rem160;
use super::reciprocal_div_mg::{
    divRem_q64r64_128x64x64_v_mg, divRem_q64r128_192x128x64_v_mg, vReciprocal_64_64_mg,
    vReciprocal_64_128_mg,
};
use super::u320::{U192, U320, bitLen_int_320, limbs_320};
use crate::verify::demand;

/// x / y and x mod y for a nonzero y < 2^160 (as a U192) and any x < 2^320.
pub(crate) fn divRem_320_160_mg(x: U320, y: U192) -> Quot320Rem160 {
    let y3 = U320::from_u192(y);
    demand("division by zero", !y.is_zero());
    verify!("divisor wider than 160 bits", bitLen_int_320(y3) <= 160);
    let y_bits = bitLen_int_320(y3);
    let y_limbs = ((y_bits + 63) >> 6) as usize; // 1..3
    let shift = (64 * y_limbs as i64 - y_bits) as u32; // leading zeros of the top limb
    let ya = limbs_320(y3);
    let xa = limbs_320(x);

    // Normalized divisor d[0..2] (top bit of d[y_limbs-1] set) and dividend
    // u[0..5]; u[6] = 0 guards the first step.
    let mut d = [0u64; 3];
    let mut u = [0u64; 7];
    if shift == 0 {
        d.copy_from_slice(&ya[0..3]);
        u[0..5].copy_from_slice(&xa);
    } else {
        let rs = 64 - shift;
        d[0] = ya[0] << shift;
        d[1] = (ya[1] << shift) | (ya[0] >> rs);
        d[2] = (ya[2] << shift) | (ya[1] >> rs);
        u[0] = xa[0] << shift;
        let mut i = 1;
        while i < 5 {
            u[i] = (xa[i] << shift) | (xa[i - 1] >> rs);
            i += 1;
        }
        u[5] = xa[4] >> rs;
    }
    let mut q = [0u64; 6];

    if y_limbs == 1 {
        let dd = d[0];
        let v = vReciprocal_64_64_mg(dd as i64);
        let mut r: u64 = 0;
        let mut i = 6;
        while i > 0 {
            i -= 1;
            let s = divRem_q64r64_128x64x64_v_mg(r as i64, u[i] as i64, dd as i64, v);
            q[i] = s.quotDw0 as u64;
            r = s.remDw0 as u64;
        }
        return Quot320Rem160::new(assemble_320(q), U192::from_dw0((r >> shift) as i64));
    }

    let n = y_limbs; // 2 or 3
    let d1 = d[n - 1];
    let d0 = d[n - 2];
    let v = vReciprocal_64_128_mg(d1 as i64, d0 as i64);

    let mut j = 7 - n; // quotient limbs q[0 .. 6-n]
    while j > 0 {
        j -= 1;
        let n2 = u[j + n];
        let n1 = u[j + n - 1];
        let mut qj: u64;
        if (n2 == d1) && (n1 == d0) {
            // DIV3BY2's precondition fails; the quotient limb is 2^64 - 1.
            qj = u64::MAX;
            let mut cy: u64 = 0;
            let mut i = 0;
            while i < n {
                let p = (qj as u128) * (d[i] as u128);
                let (lo, o) = (p as u64).overflowing_add(cy);
                cy = ((p >> 64) as u64).wrapping_add(o as u64);
                if u[j + i] < lo {
                    cy = cy.wrapping_add(1);
                }
                u[j + i] = u[j + i].wrapping_sub(lo);
                i += 1;
            }
            u[j + n] = u[j + n].wrapping_sub(cy);
            verify!("", u[j + n] == 0);
        } else {
            let s = divRem_q64r128_192x128x64_v_mg(
                n2 as i64,
                n1 as i64,
                u[j + n - 2] as i64,
                d1 as i64,
                d0 as i64,
                v,
            );
            qj = s.quotDw0 as u64;
            let mut r0 = s.remDw0 as u64;
            let mut r1 = s.remDw1 as u64;
            // Subtract qj * d[0 .. n-3] (one limb when n == 3) below the estimate.
            let mut cy: u64 = 0;
            let mut i = 0;
            while i < n - 2 {
                let p = (qj as u128) * (d[i] as u128);
                let (lo, o) = (p as u64).overflowing_add(cy);
                cy = ((p >> 64) as u64).wrapping_add(o as u64);
                if u[j + i] < lo {
                    cy = cy.wrapping_add(1);
                }
                u[j + i] = u[j + i].wrapping_sub(lo);
                i += 1;
            }
            let b0 = r0 < cy;
            r0 = r0.wrapping_sub(cy);
            let b1 = r1 < (b0 as u64);
            r1 = r1.wrapping_sub(b0 as u64);
            u[j + n - 2] = r0;
            if b1 {
                // qj was one too large: add the divisor back.
                let mut c: u64 = 0;
                i = 0;
                while i < n - 1 {
                    let (t1, o1) = u[j + i].overflowing_add(d[i]);
                    let (t2, o2) = t1.overflowing_add(c);
                    u[j + i] = t2;
                    c = (o1 as u64) + (o2 as u64);
                    i += 1;
                }
                r1 = r1.wrapping_add(d1).wrapping_add(c);
                qj = qj.wrapping_sub(1);
            }
            u[j + n - 1] = r1;
            u[j + n] = 0;
        }
        q[j] = qj;
    }

    // Remainder: u[0 .. n-1] >> shift.
    let mut rem = [0u64; 3];
    let mut i = 0;
    while i < n {
        let mut w = u[i] >> shift;
        if (shift != 0) && (i + 1 < n) {
            w |= u[i + 1] << (64 - shift);
        }
        rem[i] = w;
        i += 1;
    }
    Quot320Rem160::new(
        assemble_320(q),
        U192::new(rem[0] as i64, rem[1] as i64, rem[2] as i64),
    )
}

#[inline(always)]
fn assemble_320(q: [u64; 6]) -> U320 {
    verify!("quotient wider than 320 bits", q[5] == 0);
    U320::new(
        q[0] as i64,
        q[1] as i64,
        q[2] as i64,
        q[3] as i64,
        q[4] as i64,
    )
}
