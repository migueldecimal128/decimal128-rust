// Möller & Granlund reciprocal-divide wrappers (core), replacing Knuth Algorithm
// D for x > 2^128, y > 2^64. Two wrappers, deliberately distinct: the divide hot
// path needs only a <=128-bit quotient (D128 contract) -> the branch-light 2-step
// div_256_128_q128r128_mg; sqrt / D38 consume the full U256 quotient -> the
// div_256_128_q256r128_mg schoolbook loop. Do NOT collapse one into the other.
//
// Transliterated from decimal128-swift Sources/Core/U256DivMG.swift; native u128.

use crate::primitive::{
    Quot128Rem128, Quot256Rem128, U128, U256, divRem_q64r128_192x128x64_v_mg,
    vReciprocal_64_128_mg,
};

/// 256/128 -> <=128-bit quotient (the D128 divide hot path): x > 2^128, y > 2^64,
/// quotient <= 2^128. One reciprocal build + two DIV3BY2 steps.
pub(crate) fn div_256_128_q128r128_mg(x: U256, y: U128) -> Quot128Rem128 {
    verify!("", (y.0 >> 64) != 0);

    let y_hi = (y.0 >> 64) as u64;
    let shift = y_hi.leading_zeros(); // 0..63 (y_hi != 0)
    let d: u128 = if shift == 0 { y.0 } else { y.0 << shift }; // normalized, top bit set
    let d1 = (d >> 64) as u64;
    let d0 = d as u64;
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

    let mut rem: u128 = ((u3 as u128) << 64) | (u2 as u128); // top 128 bits; < d
    verify!("quotient exceeds 128 bits (qh)", rem < d);

    let s1 = divRem_q64r128_192x128x64_v_mg(
        (rem >> 64) as u64 as i64,
        rem as u64 as i64,
        u1 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q_hi = s1.quotDw0 as u64;
    rem = (((s1.remDw1 as u64) as u128) << 64) | ((s1.remDw0 as u64) as u128);

    let s2 = divRem_q64r128_192x128x64_v_mg(
        (rem >> 64) as u64 as i64,
        rem as u64 as i64,
        u0 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q_lo = s2.quotDw0 as u64;
    rem = (((s2.remDw1 as u64) as u128) << 64) | ((s2.remDw0 as u64) as u128);

    let remainder = if shift == 0 { rem } else { rem >> shift };
    Quot128Rem128::new(
        q_lo as i64,
        q_hi as i64,
        remainder as u64 as i64,
        (remainder >> 64) as u64 as i64,
    )
}

/// 256/128 -> full quotient (sqrt / D38), up to ~192 bits. The Knuth replacement.
/// Schoolbook over the 5-limb dividend / 2-limb divisor: the top two limbs give
/// the 2^192 digit (qh in {0,1}, normalized-divisor property), then one DIV3BY2
/// per lower limb.
pub(crate) fn div_256_128_q256r128_mg(x: U256, y: U128) -> Quot256Rem128 {
    verify!("", (y.0 >> 64) != 0);

    let y_hi = (y.0 >> 64) as u64;
    let shift = y_hi.leading_zeros(); // 0..63
    let d: u128 = if shift == 0 { y.0 } else { y.0 << shift };
    let d1 = (d >> 64) as u64;
    let d0 = d as u64;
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

    let mut rem: u128 = ((u4 as u128) << 64) | (u3 as u128);
    let mut qh: u64 = 0;
    if rem >= d {
        rem -= d;
        qh = 1;
    } // 2^192 quotient digit (0 or 1)

    let s2 = divRem_q64r128_192x128x64_v_mg(
        (rem >> 64) as u64 as i64,
        rem as u64 as i64,
        u2 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q2 = s2.quotDw0 as u64;
    rem = (((s2.remDw1 as u64) as u128) << 64) | ((s2.remDw0 as u64) as u128);

    let s1 = divRem_q64r128_192x128x64_v_mg(
        (rem >> 64) as u64 as i64,
        rem as u64 as i64,
        u1 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q1 = s1.quotDw0 as u64;
    rem = (((s1.remDw1 as u64) as u128) << 64) | ((s1.remDw0 as u64) as u128);

    let s0 = divRem_q64r128_192x128x64_v_mg(
        (rem >> 64) as u64 as i64,
        rem as u64 as i64,
        u0 as i64,
        d1 as i64,
        d0 as i64,
        v,
    );
    let q0 = s0.quotDw0 as u64;
    rem = (((s0.remDw1 as u64) as u128) << 64) | ((s0.remDw0 as u64) as u128);

    let remainder = if shift == 0 { rem } else { rem >> shift };
    Quot256Rem128::new(
        q0 as i64,
        q1 as i64,
        q2 as i64,
        qh as i64,
        remainder as u64 as i64,
        (remainder >> 64) as u64 as i64,
    )
}
