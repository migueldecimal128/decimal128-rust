// D38: the 38-digit intermediate engine value. Coefficient as dword limbs (lo
// first), with the signed quantum exponent packed over the sign bit in an i32
// (kept last per Swift/C field order; the JVM ports move it first). Holds the
// type, its accessors, and multiply/square (which route through finalize38).
// d38_format (string rendering) is deferred to the print wave.

use super::d38_finalize::finalize38_256;
use crate::primitive::{
    RESIDUE_EXACT, U128, digitLen_int_128, fromLoHi_128_64x64, isZero_bool_128, mul_256_128x128,
};

#[derive(Clone, Copy)]
pub(crate) struct D38 {
    pub(crate) coeffLo64: i64,
    pub(crate) coeffHi64: i64,
    pub(crate) qExpAndSignBit: i32,
}

impl D38 {
    /// Pack (qExp << 1 | sign) and store the coefficient limbs.
    #[inline(always)]
    pub(crate) const fn from_sign_qexp(
        signFlag: bool,
        qExp: i64,
        coeffLo64: i64,
        coeffHi64: i64,
    ) -> D38 {
        return D38 {
            coeffLo64,
            coeffHi64,
            qExpAndSignBit: ((qExp << 1) | (signFlag as i64)) as i32,
        };
    }

    /// Raw-limb literal constructor with a pre-packed qExpAndSignBit.
    #[inline(always)]
    pub(crate) const fn from_raw(qExpAndSignBit: i32, coeffLo64: i64, coeffHi64: i64) -> D38 {
        return D38 {
            coeffLo64,
            coeffHi64,
            qExpAndSignBit,
        };
    }
}

pub(crate) const D38_ZERO: D38 = D38 {
    coeffLo64: 0,
    coeffHi64: 0,
    qExpAndSignBit: 0,
};

pub(crate) fn d38_multiply(x: D38, y: D38) -> D38 {
    let z_sign = d38_signFlag(x) != d38_signFlag(y);
    let z_exp = d38_qExp(x).wrapping_add(d38_qExp(y));
    let u256 = mul_256_128x128(x.coeffLo64, x.coeffHi64, y.coeffLo64, y.coeffHi64);
    return finalize38_256(z_sign, z_exp, u256, RESIDUE_EXACT);
}

pub(crate) fn d38_qExp(x: D38) -> i64 {
    return (x.qExpAndSignBit >> 1) as i64;
}

pub(crate) fn d38_signBit(x: D38) -> i64 {
    return (x.qExpAndSignBit & 1) as i64;
}

pub(crate) fn d38_signFlag(x: D38) -> bool {
    return d38_signBit(x) != 0;
}

pub(crate) fn d38_isZero(x: D38) -> bool {
    return isZero_bool_128(x.coeffLo64, x.coeffHi64);
}

pub(crate) fn d38_negated(x: D38) -> D38 {
    return D38::from_raw(x.qExpAndSignBit ^ 1, x.coeffLo64, x.coeffHi64);
}

pub(crate) fn d38_digitLen(x: D38) -> i64 {
    return digitLen_int_128(x.coeffLo64, x.coeffHi64);
}

/// The coefficient as a whole 128-bit value (the limb fields are the surface).
#[inline(always)]
pub(crate) fn d38_u128(x: D38) -> U128 {
    return fromLoHi_128_64x64(x.coeffLo64, x.coeffHi64);
}

pub(crate) fn d38_square(x: D38) -> D38 {
    let z_exp = d38_qExp(x).wrapping_add(d38_qExp(x));
    let u256 = mul_256_128x128(x.coeffLo64, x.coeffHi64, x.coeffLo64, x.coeffHi64);
    return finalize38_256(false, z_exp, u256, RESIDUE_EXACT);
}
