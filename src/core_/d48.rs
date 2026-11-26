// D48 -- the 48-digit internal extended-precision domain: round-half-even, no flags, no
// rounding modes, finite only, no -0, unbounded exponent; 48 digits, with 96-digit
// (U320) exact intermediates. The coefficient is three dword limbs (lo first, D23;
// < 10^48 < 2^160); qExpAndSignBit packs the signed quantum exponent over the sign
// bit. This file holds the type, its accessors, and multiply/square (which route
// through d48_finalize_320).

use super::d48_finalize::d48_finalize_320;
use crate::primitive::{RESIDUE_EXACT, U192, U320, digitLen_320, mul_320_192x192};

#[derive(Clone, Copy, Debug)]
pub(crate) struct D48 {
    // Coefficient as three dword limbs (lo first, D23; < 10^48 < 2^160);
    // qExpAndSignBit packs the signed quantum exponent over the sign bit and
    // comes last (Swift/C field order). The field list is the uniform
    // cross-platform surface; constructors are platform-local.
    pub(crate) coeffDw0: i64,
    pub(crate) coeffDw1: i64,
    pub(crate) coeffDw2: i64,
    pub(crate) qExpAndSignBit: i32,
}

impl D48 {
    /// Explicit sign + qExp + coefficient dword limbs (lo first).
    #[inline(always)]
    pub(crate) const fn from_sign_qexp(
        signFlag: bool,
        qExp: i64,
        coeffDw0: i64,
        coeffDw1: i64,
        coeffDw2: i64,
    ) -> D48 {
        D48 {
            coeffDw0,
            coeffDw1,
            coeffDw2,
            qExpAndSignBit: ((qExp << 1) | (signFlag as i64)) as i32,
        }
    }

    /// Raw-limb literal constructor with a pre-packed qExpAndSignBit, so D48
    /// constants are plain static data.
    #[inline(always)]
    pub(crate) const fn from_raw(
        qExpAndSignBit: i32,
        coeffDw0: i64,
        coeffDw1: i64,
        coeffDw2: i64,
    ) -> D48 {
        D48 {
            coeffDw0,
            coeffDw1,
            coeffDw2,
            qExpAndSignBit,
        }
    }
}

pub(crate) const D48_DIGITS: i64 = 48;

pub(crate) const D48_ZERO: D48 = D48::from_raw(0, 0, 0, 0);

/// From an explicit sign, qExp, and a coefficient below 10^48 (the value is
/// < 2^160, held as a U192).
#[inline(always)]
pub(crate) fn d48_fromSignQExp_160(sign: bool, qExp: i64, coeff: U192) -> D48 {
    D48::from_sign_qexp(sign, qExp, coeff.dw0, coeff.dw1, coeff.dw2)
}

/// From an explicit sign, qExp, and raw coefficient dwords (lo first).
#[inline(always)]
pub(crate) fn d48_fromSignQExp_64x64x64(
    sign: bool,
    qExp: i64,
    dw0: i64,
    dw1: i64,
    dw2: i64,
) -> D48 {
    D48::from_sign_qexp(sign, qExp, dw0, dw1, dw2)
}

/// From a packed qExpAndSignBit field and a coefficient below 10^48.
#[inline(always)]
pub(crate) fn d48_fromQExpAndSignBit_160(qExpAndSignBit: i32, coeff: U192) -> D48 {
    D48::from_raw(qExpAndSignBit, coeff.dw0, coeff.dw1, coeff.dw2)
}

/// From a packed qExpAndSignBit field and raw coefficient dwords (lo first).
#[inline(always)]
pub(crate) fn d48_fromQExpAndSignBit_64x64x64(
    qExpAndSignBit: i32,
    dw0: i64,
    dw1: i64,
    dw2: i64,
) -> D48 {
    D48::from_raw(qExpAndSignBit, dw0, dw1, dw2)
}

#[inline(always)]
pub(crate) fn d48_qExp(x: D48) -> i64 {
    (x.qExpAndSignBit >> 1) as i64
}

#[inline(always)]
pub(crate) fn d48_signBit(x: D48) -> i64 {
    (x.qExpAndSignBit & 1) as i64
}

#[inline(always)]
pub(crate) fn d48_signFlag(x: D48) -> bool {
    d48_signBit(x) != 0
}

#[inline(always)]
pub(crate) fn d48_isZero(x: D48) -> bool {
    (x.coeffDw0 | x.coeffDw1 | x.coeffDw2) == 0
}

#[inline(always)]
pub(crate) fn d48_negated(x: D48) -> D48 {
    D48::from_raw(x.qExpAndSignBit ^ 1, x.coeffDw0, x.coeffDw1, x.coeffDw2)
}

/// The coefficient as a U192 / U320 value.
#[inline(always)]
pub(crate) fn d48_u160(x: D48) -> U192 {
    U192::new(x.coeffDw0, x.coeffDw1, x.coeffDw2)
}

#[inline(always)]
pub(crate) fn d48_u320(x: D48) -> U320 {
    U320::from_u192(d48_u160(x))
}

#[inline(always)]
pub(crate) fn d48_digitLen(x: D48) -> i64 {
    digitLen_320(d48_u320(x))
}

#[inline(always)]
pub(crate) fn d48_sciExp(x: D48) -> i64 {
    d48_qExp(x) + d48_digitLen(x) - 1
}

pub(crate) fn d48_multiply(x: D48, y: D48) -> D48 {
    let z_sign = d48_signFlag(x) != d48_signFlag(y);
    let z_exp = d48_qExp(x).wrapping_add(d48_qExp(y));
    let p = mul_320_192x192(d48_u160(x), d48_u160(y));
    d48_finalize_320(z_sign, z_exp, p, RESIDUE_EXACT)
}

pub(crate) fn d48_square(x: D48) -> D48 {
    let z_exp = d48_qExp(x).wrapping_add(d48_qExp(x));
    let p = mul_320_192x192(d48_u160(x), d48_u160(x));
    d48_finalize_320(false, z_exp, p, RESIDUE_EXACT)
}

/// n as a D48 (exact, qExp 0); |n| is taken as unsigned, so the minimum is
/// safe.
pub(crate) fn d48_fromInt32(n: i64) -> D48 {
    let mag = n.unsigned_abs(); // |n|, i64::MIN safe
    D48::from_sign_qexp(n < 0, 0, mag as i64, 0, 0)
}
