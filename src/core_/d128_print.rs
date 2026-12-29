// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// decimal128 to-string formatting. `d128_format` is the boundary entry. Its style codes
// are the canonical package-boundary values, consistent with the Int-only Core
// boundary: FORMAT_AUTO, the GDAS to-scientific form (plain when the exponent is <= 0
// and the adjusted exponent is >= -6, scientific otherwise); FORMAT_EXPONENTIAL;
// FORMAT_ENGINEERING; FORMAT_COEFFICIENT_QEXP, the raw coefficient and qExp; and
// FORMAT_INTEL_LIBBID, the text of Intel libbid's bid128_to_string.
//
// `d128_formatInto` is the caller-buffer entry: it writes the same text as ASCII into a
// 64-byte buffer and returns its length, on every path, with no allocation. `d128_format`
// renders through it into a local buffer and builds the String once. Every renderer
// below writes into an AsciiBuffer and returns the text length.
//
// In Rust: the module is gated on std (the String entry needs alloc).

use super::ascii_4_digits::{ascii4Digits, storeFour64};
use super::d128::{
    D128, d128_isFinite, d128_isInfinite, d128_isNotSignaling, d128_nanPayload, d128_qExp,
    d128_qExpAndSignBit, d128_signBit, d128_signFlag, d128_u128,
};
use super::d128_constants::{
    ascii_E, ascii_N, ascii_a, ascii_dot, ascii_minus, ascii_plus, ascii_s,
};
use super::integer_parse_print::{ASCII_BCE, AsciiBuffer, renderU128};
use crate::primitive::{
    U128, clz_int_64, digitLen_int_32, digitLen_int_128, isZero_bool_128, pow10_128_dw0,
    umulHi_64_64x64,
};

pub(crate) const FORMAT_AUTO: i64 = 0;
pub(crate) const FORMAT_EXPONENTIAL: i64 = 1;
pub(crate) const FORMAT_ENGINEERING: i64 = 2;
pub(crate) const FORMAT_COEFFICIENT_QEXP: i64 = 3;
// bid128_to_string's text: +123E-2, +Inf, +NaN, +SNaN.
pub(crate) const FORMAT_INTEL_LIBBID: i64 = 4;

const MIN_PLAIN_EXPONENT: i64 = -6;

const SPECIAL_VALUE_STRINGS: [&str; 6] = ["Infinity", "-Infinity", "NaN", "-NaN", "sNaN", "-sNaN"];

// FORMAT_INTEL_LIBBID's non-finite values: a sign always, and no payload.
const INTEL_LIBBID_SPECIAL_STRINGS: [&str; 6] = ["+Inf", "-Inf", "+NaN", "-NaN", "+SNaN", "-SNaN"];

#[inline(always)]
fn at(i: i64) -> usize {
    (i & ASCII_BCE) as usize
}

fn stringifyAscii(ascii: &AsciiBuffer, length: i64) -> String {
    core::str::from_utf8(&ascii[..length as usize])
        .unwrap_or("")
        .to_string()
}

// ---- 64-bit coefficient fast path ----
//
// Plain output (an integer, or digits with a decimal point and no exponent) of a finite
// value whose coefficient fits in 64 bits (at most 20 digits) is written into the
// scratch buffer with 8-byte word stores. The coefficient becomes up to three 8-digit
// lanes held in registers: l0 (top, at most 4 digits), l1, l2 (low 8 digits), read as a
// 24-character, zero-padded digit string. A lane is one 64-bit word whose bytes are
// ASCII digits, first digit in the low byte. Any 8-character window of the digit
// string is a funnel shift across two lanes, so nothing is read back from memory. Each
// store may write up to 7 bytes past the characters it owns; a later store covers
// them, or they lie past the returned length. The furthest byte written is ascii[31].
// Everything else goes to renderDecimalFull.

const LANE_ZERO_POINT_ZEROS: u64 = 0x3030303030302E30; // "0.000000"
const M_U64_DIV_1E4_LANE: u64 = 0x346DC5D63886594B;
const M_U64_DIV_1E8_LANE: u64 = 0xABCC77118461CEFD;
const U64_1E8: u64 = 100000000;
// Every store offset is at most 31; the mask states it so the 8-byte slice needs no check.
const LANE_STORE_BCE: i64 = 0x1F;

struct Lanes64 {
    l0: u64,
    l1: u64,
    l2: u64,
}

/// Renders `x` as text in `formatStyle`, one of the `FORMAT_*` styles.
pub(crate) fn d128_format(x: D128, formatStyle: i64) -> String {
    let mut ascii: AsciiBuffer = [0; 64];
    let len = d128_formatInto(&mut ascii, x, formatStyle);
    stringifyAscii(&ascii, len)
}

/// Writes the text of `x` in `formatStyle` (one of the `FORMAT_*` styles) into `out` as
/// ASCII bytes and returns how many it wrote. Bytes of `out` past the returned length
/// may hold scratch; no terminator is written. Never allocates.
// Inlined into each entry (format_into, Display, the String entry), which then calls
// nothing on the 8-digit and 16-digit integer paths; the other paths are one call away.
#[inline(always)]
pub(crate) fn d128_formatInto(out: &mut AsciiBuffer, x: D128, formatStyle: i64) -> i64 {
    // No finite test: a non-finite value has NON_FINITE_BIAS in its coefficient's high
    // bits (and a qExp above the finite range), so both fast-path tests reject it.
    if formatStyle == FORMAT_AUTO || formatStyle == FORMAT_ENGINEERING {
        let c = d128_u128(x);
        let qExp = d128_qExp(x);
        if c.dw1() == 0
            && (c.dw0() as u64) < U64_1E8
            && ((qExp - MIN_PLAIN_EXPONENT) as u64) <= (-MIN_PLAIN_EXPONENT) as u64
        {
            let s = d128_signFlag(x) as u64;
            return renderDecimal8Digits(out, s, qExp.wrapping_neg() as u64, c.dw0() as u64);
        }
        // qExp and the sign bit together: at most 1 exactly when qExp is 0, and then the
        // sign's length. Taking s from this test lets the compiler see s <= 1, so the
        // second store's offset needs no mask.
        let qExpAndSign = d128_qExpAndSignBit(x) as u64;
        if c.dw1() == 0 && qExpAndSign <= 1 && (c.dw0() as u64) < U64_1E16 {
            return renderInteger16Digits(out, qExpAndSign, c.dw0() as u64);
        }
    }
    renderDecimalGeneral(out, x, formatStyle)
}

// d128_formatInto's paths past the 8-digit and 16-digit integer paths, in their own
// frame: d128_formatInto reaches them by a tail call, so the two digit paths do not set
// up the frame (and save the registers) that these need.
#[inline(never)]
pub(crate) fn renderDecimalGeneral(out: &mut AsciiBuffer, x: D128, formatStyle: i64) -> i64 {
    if (formatStyle == FORMAT_AUTO || formatStyle == FORMAT_ENGINEERING) && d128_isFinite(x) {
        let c = d128_u128(x);
        if c.dw1() == 0 {
            let s: i64 = if d128_signFlag(x) { 1 } else { 0 };
            out[0] = ascii_minus;
            let qExp = d128_qExp(x);
            if qExp == 0 {
                return renderIntegerU64(out, s, c.dw0() as u64);
            }
            let n = digitLen_int_128(c.dw0(), 0);
            let eExp = qExp + if n == 0 { 0 } else { n - 1 };
            if qExp < 0 && eExp >= MIN_PLAIN_EXPONENT {
                return renderDecimalU64(out, s, c.dw0() as u64, n, -qExp);
            }
        }
    }
    renderDecimalFull(out, x, formatStyle)
}

// Writes the 8 bytes of `lane` to ascii[off..off + 8], low byte first.
#[inline(always)]
fn storeLane(buffer: &mut AsciiBuffer, at: i64, lane: u64) {
    let o = (at & LANE_STORE_BCE) as usize;
    buffer[o..o + 8].copy_from_slice(&lane.to_le_bytes());
}

#[inline(always)]
fn umulHiLane(a: u64, b: u64) -> u64 {
    umulHi_64_64x64(a as i64, b as i64) as u64
}

// v < 1e8 -> its 8 decimal digits as one lane: v / 1e4 by multiply-high, then one
// ASCII_4_DIGIT_TABLE entry for each half.
#[inline(always)]
fn ascii8Digits(v: u64) -> u64 {
    let hi = umulHiLane(v, M_U64_DIV_1E4_LANE) >> 11;
    (ascii4Digits(hi) as u64)
        | ((ascii4Digits(v.wrapping_sub(hi.wrapping_mul(10000))) as u64) << 32)
}

// Builds only the lanes `u` needs: one below 1e8, two below 1e16, else three.
#[inline(always)]
fn u64ToLanes(u: u64) -> Lanes64 {
    let mut r = Lanes64 {
        l0: 0,
        l1: 0,
        l2: 0,
    };
    if u < U64_1E8 {
        r.l2 = ascii8Digits(u);
    } else if u < U64_1E8 * U64_1E8 {
        let q1 = umulHiLane(u, M_U64_DIV_1E8_LANE) >> 26;
        r.l2 = ascii8Digits(u - q1 * U64_1E8);
        r.l1 = ascii8Digits(q1);
    } else {
        let q1 = umulHiLane(u, M_U64_DIV_1E8_LANE) >> 26;
        r.l2 = ascii8Digits(u - q1 * U64_1E8);
        let q2 = umulHiLane(q1, M_U64_DIV_1E8_LANE) >> 26;
        r.l1 = ascii8Digits(q1 - q2 * U64_1E8);
        r.l0 = ascii8Digits(q2);
    }
    r
}

// The 8 characters starting at position p (0..23) of the 24-character digit string.
#[inline(always)]
fn laneWindow(lanes: &Lanes64, p: i64) -> u64 {
    let k = p >> 3;
    let r = ((p & 7) << 3) as u32;
    let a = if k == 0 {
        lanes.l0
    } else if k == 1 {
        lanes.l1
    } else {
        lanes.l2
    };
    let b = if k == 0 {
        lanes.l1
    } else if k == 1 {
        lanes.l2
    } else {
        0
    };
    (a >> r) | ((b << (56 - r)) << 8)
}

// Integer output of coefficient u (sign length s) into ascii; returns the length.
fn renderIntegerU64(ascii: &mut AsciiBuffer, s: i64, u: u64) -> i64 {
    let mut n = digitLen_int_128(u as i64, 0);
    if n == 0 {
        n = 1;
    }
    let lanes = u64ToLanes(u);
    let p = 24 - n;
    let mut j = 0;
    while j < n {
        storeLane(ascii, s + j, laneWindow(&lanes, p + j));
        j += 8;
    }
    s + n
}

// Decimal-point output of an n-digit coefficient u with f digits after the point
// (f - n <= 5; f <= 6 when n is 0) into ascii; returns the length.
fn renderDecimalU64(ascii: &mut AsciiBuffer, s: i64, u: u64, n: i64, f: i64) -> i64 {
    let lanes = u64ToLanes(u);
    let p = 24 - n;
    if n > f {
        let ip = n - f;
        let mut j = 0;
        while j < ip {
            storeLane(ascii, s + j, laneWindow(&lanes, p + j));
            j += 8;
        }
        ascii[at(s + ip)] = ascii_dot;
        let dp = s + ip + 1;
        j = 0;
        while j < f {
            storeLane(ascii, dp + j, laneWindow(&lanes, p + ip + j));
            j += 8;
        }
        return s + n + 1;
    }
    // "0." then f - n zeros, then the n digits: one prefix word, digits stored over its tail.
    storeLane(ascii, s, LANE_ZERO_POINT_ZEROS);
    let dp = s + 2 + (f - n);
    let mut j = 0;
    while j < n {
        storeLane(ascii, dp + j, laneWindow(&lanes, p + j));
        j += 8;
    }
    s + 2 + f
}

// ---- 8-digit path: coefficient below 10^8, qExp from -6 to 0 ----
//
// Every style d128_formatInto takes it for writes these values in plain notation: the
// digits, with a point inside them or after "0." and zeros. No branch depends on the
// value. ascii8Digits gives all eight digits as ASCII digits, zeros on the left, the last
// in the top byte. Two overlapping 8-byte stores (storeLane) write the result. The first,
// at out[s], is the shown digits, contiguous: the lane shifted down past the digits not
// shown. The second, at the point's place, is the point followed by the f digits after
// it (the lane's top f bytes), and writes those digits again one byte to the right. With
// f = 0 the point lands just past the result. The sign, at out[0], only moves where the
// stores land. The bytes past the result are scratch inside the 64 bytes of out (the
// furthest is out[16]), so the path needs no stack. The masks on the shift counts change
// no value.
//
// This replaced building the result in one register (the digits after the point moved up
// a byte by masks, the point ORed in, and a byte store for the last digit when the point
// pushed it off the word), 2.9 -> 2.5 ns on the 8-digit rows into the buffer; that had
// replaced exact-length stores with a scratch area, 4.1 -> 2.9 ns (M3 Pro).

// Plain output of c < 10^8 with f = -qExp (0..6) digits after the point, after a sign
// of length s (0 or 1): writes out, returns the length.
#[inline(always)]
fn renderDecimal8Digits(out: &mut AsciiBuffer, s: u64, f: u64, c: u64) -> i64 {
    let w = ascii8Digits(c);
    let c1 = c | 1;
    let t = ((64 - clz_int_64(c1 as i64) as u64) * 1233) >> 12;
    let n = t + (c1 >= pow10_128_dw0(t as i64) as u64) as u64; // digits, 1 for zero
    // Digits shown: the significant ones, and zeros up to the units place when the point
    // is to the left of them (0.05, 0.00).
    let shown = if n > f + 1 { n } else { f + 1 };
    let dot = (f + 7) >> 3; // points in the output: 1 if f is not zero
    let total = shown + dot;

    // Digits: the shown ones, contiguous, from the bottom byte. Point: the point, then
    // the f digits after it (the lane's top f bytes), stored over the digits from the
    // point's place on. With f = 0 the point lands just past the result.
    let digits = w >> ((8 * (8 - shown)) & 63);
    let point = ((w >> ((8 * (8 - f)) & 63)) << 8) | ascii_dot as u64;
    let before = shown - f;

    out[0] = ascii_minus; // overwritten by the first digit unless the sign is set
    storeLane(out, s as i64, digits);
    storeLane(out, (s + before) as i64, point);
    (s + total) as i64
}

// ---- 16-digit integer path: coefficient from 10^8 to below 10^16, qExp 0 ----
//
// Every style d128_formatInto takes it for writes these integers in plain notation. The
// coefficient splits into hi = c / 10^8 (1 to 8 digits, by multiply-high) and lo, its
// last eight digits; ascii8Digits gives each as one lane of eight ASCII digits. The hi
// lane, shifted down past its leading zeros, is stored at out[s]; the lo lane, always
// eight digits, is stored right after hi's digits, over the zero bytes the first store
// left past them. Two 8-byte stores (storeLane); no branch depends on the value. The
// furthest byte written is out[16].

const U64_1E16: u64 = U64_1E8 * U64_1E8; // 10^16

// Integer output of 10^8 <= c < 10^16 after a sign of length s (0 or 1): writes out,
// returns the length.
#[inline(always)]
fn renderInteger16Digits(out: &mut AsciiBuffer, s: u64, c: u64) -> i64 {
    let hi = umulHiLane(c, M_U64_DIV_1E8_LANE) >> 26;
    let lo = c - hi * U64_1E8;
    let t = ((64 - clz_int_64(hi as i64) as u64) * 1233) >> 12;
    let nh = t + (hi >= pow10_128_dw0(t as i64) as u64) as u64; // hi's digits, 1 to 8
    out[0] = ascii_minus; // overwritten by the first digit unless the sign is set
    storeLane(out, s as i64, ascii8Digits(hi) >> ((8 * (8 - nh)) & 63));
    storeLane(out, (s + nh) as i64, ascii8Digits(lo));
    (s + nh + 8) as i64
}

#[inline(never)]
fn renderDecimalFull(ascii: &mut AsciiBuffer, x: D128, formatStyle: i64) -> i64 {
    // a minus sign is always written; routines overwrite it for non-negatives.
    ascii[0] = ascii_minus;
    if d128_isFinite(x) {
        toFiniteString(
            ascii,
            d128_signFlag(x),
            d128_qExp(x),
            d128_u128(x),
            formatStyle,
        )
    } else if formatStyle == FORMAT_INTEL_LIBBID {
        toIntelLibbidNonFinite(ascii, x)
    } else {
        toNonFiniteString(ascii, x)
    }
}

// Copies a SPECIAL_VALUE_STRINGS entry into ascii; returns its length.
fn specialToASCII(ascii: &mut AsciiBuffer, text: &str) -> i64 {
    let bytes = text.as_bytes();
    ascii[..bytes.len()].copy_from_slice(bytes);
    bytes.len() as i64
}

fn toNonFiniteString(ascii: &mut AsciiBuffer, x: D128) -> i64 {
    let sign_bit = d128_signBit(x);
    if d128_isInfinite(x) {
        return specialToASCII(ascii, SPECIAL_VALUE_STRINGS[sign_bit as usize]);
    }
    let snan_bit: i64 = if d128_isNotSignaling(x) { 0 } else { 1 };
    let nan_index = 2 + (snan_bit << 1);
    let nan_str = SPECIAL_VALUE_STRINGS[(nan_index + sign_bit) as usize];
    let nan_payload = d128_nanPayload(x);
    if isZero_bool_128(nan_payload.dw0(), nan_payload.dw1()) {
        return specialToASCII(ascii, nan_str);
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

    renderU128(ascii, i, digit_len, nan_payload);
    total_len
}

pub(crate) fn toFiniteString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    qExp: i64,
    u128: U128,
    formatStyle: i64,
) -> i64 {
    let digit_len = digitLen_int_128(u128.dw0(), u128.dw1());
    let e_exp = qExp + if digit_len == 0 { 0 } else { digit_len - 1 };
    if formatStyle == FORMAT_COEFFICIENT_QEXP {
        return toCoefficientQExpString(ascii, sign, qExp, u128, digit_len);
    }
    if formatStyle == FORMAT_INTEL_LIBBID {
        return toIntelLibbidString(ascii, sign, qExp, u128, digit_len);
    }
    if formatStyle != FORMAT_EXPONENTIAL {
        if qExp == 0 {
            return toIntegerString(ascii, sign, u128);
        }
        if qExp < 0 && e_exp >= MIN_PLAIN_EXPONENT {
            return toDecimalPointString(ascii, sign, qExp, u128, digit_len);
        }
        if formatStyle == FORMAT_ENGINEERING {
            return toEngineeringString(ascii, sign, e_exp, u128, digit_len);
        }
    }
    toExponentialString(ascii, sign, e_exp, u128, digit_len)
}

fn toIntegerString(ascii: &mut AsciiBuffer, sign: bool, u128: U128) -> i64 {
    let digit_len = digitLen_int_128(u128.dw0(), u128.dw1());
    let sign_len = sign as i64;
    if sign {
        ascii[0] = ascii_minus;
    }
    renderU128(ascii, sign_len, digit_len, u128);
    sign_len + digit_len
}

fn toDecimalPointString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    qExp: i64,
    u128: U128,
    digitLen: i64,
) -> i64 {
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
        renderU128(ascii, sign_len + leading_zero_count + 1, digitLen, u128);
        return total_len;
    }

    // leading_zero_count == 0
    renderU128(ascii, sign_len, digitLen, u128);
    let i_dot = total_len - digits_right_of_decimal - 1;
    let mut i = total_len - 1;
    while i > i_dot {
        ascii[at(i)] = ascii[at(i - 1)];
        i -= 1;
    }
    ascii[at(i_dot)] = ascii_dot;
    total_len
}

// Writes the n digits (1 to 4) of an exponent magnitude e < 10^4 to ascii[p..p + n]: one
// ASCII_4_DIGIT_TABLE entry, its leading zeros shifted out, in one 4-byte store. The
// store's last 4 - n bytes land past the digits; every caller writes the exponent last,
// at the end of the string, into the 64-byte buffer (the longest string is 42 bytes),
// so they are inside it and never read.
#[inline(always)]
fn renderExponentDigits(ascii: &mut AsciiBuffer, at: i64, e: i64, n: i64) {
    verify!("", e >= 0 && e < 10000 && n >= 1 && n <= 4);
    storeFour64(ascii, at, ascii4Digits(e as u64) >> ((8 * (4 - n)) & 31));
}

fn toExponentialString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    eExp: i64,
    u128: U128,
    digitLen: i64,
) -> i64 {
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
    renderU128(ascii, sign_len + decimal_point_len, printed_digit_len, u128);
    if decimal_point_len > 0 {
        ascii[at(sign_len)] = ascii[at(sign_len + 1)];
        ascii[at(sign_len + 1)] = ascii_dot;
    }
    let i_e = sign_len + decimal_point_len + printed_digit_len;
    ascii[at(i_e)] = ascii_E;
    ascii[at(i_e + 1)] = exp_sign_byte;
    renderExponentDigits(ascii, total_len - exp_digit_len, e_exp_abs, exp_digit_len);
    total_len
}

fn toEngineeringString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    eExp: i64,
    u128: U128,
    digitLen: i64,
) -> i64 {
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

        renderU128(ascii, sign_len + decimal_point_len, digitLen, u128);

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
        renderExponentDigits(ascii, i + 1 + exp_sign_len, adjusted_exp_abs, exp_digit_len);
    }
    total_len
}

fn toCoefficientQExpString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    qExp: i64,
    u128: U128,
    digitLen: i64,
) -> i64 {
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
    renderU128(ascii, sign_len, printed_digit_len, u128);
    i += printed_digit_len;
    ascii[at(i)] = ascii_E;
    i += 1;
    ascii[at(i)] = exp_sign_byte;
    i += exp_sign_len;
    renderExponentDigits(ascii, i, q_exp_abs, exp_digit_len);
    verify!("", i + exp_digit_len == total_len);
    total_len
}

// FORMAT_INTEL_LIBBID, the text of Intel libbid's bid128_to_string: the coefficient and
// qExp form with a sign always, + or -.
fn toIntelLibbidString(
    ascii: &mut AsciiBuffer,
    sign: bool,
    qExp: i64,
    u128: U128,
    digitLen: i64,
) -> i64 {
    // The unsigned text is written at ascii[0] and moved up one byte for the sign; it is
    // at most 41 bytes, so it fits the 64-byte buffer.
    let len = toCoefficientQExpString(ascii, false, qExp, u128, digitLen);
    ascii.copy_within(0..len as usize, 1);
    ascii[0] = if sign { ascii_minus } else { ascii_plus };
    1 + len
}

// FORMAT_INTEL_LIBBID's infinities and NaNs: +Inf, -Inf, +NaN, -NaN, +SNaN, -SNaN. A NaN's
// payload is not shown, as bid128_to_string does not show it.
fn toIntelLibbidNonFinite(ascii: &mut AsciiBuffer, x: D128) -> i64 {
    let sign_bit = d128_signBit(x);
    let index: i64 = if d128_isInfinite(x) {
        0
    } else if d128_isNotSignaling(x) {
        2
    } else {
        4
    };
    specialToASCII(
        ascii,
        INTEL_LIBBID_SPECIAL_STRINGS[(index + sign_bit) as usize],
    )
}
