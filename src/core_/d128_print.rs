// decimal128 to-string formatting. `d128_format` is the boundary entry. Its style codes
// are the canonical package-boundary values, consistent with the Int-only Core
// boundary: FORMAT_AUTO, the GDAS to-scientific form (plain when the exponent is <= 0
// and the adjusted exponent is >= -6, scientific otherwise); FORMAT_EXPONENTIAL;
// FORMAT_ENGINEERING; and FORMAT_COEFFICIENT_QEXP, the raw coefficient and qExp.
//
// In Rust: string-producing, so the module is gated on std. Renders into a fixed
// AsciiBuffer via the integer-print helpers.

use super::d128::{
    D128, d128_isFIN, d128_isINF, d128_isNotSNAN, d128_nanPayload, d128_qExp, d128_signBit,
    d128_signFlag, d128_u128,
};
use super::d128_constants::{
    ascii_E, ascii_N, ascii_a, ascii_dot, ascii_minus, ascii_plus, ascii_s,
};
use super::integer_parse_print::{
    ASCII_BCE, AsciiBuffer, renderTailDigitsBeforeIndex, u64ToASCII, u128ToASCII, uIntToASCII,
};
use crate::primitive::{U128, cmp_int_128x128, digitLen_int_32, digitLen_int_128, isZero_bool_128};

pub(crate) const FORMAT_AUTO: i64 = 0;
pub(crate) const FORMAT_EXPONENTIAL: i64 = 1;
pub(crate) const FORMAT_ENGINEERING: i64 = 2;
pub(crate) const FORMAT_COEFFICIENT_QEXP: i64 = 3;

const MIN_PLAIN_EXPONENT: i64 = -6;

const SPECIAL_VALUE_STRINGS: [&str; 6] = ["Infinity", "-Infinity", "NaN", "-NaN", "sNaN", "-sNaN"];

const SMALL_INTEGER_STRINGS: [&str; 32] = [
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "-0",
    "-1", "-2", "-3", "-4", "-5", "-6", "-7", "-8", "-9", "-10", "-11", "-12", "-13", "-14", "-15",
];
const SMALL_INTEGER_MAXX_POW2: i64 = 4;
const SMALL_INTEGER_MAXX: i64 = 1 << SMALL_INTEGER_MAXX_POW2;
const SMALL_INTEGER_BCE: i64 = (1 << (SMALL_INTEGER_MAXX_POW2 + 1)) - 1;

#[inline(always)]
fn at(i: i64) -> usize {
    (i & ASCII_BCE) as usize
}

fn ascii_to_string(ascii: &AsciiBuffer, length: i64) -> String {
    core::str::from_utf8(&ascii[..length as usize])
        .unwrap_or("")
        .to_string()
}

/// Renders `x` as text in `formatStyle`, one of the `FORMAT_*` styles.
pub(crate) fn d128_format(x: D128, formatStyle: i64) -> String {
    d128ToString(x, formatStyle)
}

#[inline(never)]
fn d128ToString(x: D128, formatStyle: i64) -> String {
    let mut ascii: AsciiBuffer = [0; 64];
    // a minus sign is always written; routines overwrite it for non-negatives.
    ascii[0] = ascii_minus;
    if d128_isFIN(x) {
        toFiniteString(
            d128_signFlag(x),
            d128_qExp(x),
            d128_u128(x),
            formatStyle,
            &mut ascii,
        )
    } else {
        toNonFiniteString(x, &mut ascii)
    }
}

fn toNonFiniteString(x: D128, ascii: &mut AsciiBuffer) -> String {
    let sign_bit = d128_signBit(x);
    if d128_isINF(x) {
        return SPECIAL_VALUE_STRINGS[sign_bit as usize].to_string();
    }
    let snan_bit: i64 = if d128_isNotSNAN(x) { 0 } else { 1 };
    let nan_index = 2 + (snan_bit << 1);
    let nan_str = SPECIAL_VALUE_STRINGS[(nan_index + sign_bit) as usize];
    let nan_payload = d128_nanPayload(x);
    if isZero_bool_128(nan_payload.dw0(), nan_payload.dw1()) {
        return nan_str.to_string();
    }

    let nan_pref_len = if snan_bit == 1 { 4 } else { 3 };
    let pref_len = sign_bit + nan_pref_len;
    let digit_len = digitLen_int_128(nan_payload.dw0(), nan_payload.dw1());
    let total_len = pref_len + digit_len;

    if sign_bit == 1 {
        ascii[0] = ascii_minus;
    }
    let mut i = sign_bit;
    if snan_bit == 1 {
        ascii[at(i)] = ascii_s;
        i += 1;
    }
    ascii[at(i)] = ascii_N;
    i += 1;
    ascii[at(i)] = ascii_a;
    i += 1;
    ascii[at(i)] = ascii_N;
    i += 1;

    u128ToASCII(digit_len, nan_payload, ascii, i);
    ascii_to_string(ascii, total_len)
}

pub(crate) fn toFiniteString(
    sign: bool,
    qExp: i64,
    u128: U128,
    formatStyle: i64,
    ascii: &mut AsciiBuffer,
) -> String {
    let digit_len = digitLen_int_128(u128.dw0(), u128.dw1());
    let e_exp = qExp + if digit_len == 0 { 0 } else { digit_len - 1 };
    if formatStyle == FORMAT_COEFFICIENT_QEXP {
        return toCoefficientQExpString(sign, qExp, u128, digit_len, ascii);
    }
    if formatStyle != FORMAT_EXPONENTIAL {
        if qExp == 0 {
            return toIntegerString(sign, u128, ascii);
        }
        if qExp < 0 && e_exp >= MIN_PLAIN_EXPONENT {
            return toDecimalPointString(sign, qExp, u128, digit_len, ascii);
        }
        if formatStyle == FORMAT_ENGINEERING {
            return toEngineeringString(sign, e_exp, u128, digit_len, ascii);
        }
    }
    toExponentialString(sign, e_exp, u128, digit_len, ascii)
}

fn toIntegerString(sign: bool, u128: U128, ascii: &mut AsciiBuffer) -> String {
    let sign_bit: i64 = sign as i64;
    if cmp_int_128x128(u128.dw0(), u128.dw1(), SMALL_INTEGER_MAXX, 0) < 0 {
        let raw = (sign_bit << SMALL_INTEGER_MAXX_POW2).wrapping_add(u128.dw0());
        let i = (raw & SMALL_INTEGER_BCE) as usize;
        return SMALL_INTEGER_STRINGS[i].to_string();
    }
    let digit_len = digitLen_int_128(u128.dw0(), u128.dw1());
    let sign_len = sign_bit;
    if sign {
        ascii[0] = ascii_minus;
    }
    u128ToASCII(digit_len, u128, ascii, sign_len);
    let total_len = sign_len + digit_len;
    ascii_to_string(ascii, total_len)
}

fn toDecimalPointString(
    sign: bool,
    qExp: i64,
    u128: U128,
    digitLen: i64,
    ascii: &mut AsciiBuffer,
) -> String {
    let digits_right_of_decimal = -qExp;
    let leading_zero_count = (1 + digits_right_of_decimal - digitLen).max(0);
    let sign_len = sign as i64;
    let decimal_point_len = 1;
    let total_len = sign_len + leading_zero_count + decimal_point_len + digitLen;
    if sign {
        ascii[0] = ascii_minus;
    }

    if leading_zero_count > 0 {
        ascii[at(sign_len)] = b'0';
        ascii[at(sign_len + 1)] = ascii_dot;
        let mut idx = sign_len + 2;
        while idx < (sign_len + leading_zero_count + 1) {
            ascii[at(idx)] = b'0';
            idx += 1;
        }
        u128ToASCII(digitLen, u128, ascii, sign_len + leading_zero_count + 1);
        return ascii_to_string(ascii, total_len);
    }

    // leading_zero_count == 0
    u128ToASCII(digitLen, u128, ascii, sign_len);
    let i_dot = total_len - digits_right_of_decimal - 1;
    let mut i = total_len - 1;
    while i > i_dot {
        ascii[at(i)] = ascii[at(i - 1)];
        i -= 1;
    }
    ascii[at(i_dot)] = ascii_dot;
    ascii_to_string(ascii, total_len)
}

fn toExponentialString(
    sign: bool,
    eExp: i64,
    u128: U128,
    digitLen: i64,
    ascii: &mut AsciiBuffer,
) -> String {
    let e_exp_mask = eExp >> 31;
    let e_exp_abs = (eExp ^ e_exp_mask).wrapping_sub(e_exp_mask);
    let sign_len = sign as i64;
    let decimal_point_len = if digitLen > 1 { 1 } else { 0 };
    let printed_digit_len = digitLen.max(1);
    let exp_e_len = 1;
    let exp_sign_len = 1;
    let exp_sign_byte = if eExp < 0 { ascii_minus } else { ascii_plus };
    let exp_digit_len = digitLen_int_32(e_exp_abs).max(1);
    let total_len =
        sign_len + decimal_point_len + printed_digit_len + exp_e_len + exp_sign_len + exp_digit_len;
    if sign {
        ascii[0] = ascii_minus;
    }
    u128ToASCII(printed_digit_len, u128, ascii, sign_len + decimal_point_len);
    if decimal_point_len > 0 {
        ascii[at(sign_len)] = ascii[at(sign_len + 1)];
        ascii[at(sign_len + 1)] = ascii_dot;
    }
    let i_e = sign_len + decimal_point_len + printed_digit_len;
    ascii[at(i_e)] = ascii_E;
    ascii[at(i_e + 1)] = exp_sign_byte;
    renderTailDigitsBeforeIndex(exp_digit_len, e_exp_abs, ascii, total_len);
    ascii_to_string(ascii, total_len)
}

fn toEngineeringString(
    sign: bool,
    eExp: i64,
    u128: U128,
    digitLen: i64,
    ascii: &mut AsciiBuffer,
) -> String {
    let sign_len = sign as i64;

    let is_zero = digitLen == 0;
    let mut zer_exp_adjustment = 0;
    let mut fnz_exp_adjustment = 0;
    if is_zero {
        zer_exp_adjustment = (3 - eExp.rem_euclid(3)) % 3;
    } else {
        fnz_exp_adjustment = (if eExp >= 0 { eExp } else { (eExp % 3) + 3 }) % 3;
    }
    let adjusted_exp = eExp + zer_exp_adjustment - fnz_exp_adjustment;

    let adjusted_exp_mask = adjusted_exp >> 63;
    let adjusted_exp_abs = (adjusted_exp ^ adjusted_exp_mask).wrapping_sub(adjusted_exp_mask);
    let exp_sign = if adjusted_exp < 0 {
        ascii_minus
    } else {
        ascii_plus
    };
    let exp_sign_len = 1;
    let exp_digit_len = digitLen_int_32(adjusted_exp_abs).max(1);
    let i: i64 = if is_zero {
        sign_len
            + 1
            + (if zer_exp_adjustment == 0 {
                0
            } else {
                1 + zer_exp_adjustment
            })
    } else {
        let left_of_radix_point_count = 1 + fnz_exp_adjustment;
        let decimal_point_len = (digitLen > left_of_radix_point_count) as i64;
        let exp_align_zero_count = (1 + fnz_exp_adjustment - digitLen).clamp(0, 2);
        sign_len + decimal_point_len + digitLen + exp_align_zero_count
    };

    let total_len = i
        + (if adjusted_exp == 0 {
            0
        } else {
            1 + exp_sign_len + exp_digit_len
        });

    if sign {
        ascii[at(0)] = ascii_minus;
    }
    if is_zero {
        ascii[at(sign_len)] = b'0';
        if zer_exp_adjustment > 0 {
            ascii[at(sign_len + 1)] = ascii_dot;
            ascii[at(sign_len + 2)] = b'0';
            if zer_exp_adjustment > 1 {
                ascii[at(sign_len + 3)] = b'0';
            }
        }
    } else {
        let left_of_radix_point_count = 1 + fnz_exp_adjustment;
        let decimal_point_len = (digitLen > left_of_radix_point_count) as i64;
        let exp_align_zero_count = (1 + fnz_exp_adjustment - digitLen).clamp(0, 2);

        u128ToASCII(digitLen, u128, ascii, sign_len + decimal_point_len);

        if exp_align_zero_count >= 1 {
            let start_zero_idx = sign_len + decimal_point_len + digitLen;
            if exp_align_zero_count > 1 {
                ascii[at(start_zero_idx)] = b'0';
                ascii[at(start_zero_idx + 1)] = b'0';
            } else {
                ascii[at(start_zero_idx)] = b'0';
            }
        } else if digitLen > left_of_radix_point_count {
            let mut j = 0;
            while j < left_of_radix_point_count {
                ascii[at(sign_len + j)] = ascii[at(sign_len + j + 1)];
                j += 1;
            }
            ascii[at(sign_len + left_of_radix_point_count)] = ascii_dot;
        }
    }

    if adjusted_exp != 0 {
        ascii[at(i)] = ascii_E;
        ascii[at(i + 1)] = exp_sign;
        uIntToASCII(exp_digit_len, adjusted_exp_abs, ascii, i + 1 + exp_sign_len);
    }
    ascii_to_string(ascii, total_len)
}

fn toCoefficientQExpString(
    sign: bool,
    qExp: i64,
    u128: U128,
    digitLen: i64,
    ascii: &mut AsciiBuffer,
) -> String {
    let sign_len = sign as i64;
    let q_exp_abs = qExp.abs();
    let printed_digit_len = digitLen.max(1);
    let exp_e_len = 1;
    let exp_sign_len = 1;
    let exp_sign_byte = if qExp < 0 { ascii_minus } else { ascii_plus };
    let exp_digit_len = digitLen_int_32(q_exp_abs).max(1);
    let total_len = sign_len + printed_digit_len + exp_e_len + exp_sign_len + exp_digit_len;
    if sign {
        ascii[0] = ascii_minus;
    }
    let mut i = sign_len;
    u128ToASCII(printed_digit_len, u128, ascii, sign_len);
    i += printed_digit_len;
    ascii[at(i)] = ascii_E;
    i += 1;
    ascii[at(i)] = exp_sign_byte;
    i += exp_sign_len;
    u64ToASCII(exp_digit_len, q_exp_abs, ascii, i);
    verify!("", i + exp_digit_len == total_len);
    ascii_to_string(ascii, total_len)
}
