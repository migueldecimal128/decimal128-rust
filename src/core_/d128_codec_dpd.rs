// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// DPD (Densely Packed Decimal) encode/decode for decimal128, plus a decimal64-DPD
// decode (d128_from_dpd64). The on-the-wire format is 1 sign bit + 17-bit combination
// field G + 110-bit trailing significand T encoded as 11 declets of 10 bits. The
// declet codec is Cowlishaw's branchless dpd2bcd/bcd2dpd.

use super::*;
use crate::primitive::*;

const EIGHTEEN_NINES: i64 = 999_999_999_999_999_999; // 10^18 - 1
const TEN_POW_15_U64: i64 = 1_000_000_000_000_000;
const TEN_POW_18_U64: i64 = 1_000_000_000_000_000_000;

// MARK: - Decode

/// Decodes a 128-bit decimal value from DPD (Densely Packed Decimal) format.
///
/// The 128-bit value is split into two 64-bit words, with `dpdHi` holding the
/// most significant bits (including the sign, combination field, and upper
/// significand) and `dpdLo` holding the lower 64 bits of the significand.
///
/// The combination field is decoded as follows:
/// - G0-G1 != 11: Case A, leading significand digit 0-7
/// - G0-G3 != 1111: Case B, leading significand digit 8-9
/// - G0-G4 == 11110: Infinity
/// - G0-G4 == 11111: NaN (G5 indicates signaling)
///
/// The trailing significand bits are decoded from 11 DPD declets into a
/// binary integer, which is then combined with the leading digit to form
/// the full coefficient.
pub(crate) fn dpd128Decode(dpdHi: i64, dpdLo: i64) -> D128 {
    let bias = 6176;
    let w = 12;
    let w5 = 17;
    let t = 110;

    let sign = ushr_64_64(dpdHi, 63) != 0;
    let combination = ushr_64_64(dpdHi, t - 64) & 0x1FFFF;
    let exp_continuation = combination & 0x0FFF;

    let d0: i64;
    let q_exp: i64;
    let mut is_nan = false;

    let top2 = combination >> (w5 - 2);
    let top4 = combination >> (w5 - 4);
    let top5 = combination >> (w5 - 5);

    if top2 != 0b11 {
        let exp_msb = top2;
        let biased_exponent = (exp_msb << w) | exp_continuation;
        q_exp = biased_exponent - bias;
        d0 = (combination >> w) & 0b111;
    } else if top4 != 0b1111 {
        let exp_msb = (combination >> (w5 - 4)) & 0b11;
        let biased_exponent = (exp_msb << w) | exp_continuation;
        q_exp = biased_exponent - bias;
        d0 = 8 + ((combination >> w) & 0b1);
    } else if top5 == 0b11110 {
        return d128_infinity(sign);
    } else {
        verify!("", top5 == 0b11111);
        is_nan = true;
        d0 = 0;
        q_exp = 0;
    }

    let declets_hi6: i64 = (d0 << 50) | ((dpdHi & 0x3FFF_FFFF_FFFF) << 4) | ushr_64_64(dpdLo, 60);
    let declets_lo6: i64 = dpdLo & 0x0FFF_FFFF_FFFF_FFFF;

    let bin_hi = binFromDecletsUpTo7(declets_hi6);
    let bin_lo = binFromDecletsUpTo7(declets_lo6);

    let coeff_lo: i64;
    let coeff_hi: i64;
    if bin_hi == 0 {
        coeff_lo = bin_lo;
        coeff_hi = 0;
    } else {
        let prod_hi = mul_128_64x64(bin_hi, TEN_POW_18_U64);
        let sum = add_128_128x128(prod_hi.dw0(), prod_hi.dw1(), bin_lo, 0);
        coeff_lo = sum.dw0();
        coeff_hi = sum.dw1();
    }

    if is_nan {
        let is_signaling = ((combination >> (w5 - 6)) & 1) != 0;
        return d128_nan_64x64(sign, is_signaling, coeff_lo, coeff_hi);
    }
    if isZero_bool_128(coeff_lo, coeff_hi) {
        return d128_zero(sign, q_exp);
    }
    decimalFNZ_64x64(sign, q_exp, coeff_lo, coeff_hi)
}

// MARK: - Encode

/// Encodes a `D128` value into DPD (Densely Packed Decimal) 128-bit format.
///
/// The coefficient is split into three parts:
/// - The most significant digit (0..9), encoded directly into the combination field
/// - The next 15 digits, encoded as 5 DPD declets into the high significand bits
/// - The least significant 18 digits, encoded as 6 DPD declets into the low significand bits
///
/// Returned as a `U128`:
/// - High 64 bits: sign bit, 17-bit combination field G, and upper 46 bits of T
/// - Low 64 bits: lower 64 bits of T
pub(crate) fn dpd128Encode(d: D128) -> U128 {
    let coeff: U128 = if d128_isFinite(d) {
        d128_u128(d)
    } else if d128_isNaN(d) {
        d128_nanPayload(d)
    } else {
        verify!("", d128_isInfinite(d));
        U128(0)
    };
    verify!("", isLt_pow10_34_bool_128(coeff.dw0(), coeff.dw1()));

    let dlen = digitLen_int_128(coeff.dw0(), coeff.dw1());
    verify!("", dlen <= 34);

    let mut most_sig_bcd4 = 0;
    let mut declets5_hi: i64 = 0;
    let bin_lo: i64;

    if dlen > 18 {
        // The coefficient is below 10^34, so its high word is below 10^18 and the quotient
        // fits one word.
        let (q18, rem18) = udiv128_pow10(coeff.dw1() as u64, coeff.dw0() as u64, 18);
        bin_lo = rem18 as i64;
        let mut bin_hi = q18 as i64;
        if ucmp_int_64x64(bin_hi, TEN_POW_15_U64) >= 0 {
            let t = udiv_64_64x64(bin_hi, TEN_POW_15_U64);
            bin_hi = bin_hi.wrapping_sub(t.wrapping_mul(TEN_POW_15_U64));
            most_sig_bcd4 = t;
            verify!("", most_sig_bcd4 >= 0 && most_sig_bcd4 <= 9);
        }
        verify!("", ucmp_int_64x64(bin_hi, TEN_POW_15_U64) < 0);
        declets5_hi = declets6FromBin(bin_hi);
    } else {
        verify!("", coeff.dw1() == 0);
        bin_lo = coeff.dw0();
    }

    let declets6_lo = declets6FromBin(bin_lo);
    let sign_combo = encodeSignAndGCombinationFieldDpd128(d, most_sig_bcd4);
    let dpd_lo = (declets5_hi << 60) | declets6_lo;
    let dpd_hi = (sign_combo << 46) | ushr_64_64(declets5_hi, 4);
    fromLoHi_128_64x64(dpd_lo, dpd_hi)
}

/// Encodes the sign bit and 17-bit G (combination) field for a DPD-128 value.
///
/// The combination field encodes the sign, exponent MSBs, and most significant
/// digit according to the IEEE 754-2019 DPD rules:
/// - Case A (digit 0-7): `0ee ddd` or `10e eee` -- exponent MSBs in G0-G1, digit in G2-G4
/// - Case B (digit 8-9): `110e ed` or `111e ed` -- exponent MSBs in G2-G3, digit low bit in G4
/// - Infinity: G0-G4 = `11110`
/// - NaN: G0-G4 = `11111`, G5 = signaling flag
///
/// Returns an 18-bit value: bit 17 is the sign, bits 16-0 are the G field.
fn encodeSignAndGCombinationFieldDpd128(d: D128, mostSigBcd4: i64) -> i64 {
    let s_bit = d128_signBit(d);
    let g_field: i64;
    if d128_isFinite(d) {
        verify!("", mostSigBcd4 >= 0 && mostSigBcd4 <= 9);
        let biased_q_exp = d128_qExp(d) + 6176;
        let exp_msb = (biased_q_exp >> 12) & 0x3;
        let exp_lsb = biased_q_exp & 0x0FFF;
        let g_prefix: i64 = if mostSigBcd4 <= 7 {
            (exp_msb << 3) | (mostSigBcd4 & 0x7)
        } else {
            0b11000 | (exp_msb << 1) | (mostSigBcd4 & 0x1)
        };
        g_field = (g_prefix << 12) | exp_lsb;
    } else if d128_isInfinite(d) {
        g_field = 0b11110 << 12;
    } else {
        verify!("", d128_isNaN(d));
        let is_signaling: i64 = if d128_isSignaling(d) { 1 } else { 0 };
        g_field = (0b11111 << 12) | (is_signaling << 11);
    }
    (s_bit << 17) | g_field
}

// MARK: - Declet packing

/// Decodes up to 7 DPD declets packed into an `i64` into a binary integer.
///
/// Declets are packed 10 bits each from least significant to most significant.
/// The topmost declet may use fewer than 10 bits (at most 4), corresponding to
/// the leading digit of a 34-digit decimal128 coefficient (0-9).
fn binFromDecletsUpTo7(declets7: i64) -> i64 {
    let mut bin: i64 = 0;
    let mut declets_t = declets7;
    let mut multiplier: i64 = 1;
    while declets_t != 0 {
        let declet = declets_t & 0x3FF;
        let bin1 = dpdDecodeDeclet(declet);
        bin = bin.wrapping_add(bin1.wrapping_mul(multiplier));
        multiplier = multiplier.wrapping_mul(1000);
        declets_t = ushr_64_64(declets_t, 10);
    }
    bin
}

/// Encodes a binary integer into 6 DPD declets.
///
/// Repeatedly extracts the least significant 3 decimal digits via a
/// magic-constant reciprocal multiply, encodes each as a 10-bit DPD declet,
/// and packs them from least significant to most significant.
///
/// - parameter bin: 0..999_999_999_999_999_999 (at most 18 decimal digits).
/// - returns: 60-bit value: 6 packed DPD declets, 10 bits each, LSB-first.
fn declets6FromBin(bin: i64) -> i64 {
    verify!("", ucmp_int_64x64(bin, EIGHTEEN_NINES) <= 0);
    let mut t = bin;
    let mut declets6: i64 = 0;
    let mut shift = 0;
    while t != 0 {
        let q = ushr_64_64(umulHi_64_64x64(t, 0x020C49BA5E353F7D), 3);
        let r = t.wrapping_sub(q.wrapping_mul(1000));
        let declet = dpdEncodeDeclet(r);
        declets6 |= declet << shift;
        shift += 10;
        t = q;
    }
    declets6
}

// MARK: - Declet codec (Cowlishaw, branchless)

/// Decode a 10-bit IEEE-754 DPD declet (bits 9..0) into 0..999.
/// Mapping: bit9..bit0 -> p q r s t u v w x y
/// Equations: Cowlishaw's dpd2bcd (handles canonical and non-canonical forms).
pub(crate) fn dpdDecodeDeclet(declet: i64) -> i64 {
    verify!("", ucmp_int_64x64(declet, 1023) <= 0);
    if declet == 0 {
        return 0;
    }

    let p = ushr_64_64(declet, 9) & 1;
    let q = ushr_64_64(declet, 8) & 1;
    let r = ushr_64_64(declet, 7) & 1;
    let s = ushr_64_64(declet, 6) & 1;
    let t = ushr_64_64(declet, 5) & 1;
    let u = ushr_64_64(declet, 4) & 1;
    let v = ushr_64_64(declet, 3) & 1;
    let w = ushr_64_64(declet, 2) & 1;
    let x = ushr_64_64(declet, 1) & 1;
    let y = declet & 1;

    let ns = s ^ 1;
    let nx = x ^ 1;
    let nv = v ^ 1;
    let nw = w ^ 1;
    let nt = t ^ 1;

    let a = (v & w) & (ns | t | nx);
    let b = p & (nv | nw | (s & (t ^ 1) & x));
    let c = q & (nv | nw | (s & (t ^ 1) & x));
    let d = r;

    let e = v & ((nw & x) | ((t ^ 1) & x) | (s & x));
    let f = (s & (nv | nx)) | (p & ns & t & v & w & x);
    let g = (t & (nv | nx)) | (q & ns & t & w);
    let h = u;

    let i = v & ((nw & nx) | (w & x & (s | t)));
    let j = (nv & w) | (s & v & nw & x) | (p & w & (nx | (ns & (t ^ 1))));
    let k = (nv & x) | (t & nw & x) | (q & v & w & (nx | (ns & nt)));
    let m = y;

    let d2 = (a << 3) | (b << 2) | (c << 1) | d;
    let d1 = (e << 3) | (f << 2) | (g << 1) | h;
    let d0 = (i << 3) | (j << 2) | (k << 1) | m;

    verify!("", d2 <= 9);
    verify!("", d1 <= 9);
    verify!("", d0 <= 9);

    d2 * 100 + d1 * 10 + d0
}

/// Encode 0..999 into a 10-bit IEEE-754 DPD declet.
pub(crate) fn dpdEncodeDeclet(n: i64) -> i64 {
    verify!("", ucmp_int_64x64(n, 999) <= 0);
    if n == 0 {
        return 0;
    }

    let q10 = ushr_64_64(n * 205, 11); // n / 10
    let q100 = ushr_64_64(n * 41, 12); // n / 100

    let d2 = q100;
    let d1 = q10 - (q100 * 10);
    let d0 = n - (q10 * 10);

    let a = ushr_64_64(d2, 3) & 1;
    let b = ushr_64_64(d2, 2) & 1;
    let c = ushr_64_64(d2, 1) & 1;
    let d = d2 & 1;

    let e = ushr_64_64(d1, 3) & 1;
    let f = ushr_64_64(d1, 2) & 1;
    let g = ushr_64_64(d1, 1) & 1;
    let h = d1 & 1;

    let i = ushr_64_64(d0, 3) & 1;
    let j = ushr_64_64(d0, 2) & 1;
    let k = ushr_64_64(d0, 1) & 1;
    let m = d0 & 1;

    let na = a ^ 1;
    let ne = e ^ 1;
    let ni = i ^ 1;

    let p = b | ((a & j) | ((a & f) & i));
    let q = c | ((a & k) | ((a & g) & i));
    let r = d;
    let s = (f & (na | ni)) | ((na & (e & j)) | (e & i));
    let t = g | ((na & (e & k)) | (a & i));
    let u = h;
    let v = a | (e | i);
    let w = a | ((e & i) | (ne & j));
    let x = e | ((a & i) | (na & k));
    let y = m;

    (p << 9)
        | (q << 8)
        | (r << 7)
        | (s << 6)
        | (t << 5)
        | (u << 4)
        | (v << 3)
        | (w << 2)
        | (x << 1)
        | y
}

// MARK: - Convenience surface

// Decode a D128 from a 128-bit DPD-encoded value.
pub(crate) fn d128_from_dpd128(dpd: U128) -> D128 {
    dpd128Decode(dpd.dw1(), dpd.dw0())
}

/// Encode this `D128` into a 128-bit DPD-encoded value.
pub(crate) fn d128_to_dpd128(x: D128) -> U128 {
    dpd128Encode(x)
}

// Decodes a `D128` from a 64-bit DPD-encoded decimal64 value (IEEE 754-2019
// Section 3.5.2). Every decimal64 value is a strict subset of decimal128, so this decode
// is exact and lossless -- there is no rounding, no context, and no signaling. The
// 16-digit coefficient (< 2^54) and 15-digit NaN payload each fit in a single
// 64-bit word, so unlike `dpd128Decode` this is entirely single-word.
//
// The 50-bit trailing significand T holds 5 DPD declets (the low 15 digits); the
// most significant digit d0 (0..9) comes from the combination field G. Declet
// decoding is shared with `dpd128Decode` via `binFromDecletsUpTo7` /
// `dpdDecodeDeclet`.
//
// The combination field decodes exactly as for decimal128, only narrower:
// - G0-G1 != 11: Case A, leading significand digit 0-7
// - G0-G3 != 1111: Case B, leading significand digit 8-9
// - G0-G4 == 11110: Infinity
// - G0-G4 == 11111: NaN (G5 indicates signaling)
//
// Non-canonical finite coefficients and NaN payloads cannot arise from DPD (every
// declet decodes to 0..999), so d0 + 5 declets tops out at exactly 10^16 - 1;
// canonicalization is handled by the D128 factories.
pub(crate) fn dpd64Decode(dpd64: i64) -> D128 {
    let bias = 398;
    let w = 8; // exponent continuation width
    let w5 = 13; // combination field width
    let t = 50; // trailing significand width (5 declets)

    let sign = ushr_64_64(dpd64, 63) != 0;
    let combination = ushr_64_64(dpd64, t) & 0x1FFF;
    let coeff_t = dpd64 & ((1i64 << t) - 1); // low 50 bits: 5 declets
    let exp_continuation = combination & 0xFF;

    let d0: i64;
    let q_exp: i64;
    let mut is_nan = false;

    let top2 = combination >> (w5 - 2);
    let top4 = combination >> (w5 - 4);
    let top5 = combination >> (w5 - 5);

    if top2 != 0b11 {
        let exp_msb = top2;
        let biased_exponent = (exp_msb << w) | exp_continuation;
        q_exp = biased_exponent - bias;
        d0 = (combination >> w) & 0b111;
    } else if top4 != 0b1111 {
        let exp_msb = (combination >> (w5 - 4)) & 0b11;
        let biased_exponent = (exp_msb << w) | exp_continuation;
        q_exp = biased_exponent - bias;
        d0 = 8 + ((combination >> w) & 0b1);
    } else if top5 == 0b11110 {
        return d128_infinity(sign);
    } else {
        verify!("", top5 == 0b11111);
        is_nan = true;
        d0 = 0;
        q_exp = 0;
    }

    // Fold d0 into the 6th declet slot (multiplier 10^15): dpdDecodeDeclet(d)==d
    // for a single digit 0..9, so binFromDecletsUpTo7 decodes d0 + the 5 trailing
    // declets. For NaN, d0=0 and coeff_t alone is the raw payload.
    let coeff = binFromDecletsUpTo7((d0 << 50) | coeff_t);

    if is_nan {
        let is_signaling = ((combination >> (w5 - 6)) & 1) != 0;
        return d128_nan_64x64(sign, is_signaling, coeff, 0);
    }
    if coeff == 0 {
        return d128_zero(sign, q_exp);
    }
    decimalFNZ_64x64(sign, q_exp, coeff, 0)
}

// Decode a `D128` from a 64-bit DPD-encoded decimal64 value, its bit pattern
// taken as one 64-bit word, mirroring the seam of `d128_from_bid64`.
pub(crate) fn d128_from_dpd64(dpd64: i64) -> D128 {
    dpd64Decode(dpd64)
}
