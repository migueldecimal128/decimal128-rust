// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Moller & Granlund reciprocal-divide wrappers (core), replacing Knuth Algorithm D for
// the x > 2^128, y > 2^64 case: instead of one hardware divide per quotient limb, build
// a reciprocal once and issue DIV3BY2 steps (Alg. 5, in the Primitive layer). Two
// wrappers, deliberately distinct:
//   - the divide hot path needs only a <= 128-bit quotient (D128 contract) -> the
//     branch-light 2-step div_256_128_q128r128_mg;
//   - sqrt consumes the full U256 quotient -> the div_256_128_q256r128_mg schoolbook
//     loop.
// Do NOT collapse the hot path into the loop.
//
// In Rust: the 128-bit intermediates are synthesized from (rem_hi, rem_lo) dword pairs,
// so no core file uses native u128.

use crate::primitive::{
    Quot128Rem128, Quot256Rem128, U128, U256, cmp_int_128x128, divRem_q64r128_192x128x64_v_mg,
    vReciprocal_64_128_mg,
};

/// M&G 256/128 division for the D128 divide: x > 2^128, y > 2^64,
/// quotient <= 2^128 (divide contract). One reciprocal build + two DIV3BY2 steps.
pub(crate) fn div_256_128_q128r128_mg(x: U256, y: U128) -> Quot128Rem128 {
    verify!("", y.dw1() != 0);

    let y0 = y.dw0() as u64;
    let y1 = y.dw1() as u64;
    let shift = y1.leading_zeros(); // 0..63 (y1 != 0)
    let (d0, d1) = if shift == 0 {
        (y0, y1)
    } else {
        (y0 << shift, (y1 << shift) | (y0 >> (64 - shift)))
    }; // normalized, top bit set
    let v = vReciprocal_64_128_mg(d1 as i64, d0 as i64);

    let x0 = x.dw0 as u64;
    let x1 = x.dw1 as u64;
    let x2 = x.dw2 as u64;
    let x3 = x.dw3 as u64;
    // _u4 is read only by the (feature-gated) verify! below: a <=128-bit
    // quotient (D128 divide contract) guarantees the top normalized limb is 0.
    let (u0, u1, u2, u3, _u4) = if shift == 0 {
        (x0, x1, x2, x3, 0u64)
    } else {
        let rs = 64 - shift;
        (
            x0 << shift,
            (x1 << shift) | (x0 >> rs),
            (x2 << shift) | (x1 >> rs),
            (x3 << shift) | (x2 >> rs),
            x3 >> rs,
        )
    };
    verify!("quotient exceeds 128 bits", _u4 == 0);
    // Running remainder = top 128 bits of the normalized dividend; < d (qh == 0).
    verify!(
        "quotient exceeds 128 bits (qh)",
        cmp_int_128x128(u2 as i64, u3 as i64, d0 as i64, d1 as i64) < 0
    );

    let s1 =
        divRem_q64r128_192x128x64_v_mg(u3 as i64, u2 as i64, u1 as i64, d1 as i64, d0 as i64, v);
    let q_hi = s1.quotDw0 as u64;
    let mut rem_lo = s1.remDw0 as u64;
    let mut rem_hi = s1.remDw1 as u64;

    let s2 = divRem_q64r128_192x128x64_v_mg(
        rem_hi as i64,
        rem_lo as i64,
        u0 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q_lo = s2.quotDw0 as u64;
    rem_lo = s2.remDw0 as u64;
    rem_hi = s2.remDw1 as u64;

    let (remainder_lo, remainder_hi) = if shift == 0 {
        (rem_lo, rem_hi)
    } else {
        (
            (rem_lo >> shift) | (rem_hi << (64 - shift)),
            rem_hi >> shift,
        )
    };
    Quot128Rem128::new(
        q_lo as i64,
        q_hi as i64,
        remainder_lo as i64,
        remainder_hi as i64,
    )
}

/// Full-quotient M&G 256/128 division: x > 2^128, y > 2^64, quotient up to
/// ~192 bits. The sqrt / D38 callers consume the whole U256 quotient (unlike the
/// divide path's <=128-bit `div_256_128_q128r128_mg`). Schoolbook over the 5-limb
/// dividend / 2-limb divisor: the top two limbs give the 2^192 digit
/// (qh in {0,1}, normalized-divisor property), then one DIV3BY2 per lower limb.
pub(crate) fn div_256_128_q256r128_mg(x: U256, y: U128) -> Quot256Rem128 {
    verify!("", y.dw1() != 0);

    let y0 = y.dw0() as u64;
    let y1 = y.dw1() as u64;
    let shift = y1.leading_zeros(); // 0..63
    let (d0, d1) = if shift == 0 {
        (y0, y1)
    } else {
        (y0 << shift, (y1 << shift) | (y0 >> (64 - shift)))
    };
    let v = vReciprocal_64_128_mg(d1 as i64, d0 as i64);

    let x0 = x.dw0 as u64;
    let x1 = x.dw1 as u64;
    let x2 = x.dw2 as u64;
    let x3 = x.dw3 as u64;
    let (u0, u1, u2, u3, u4) = if shift == 0 {
        (x0, x1, x2, x3, 0u64)
    } else {
        let rs = 64 - shift;
        (
            x0 << shift,
            (x1 << shift) | (x0 >> rs),
            (x2 << shift) | (x1 >> rs),
            (x3 << shift) | (x2 >> rs),
            x3 >> rs,
        )
    };

    // Top two limbs (u4:u3) -> 2^192 quotient digit qh in {0,1}.
    let (mut rem_lo, mut rem_hi, qh): (u64, u64, u64) =
        if cmp_int_128x128(u3 as i64, u4 as i64, d0 as i64, d1 as i64) >= 0 {
            let borrow = if u3 < d0 { 1u64 } else { 0u64 };
            (
                u3.wrapping_sub(d0),
                u4.wrapping_sub(d1).wrapping_sub(borrow),
                1,
            )
        } else {
            (u3, u4, 0)
        };

    let s2 = divRem_q64r128_192x128x64_v_mg(
        rem_hi as i64,
        rem_lo as i64,
        u2 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q2 = s2.quotDw0 as u64;
    rem_lo = s2.remDw0 as u64;
    rem_hi = s2.remDw1 as u64;

    let s1 = divRem_q64r128_192x128x64_v_mg(
        rem_hi as i64,
        rem_lo as i64,
        u1 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q1 = s1.quotDw0 as u64;
    rem_lo = s1.remDw0 as u64;
    rem_hi = s1.remDw1 as u64;

    let s0 = divRem_q64r128_192x128x64_v_mg(
        rem_hi as i64,
        rem_lo as i64,
        u0 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q0 = s0.quotDw0 as u64;
    rem_lo = s0.remDw0 as u64;
    rem_hi = s0.remDw1 as u64;

    let (remainder_lo, remainder_hi) = if shift == 0 {
        (rem_lo, rem_hi)
    } else {
        (
            (rem_lo >> shift) | (rem_hi << (64 - shift)),
            rem_hi >> shift,
        )
    };
    Quot256Rem128::new(
        q0 as i64,
        q1 as i64,
        q2 as i64,
        qh as i64,
        remainder_lo as i64,
        remainder_hi as i64,
    )
}
