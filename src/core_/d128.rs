// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// This file holds the D128 value type, its field accessors, the classification
// predicates, and the finite and non-finite factories.
//
// Layout (UBD.md Section 3.2), two 64-bit limbs:
//   ubdHi64 bits 63..50: qExp (14-bit two's complement, unbiased)
//   ubdHi64 bit  49:     sign
//   ubdHi64 bits 48..0:  coeffHi49 (coefficient bits 112..64)
//   ubdLo64 bits 63..0:  coefficient bits 63..0
// Finite values have qExp in -6176..6111 and coefficient < 10^34.
//
// Non-finite values are coded in qExp values above the finite range:
//   INF:  qExp == 7168         ushr_64_64(ubdHi64, 59) == 14
//   QNAN: qExp in 7680..7683   ushr_64_64(ubdHi64, 58) == 30
//   SNAN: qExp in 7936..7939   ushr_64_64(ubdHi64, 58) == 31
//   any non-finite:            ushr_64_64(ubdHi64, 60) == 7
// ubdHi64 bit 58 is the signaling bit. The sign of INF and NAN is the
// ordinary sign bit (bit 49).
//
// Every non-finite value has NON_FINITE_BIAS (0x1_F000_0000_0000, i.e.
// 0x1F << 44) added to coeffHi49, so its coefficient is >= 0x1F << 108
// (about 1.006e34), which is > 10^34 (coeffHi49 of 10^34 is
// 0x1_ED09_BEAD_87C0). Two consequences:
//   - If a fast-path sum of two coefficients fits in 112 bits, both
//     operands are finite.
//   - No non-finite value has a zero coefficient, so coeff == 0 implies
//     zero.
//
// INF has no payload; its coefficient is exactly 0x1F << 108
// (ubdHi64 = 0x7001_F000_0000_0000 for +INF, 0x7003_F000_0000_0000 for -INF).
//
// NAN payloads of up to 33 digits (< 10^33, so 110 bits; see d128_nan_64x64)
// are split three ways:
//   payload bits 63..0:    ubdLo64
//   payload bits 107..64:  added to NON_FINITE_BIAS in coeffHi49
//   payload bits 109..108: qExp bits 1..0 (ubdHi64 bits 51..50), the payloadQBits
// so a NAN's qExp is 7680 (QNAN) or 7936 (SNAN) plus its payloadQBits.

use crate::primitive::{
    U128, bitLen_int_128, cmp_int_128x128_pow10, digitLen_int_128, digitLen_int_128_withBitLen,
    fromLoHi_128_64x64, isLt_pow10_34_bool_128, isZero_bool_128, ushr_64_64,
};

#[derive(Clone, Copy)]
pub(crate) struct D128 {
    // lo first (D23/D24); the uniform cross-platform field surface.
    pub(crate) ubdLo64: i64,
    pub(crate) ubdHi64: i64,
}

impl D128 {
    #[inline(always)]
    pub(crate) const fn new(ubdLo64: i64, ubdHi64: i64) -> D128 {
        D128 { ubdLo64, ubdHi64 }
    }

    /// From a packed (qExp<<1 | sign) word and a coefficient < 10^34.
    #[inline(always)]
    pub(crate) fn from_qexpsign_coeff(qExpAndSignBit: i64, coeff: U128) -> D128 {
        verify!("", ushr_64_64(qExpAndSignBit, 15) == 0);
        verify!("", isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()));
        D128 {
            ubdLo64: coeff.dw0(),
            ubdHi64: (qExpAndSignBit << 49) | coeff.dw1(),
        }
    }

    /// From sign, quantum exponent, and a coefficient < 10^34.
    #[inline(always)]
    pub(crate) fn from_sign_qexp_coeff(sign: bool, qExp: i64, coeff: U128) -> D128 {
        verify!("", qExp >= -6176 && qExp <= 6111);
        verify!("", isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()));
        let qexp_and_sign = (qExp << 50) | ((sign as i64) << 49);
        D128 {
            ubdLo64: coeff.dw0(),
            ubdHi64: qexp_and_sign | coeff.dw1(),
        }
    }

    /// From a signed integer value (qExp 0).
    #[inline(always)]
    pub(crate) fn from_value(value: i64) -> D128 {
        if value >= 0 {
            D128 {
                ubdLo64: value,
                ubdHi64: 0,
            }
        } else {
            D128 {
                ubdLo64: -value,
                ubdHi64: 1i64 << 49,
            }
        }
    }
}

// MARK: - Field accessors

#[inline(always)]
pub(crate) fn d128_hi49(x: D128) -> i64 {
    x.ubdHi64 & ((1i64 << 49) - 1)
}

#[inline(always)]
pub(crate) fn d128_signBit(x: D128) -> i64 {
    ushr_64_64(x.ubdHi64, 49) & 1
}

pub(crate) fn d128_signFlag(x: D128) -> bool {
    d128_signBit(x) != 0
}

pub(crate) fn d128_signMask(x: D128) -> i64 {
    (x.ubdHi64 << 14) >> 63
}

/// The encoded exponent (quantum) of a finite x.
pub(crate) fn d128_qExp(x: D128) -> i64 {
    x.ubdHi64 >> 50
}

pub(crate) fn d128_qExpAndSignBit(x: D128) -> i64 {
    ushr_64_64(x.ubdHi64, 49)
}

/// The coefficient as a U128.
#[inline(always)]
pub(crate) fn d128_u128(x: D128) -> U128 {
    // The coefficient: ubdLo64 plus the masked coeffHi49 (UBD.md §3.5).
    fromLoHi_128_64x64(x.ubdLo64, d128_hi49(x))
}

// MARK: - Lengths and scientific exponent

pub(crate) fn d128_bitLen(x: D128) -> i64 {
    bitLen_int_128(x.ubdLo64, d128_hi49(x))
}

pub(crate) fn d128_digitLen(x: D128) -> i64 {
    digitLen_int_128(x.ubdLo64, d128_hi49(x))
}

pub(crate) fn d128_sciExp(x: D128) -> i64 {
    let digit_len = d128_digitLen(x);
    d128_qExp(x) + digit_len + ((-digit_len) >> 63)
}

// MARK: - Predicates

pub(crate) fn d128_isSignMinus(x: D128) -> bool {
    d128_signFlag(x)
}

/// Whether `x` is infinite or NaN.
pub(crate) fn d128_isNotFinite(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 60) == 7
}

#[inline(always)]
pub(crate) fn d128_isFinite(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 60) != 7
}

// Whether `x` is zero: a finite value whose coefficient is zero.
pub(crate) fn d128_isZero(x: D128) -> bool {
    ((x.ubdHi64 << 15) | x.ubdLo64) == 0
}

pub(crate) fn d128_isNotZero(x: D128) -> bool {
    ((x.ubdHi64 << 15) | x.ubdLo64) != 0
}

pub(crate) fn d128_isFiniteNonzero(x: D128) -> bool {
    d128_isFinite(x) && !d128_isZero(x)
}

pub(crate) fn d128_isInfinite(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 59) == 14
}

pub(crate) fn d128_isNaN(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 59) == 15
}

pub(crate) fn d128_isNotNaN(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 59) != 15
}

pub(crate) fn d128_isQuietNaN(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 58) == 30
}

pub(crate) fn d128_isSignaling(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 58) == 31
}

pub(crate) fn d128_isNotSignaling(x: D128) -> bool {
    ushr_64_64(x.ubdHi64, 58) != 31
}

pub(crate) fn d128_isSubnormal(x: D128) -> bool {
    d128_isFiniteNonzero(x) && d128_sciExp(x) < -6143
}

pub(crate) fn d128_isNormal(x: D128) -> bool {
    d128_isFiniteNonzero(x) && d128_sciExp(x) >= -6143
}

/// Whether x is a canonical encoding (IEEE 754-2019 Section 3.5.2).
pub(crate) fn d128_isCanonical(_x: D128) -> bool {
    true
}

#[inline(always)]
pub(crate) fn d128_bothFinite(x: D128, y: D128) -> bool {
    d128_isFinite(x) && d128_isFinite(y)
}

// IEEE 754-2019 §5.7.2 class codes (matching Intel bid128_class 0..9).
pub(crate) const CLASS_SIGNALING_NAN: i64 = 0;
pub(crate) const CLASS_QUIET_NAN: i64 = 1;
pub(crate) const CLASS_NEGATIVE_INFINITY: i64 = 2;
pub(crate) const CLASS_NEGATIVE_NORMAL: i64 = 3;
pub(crate) const CLASS_NEGATIVE_SUBNORMAL: i64 = 4;
pub(crate) const CLASS_NEGATIVE_ZERO: i64 = 5;
pub(crate) const CLASS_POSITIVE_ZERO: i64 = 6;
pub(crate) const CLASS_POSITIVE_SUBNORMAL: i64 = 7;
pub(crate) const CLASS_POSITIVE_NORMAL: i64 = 8;
pub(crate) const CLASS_POSITIVE_INFINITY: i64 = 9;

pub(crate) fn d128_ieeeClass(x: D128) -> i64 {
    if d128_isSignaling(x) {
        return CLASS_SIGNALING_NAN;
    }
    if d128_isQuietNaN(x) {
        return CLASS_QUIET_NAN;
    }
    if d128_isInfinite(x) {
        return if d128_isSignMinus(x) {
            CLASS_NEGATIVE_INFINITY
        } else {
            CLASS_POSITIVE_INFINITY
        };
    }
    if d128_isZero(x) {
        return if d128_isSignMinus(x) {
            CLASS_NEGATIVE_ZERO
        } else {
            CLASS_POSITIVE_ZERO
        };
    }
    if d128_isSubnormal(x) {
        return if d128_isSignMinus(x) {
            CLASS_NEGATIVE_SUBNORMAL
        } else {
            CLASS_POSITIVE_SUBNORMAL
        };
    }
    if d128_isSignMinus(x) {
        CLASS_NEGATIVE_NORMAL
    } else {
        CLASS_POSITIVE_NORMAL
    }
}

// MARK: - Non-finite factories

const D128_NON_FINITE_BIAS: i64 = 0x1_F000_0000_0000;
const D128_INF_HI64: i64 = 14i64 << 59;
const D128_NAN_HI64: i64 = 15i64 << 59;

pub(crate) fn d128_infinity(sign: bool) -> D128 {
    let sign_bit = (sign as i64) << 49;
    D128::new(0, D128_INF_HI64 | sign_bit | D128_NON_FINITE_BIAS)
}

pub(crate) fn d128_nan_64x64(
    sign: bool,
    signaling: bool,
    payloadDw0: i64,
    payloadDw1: i64,
) -> D128 {
    let payload110_lo: i64;
    let payload110_hi: i64;
    if cmp_int_128x128_pow10(payloadDw0, payloadDw1, 33) >= 0 {
        payload110_lo = 0;
        payload110_hi = 0;
    } else {
        payload110_lo = payloadDw0;
        payload110_hi = payloadDw1;
    }
    let payload_lo64 = payload110_lo;
    let payload_hi46 = payload110_hi;
    let payload_hi2 = ushr_64_64(payload_hi46, 44);
    let payload_mid44 = payload_hi46 & ((1i64 << 44) - 1);
    let payload_mid44_biased = D128_NON_FINITE_BIAS + payload_mid44;
    verify!("", payload_mid44_biased < (1i64 << 49));
    let sign_bit = (sign as i64) << 49;
    let payload_qbits = payload_hi2 << 50;
    let snan_bit = (signaling as i64) << 58;
    let ubd_hi = D128_NAN_HI64 | snan_bit | payload_qbits | sign_bit | payload_mid44_biased;
    D128::new(payload_lo64, ubd_hi)
}

// Canonical +0 (sign 0, qExp 0, coeff 0): every field zero, by the
// `from_sign_qexp_coeff` encoding. Backs the wrapper's `Decimal128::ZERO`.
pub(crate) const D128_ZERO: D128 = D128 {
    ubdLo64: 0,
    ubdHi64: 0,
};

// Payload-0 NaN/Infinity constants, as direct field literals (fold to static
// data, no lazy guard).
pub(crate) const D128_QNAN0: D128 = D128 {
    ubdLo64: 0,
    ubdHi64: D128_NAN_HI64 | D128_NON_FINITE_BIAS,
};
pub(crate) const D128_SNAN0: D128 = D128 {
    ubdLo64: 0,
    ubdHi64: D128_NAN_HI64 | (1i64 << 58) | D128_NON_FINITE_BIAS,
};
pub(crate) const D128_POS_INFINITY: D128 = D128 {
    ubdLo64: 0,
    ubdHi64: D128_INF_HI64 | D128_NON_FINITE_BIAS,
};
pub(crate) const D128_NEG_INFINITY: D128 = D128 {
    ubdLo64: 0,
    ubdHi64: D128_INF_HI64 | (1i64 << 49) | D128_NON_FINITE_BIAS,
};

pub(crate) fn d128_nanPayload(x: D128) -> U128 {
    if !d128_isNaN(x) {
        return U128(0);
    }
    let ubd_hi = x.ubdHi64;
    let payload_mid44_biased = ubd_hi & ((1i64 << 49) - 1);
    verify!("", payload_mid44_biased >= D128_NON_FINITE_BIAS);
    let payload_mid44 = payload_mid44_biased - D128_NON_FINITE_BIAS;
    let payload_hi2 = ushr_64_64(ubd_hi, 50) & 0x03;
    let payload_hi46 = (payload_hi2 << 44) | payload_mid44;
    fromLoHi_128_64x64(x.ubdLo64, payload_hi46)
}

pub(crate) fn d128_quieted(x: D128) -> D128 {
    verify!("", d128_isNaN(x));
    D128::new(x.ubdLo64, x.ubdHi64 & !(1i64 << 58))
}

// MARK: - Finite factories

pub(crate) fn d128_zero(sign: bool, qExp: i64) -> D128 {
    let q_clamped = qExp.clamp(-6176, 6111);
    D128::from_sign_qexp_coeff(sign, q_clamped, U128(0))
}

pub(crate) fn decimalFNZ_128(sign: bool, qExp: i64, coeff: U128) -> D128 {
    verify!("", qExp >= -6176 && qExp <= 6111);
    verify!("", coeff.0 != 0);
    D128::from_sign_qexp_coeff(sign, qExp, coeff)
}

// Limb-native FNZ: pack the D128 straight from the coefficient dwords, without
// building a U128.
pub(crate) fn decimalFNZ_64x64(sign: bool, qExp: i64, dw0: i64, dw1: i64) -> D128 {
    verify!("", qExp >= -6176 && qExp <= 6111);
    verify!("", !isZero_bool_128(dw0, dw1));
    verify!("", isLt_pow10_34_bool_128(dw0, dw1));
    let qexp_and_sign = (qExp << 50) | ((sign as i64) << 49);
    D128::new(dw0, qexp_and_sign | dw1)
}

#[inline(always)]
pub(crate) fn d128_bitwiseEQ(x: D128, y: D128) -> bool {
    (x.ubdLo64 == y.ubdLo64) && (x.ubdHi64 == y.ubdHi64)
}

#[inline(always)]
pub(crate) const fn d128_fromInt64(n: i64) -> D128 {
    let mask = n >> 63;
    let abs = (n ^ mask).wrapping_sub(mask);
    let sign_bit = mask & (1i64 << 49);
    D128::new(abs, sign_bit)
}

#[inline(always)]
pub(crate) fn d128_fromUInt64(u: u64) -> D128 {
    D128::new(u as i64, 0)
}
