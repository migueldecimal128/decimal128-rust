// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Exact integer floor square root over U256, for the D128 squareRoot. It scales the coefficient into a 75-76 digit integer R whose
// exact floor root is 38 digits, then rounds from the exact remainder.

use crate::primitive::u256DivRem128;
use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_LT_HALF, Residue, U128, U256, add_256_256x256,
    bitLen_int_256, isZero_bool_128, mul_256_256x256, mulPow10_256_128, shr1_256_256,
    sub_256_256x256,
};

pub(crate) struct SqrtFloor {
    pub(crate) resultQExp: i64,
    pub(crate) s: U256,
    pub(crate) residue: Residue,
}

pub(crate) fn sqrtFloorScaled(coeff: U128, qExp: i64, digitLen: i64) -> SqrtFloor {
    let mut scale_up = 76 - digitLen;
    if ((scale_up - qExp) & 1) != 0 {
        scale_up -= 1; // keep (scaleUp - qExp) even
    }
    let r = mulPow10_256_128(coeff.dw0(), coeff.dw1(), scale_up);

    let s = isqrtFloor(r); // exact: s^2 <= R < (s+1)^2
    let rem = subU(r, sqrU(s)); // exact remainder, 0 <= rem <= 2s

    // rem==0 -> exact; rem<=s -> below half; else above. A HALF tie is impossible
    // (the half-point root s+1/2 squares to s^2+s+1/4, never an integer rem).
    let residue: Residue = if rem == U256::zero() {
        RESIDUE_EXACT
    } else if rem <= s {
        RESIDUE_LT_HALF
    } else {
        RESIDUE_GT_HALF
    };

    let result_q_exp = (qExp - scale_up) >> 1; // even => exact halving
    SqrtFloor {
        resultQExp: result_q_exp,
        s,
        residue,
    }
}

/// Exact integer floor square root: returns the unique `s` with
/// `s^2 <= R < (s+1)^2`. Integer Newton -- one unconditional step from the seed
/// makes the iterate an overestimate (the integer-Newton invariant
/// `x >= floor(sqrtR)`), then it descends until it stops decreasing. A
/// bidirectional +/-1 pin makes the exact-floor guarantee independent of any
/// seed/rounding edge case.
pub(crate) fn isqrtFloor(r: U256) -> U256 {
    // D-R12: a bitLen-based integer seed avoids the f64 sqrt, so the core stays
    // no_std and dependency-free.
    let b = bitLen_int_256(r.dw0, r.dw1, r.dw2, r.dw3);
    // ~2^(b/2), within a factor of sqrt(2) of sqrt(R) and < 2^127 (fits U128).
    let seed = U256::from_lo(1u128 << ((b / 2) as u32));
    let mut x = if seed < U256::one() {
        U256::one()
    } else {
        seed
    };
    x = shr1U(addU(x, divU(r, x))); // now x >= floor(sqrt(R))
    loop {
        let y = shr1U(addU(x, divU(r, x)));
        if y >= x {
            break;
        }
        x = y;
    }
    while sqrU(x) > r {
        x = subU(x, U256::one());
    }
    while sqrU(addU(x, U256::one())) <= r {
        x = addU(x, U256::one());
    }
    x
}

// MARK: - U256 spellings (keep the iteration readable)

#[inline(always)]
fn sqrU(x: U256) -> U256 {
    mul_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, x.dw0, x.dw1, x.dw2, x.dw3)
}

#[inline(always)]
fn addU(x: U256, y: U256) -> U256 {
    add_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3)
}

#[inline(always)]
fn subU(x: U256, y: U256) -> U256 {
    sub_256_256x256(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0, y.dw1, y.dw2, y.dw3)
}

#[inline(always)]
fn shr1U(x: U256) -> U256 {
    shr1_256_256(x.dw0, x.dw1, x.dw2, x.dw3)
}

/// `R / x` where `x = floor(sqrtR)` is <=38 digits < 2^127 -- it always fits U128, so
/// this takes the 256/128 path instead of general 256/256 Knuth. The seed
/// widens a U128 (hi==0) and every iterate stays ~= sqrtR, so the invariant holds.
#[inline(always)]
fn divU(R: U256, x: U256) -> U256 {
    verify!("", isZero_bool_128(x.dw2, x.dw3));
    let qr = u256DivRem128(R, U128(x.lo()));
    U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3)
}
