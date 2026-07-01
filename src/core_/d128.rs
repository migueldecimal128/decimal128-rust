// The D128 value (UBD.md §3.2): two i64 limbs `ubdLo64`/`ubdHi64` packing a
// 49-bit-high coefficient, 14-bit qExp, and sign. Non-finites are coded in
// special qExp ranges with coefficient >= 10^34. This file holds the value
// type, its field accessors, the classification predicates, and the
// finite/non-finite factories.
//
// Layout (per the Swift reference): top 14 bits qExp, next 1 bit sign, next 49
// bits coefficient-high; INF/QNAN/SNAN live in reserved high qExp codes.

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
    pub(crate) fn new(ubdLo64: i64, ubdHi64: i64) -> D128 {
        return D128 { ubdLo64, ubdHi64 };
    }

    /// From a packed (qExp<<1 | sign) word and a coefficient < 10^34.
    #[inline(always)]
    pub(crate) fn from_qexpsign_coeff(qExpAndSignBit: i64, coeff: U128) -> D128 {
        verify!("", ushr_64_64(qExpAndSignBit, 15) == 0);
        verify!("", isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()));
        return D128 {
            ubdLo64: coeff.dw0(),
            ubdHi64: (qExpAndSignBit << 49) | coeff.dw1(),
        };
    }

    /// From sign, quantum exponent, and a coefficient < 10^34.
    #[inline(always)]
    pub(crate) fn from_sign_qexp_coeff(sign: bool, qExp: i64, coeff: U128) -> D128 {
        verify!("", qExp >= -6176 && qExp <= 6111);
        verify!("", isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()));
        let qexp_and_sign = (qExp << 50) | ((sign as i64) << 49);
        return D128 {
            ubdLo64: coeff.dw0(),
            ubdHi64: qexp_and_sign | coeff.dw1(),
        };
    }

    /// From a signed integer value (qExp 0).
    #[inline(always)]
    pub(crate) fn from_value(value: i64) -> D128 {
        return if (value >= 0) {
            D128 {
                ubdLo64: value,
                ubdHi64: 0,
            }
        } else {
            D128 {
                ubdLo64: -value,
                ubdHi64: 1i64 << 49,
            }
        };
    }
}

// MARK: - Field accessors

#[inline(always)]
pub(crate) fn d128_hi49(x: D128) -> i64 {
    return x.ubdHi64 & ((1i64 << 49) - 1);
}

#[inline(always)]
pub(crate) fn d128_signBit(x: D128) -> i64 {
    return ushr_64_64(x.ubdHi64, 49) & 1;
}

pub(crate) fn d128_signFlag(x: D128) -> bool {
    return d128_signBit(x) != 0;
}

pub(crate) fn d128_signMask(x: D128) -> i64 {
    return (x.ubdHi64 << 14) >> 63;
}

pub(crate) fn d128_qExp(x: D128) -> i64 {
    return x.ubdHi64 >> 50;
}

pub(crate) fn d128_qExpAndSignBit(x: D128) -> i64 {
    return ushr_64_64(x.ubdHi64, 49);
}

#[inline(always)]
pub(crate) fn d128_u128(x: D128) -> U128 {
    // The coefficient: ubdLo64 plus the masked coeffHi49 (UBD.md §3.5).
    return fromLoHi_128_64x64(x.ubdLo64, d128_hi49(x));
}

// MARK: - Lengths and scientific exponent

pub(crate) fn d128_bitLen(x: D128) -> i64 {
    return bitLen_int_128(x.ubdLo64, d128_hi49(x));
}

pub(crate) fn d128_digitLen(x: D128) -> i64 {
    return digitLen_int_128(x.ubdLo64, d128_hi49(x));
}

// The passed digitLen is recomputed internally (mirrors the Swift overload).
pub(crate) fn d128_sciExp_withDigitLen(x: D128, _digitLen: i64) -> i64 {
    let bit_len = bitLen_int_128(x.ubdLo64, d128_hi49(x));
    let digit_len = digitLen_int_128_withBitLen(x.ubdLo64, d128_hi49(x), bit_len);
    return d128_qExp(x) + digit_len + ((-bit_len) >> 63);
}

pub(crate) fn d128_sciExp(x: D128) -> i64 {
    let digit_len = d128_digitLen(x);
    return d128_qExp(x) + digit_len + ((-digit_len) >> 63);
}

// MARK: - Predicates

pub(crate) fn d128_isNegative(x: D128) -> bool {
    return d128_signFlag(x);
}

pub(crate) fn d128_isNonFinite(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 60) == 7;
}

pub(crate) fn d128_isFinite(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 60) != 7;
}

#[inline(always)]
pub(crate) fn d128_isFIN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 60) != 7;
}

// All non-finite values have non-zero coefficient, so only zero-cohort
// members can have a zero significand.
pub(crate) fn d128_isZER(x: D128) -> bool {
    return ((x.ubdHi64 << 15) | x.ubdLo64) == 0;
}

pub(crate) fn d128_isNotZER(x: D128) -> bool {
    return ((x.ubdHi64 << 15) | x.ubdLo64) != 0;
}

pub(crate) fn d128_isFNZ(x: D128) -> bool {
    return d128_isFinite(x) && !d128_isZER(x);
}

pub(crate) fn d128_isINF(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 59) == 14;
}

pub(crate) fn d128_isNAN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 59) == 15;
}

pub(crate) fn d128_isNotNAN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 59) != 15;
}

pub(crate) fn d128_isQNAN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 58) == 30;
}

pub(crate) fn d128_isSNAN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 58) == 31;
}

pub(crate) fn d128_isNotSNAN(x: D128) -> bool {
    return ushr_64_64(x.ubdHi64, 58) != 31;
}

pub(crate) fn d128_isSubnormal(x: D128) -> bool {
    return d128_isFNZ(x) && d128_sciExp_withDigitLen(x, d128_digitLen(x)) < -6143;
}

pub(crate) fn d128_isNormal(x: D128) -> bool {
    return d128_isFNZ(x) && d128_sciExp_withDigitLen(x, d128_digitLen(x)) >= -6143;
}

pub(crate) fn d128_isCanonical(_x: D128) -> bool {
    return true;
}

#[inline(always)]
pub(crate) fn bothFinite(x: D128, y: D128) -> bool {
    return d128_isFIN(x) && d128_isFIN(y);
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
    if (d128_isSNAN(x)) {
        return CLASS_SIGNALING_NAN;
    }
    if (d128_isQNAN(x)) {
        return CLASS_QUIET_NAN;
    }
    if (d128_isINF(x)) {
        return if (d128_isNegative(x)) {
            CLASS_NEGATIVE_INFINITY
        } else {
            CLASS_POSITIVE_INFINITY
        };
    }
    if (d128_isZER(x)) {
        return if (d128_isNegative(x)) {
            CLASS_NEGATIVE_ZERO
        } else {
            CLASS_POSITIVE_ZERO
        };
    }
    if (d128_isSubnormal(x)) {
        return if (d128_isNegative(x)) {
            CLASS_NEGATIVE_SUBNORMAL
        } else {
            CLASS_POSITIVE_SUBNORMAL
        };
    }
    return if (d128_isNegative(x)) {
        CLASS_NEGATIVE_NORMAL
    } else {
        CLASS_POSITIVE_NORMAL
    };
}

// MARK: - Non-finite factories

const D128_NON_FINITE_BIAS: i64 = 0x1_F000_0000_0000;
const D128_INF_HI64: i64 = 14i64 << 59;
const D128_NAN_HI64: i64 = 15i64 << 59;

pub(crate) fn d128_infinity(sign: bool) -> D128 {
    let sign_bit = (sign as i64) << 49;
    return D128::new(0, D128_INF_HI64 | sign_bit | D128_NON_FINITE_BIAS);
}

pub(crate) fn d128_nan_64x64(
    sign: bool,
    signaling: bool,
    payloadDw0: i64,
    payloadDw1: i64,
) -> D128 {
    let payload110_lo: i64;
    let payload110_hi: i64;
    if (cmp_int_128x128_pow10(payloadDw0, payloadDw1, 33) >= 0) {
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
    return D128::new(payload_lo64, ubd_hi);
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
    if (!d128_isNAN(x)) {
        return U128(0);
    }
    let ubd_hi = x.ubdHi64;
    let payload_mid44_biased = ubd_hi & ((1i64 << 49) - 1);
    verify!("", payload_mid44_biased >= D128_NON_FINITE_BIAS);
    let payload_mid44 = payload_mid44_biased - D128_NON_FINITE_BIAS;
    let payload_hi2 = ushr_64_64(ubd_hi, 50) & 0x03;
    let payload_hi46 = (payload_hi2 << 44) | payload_mid44;
    return fromLoHi_128_64x64(x.ubdLo64, payload_hi46);
}

pub(crate) fn d128_quieted(x: D128) -> D128 {
    verify!("", d128_isNAN(x));
    return D128::new(x.ubdLo64, x.ubdHi64 & !(1i64 << 58));
}

// MARK: - Finite factories

pub(crate) fn d128_zero(sign: bool, qExp: i64) -> D128 {
    let q_clamped = qExp.clamp(-6176, 6111);
    return D128::from_sign_qexp_coeff(sign, q_clamped, U128(0));
}

pub(crate) fn decimalFNZ_128(sign: bool, qExp: i64, coeff: U128) -> D128 {
    verify!("", qExp >= -6176 && qExp <= 6111);
    verify!("", coeff.0 != 0);
    return D128::from_sign_qexp_coeff(sign, qExp, coeff);
}

// Limb-native FNZ: pack straight from coefficient dwords, no U128 build.
pub(crate) fn decimalFNZ_64x64(sign: bool, qExp: i64, dw0: i64, dw1: i64) -> D128 {
    verify!("", qExp >= -6176 && qExp <= 6111);
    verify!("", !isZero_bool_128(dw0, dw1));
    verify!("", isLt_pow10_34_bool_128(dw0, dw1));
    let qexp_and_sign = (qExp << 50) | ((sign as i64) << 49);
    return D128::new(dw0, qexp_and_sign | dw1);
}

#[inline(always)]
pub(crate) fn d128_bitwiseEQ(x: D128, y: D128) -> bool {
    return (x.ubdLo64 == y.ubdLo64) && (x.ubdHi64 == y.ubdHi64);
}

#[inline(always)]
pub(crate) fn d128_fromInt(n: i64) -> D128 {
    let mask = n >> 63;
    let abs = (n ^ mask).wrapping_sub(mask);
    let sign_bit = mask & (1i64 << 49);
    return D128::new(abs, sign_bit);
}

#[inline(always)]
pub(crate) fn d128_fromUInt(u: u64) -> D128 {
    return D128::new(u as i64, 0);
}
