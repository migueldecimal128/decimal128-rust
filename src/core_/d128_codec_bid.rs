// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// BID (Binary Integer Decimal) encode/decode for decimal128, plus a decimal64-BID
// decode (d128_from_bid64).
//
// Unlike DPD, BID stores the coefficient as a plain
// binary integer in the trailing significand T, with the top 3 coefficient
// bits encoded in the G combination field. There is no declet encoding.
//
// 128-bit BID layout (IEEE 754-2019 Section 3.5.2):
//   bit 127:    sign
//   bits 126..110: 17-bit G combination field (encodes biased exponent + top
//                  3 bits of coefficient, or non-finite tag)
//   bits 109..0:  110-bit trailing significand T
//
// Combination field encoding:
//   G[0:1]  = 00,01,10        Case A: exponent MSBs in G[0:9], MSD bits in G[10:12]
//   G[0:3]  = 1100,1101,1110  Case B: exponent MSBs in G[2:11], MSD bits = 100<G12>
//   G[0:4]  = 11110           Infinity
//   G[0:4]  = 11111           NaN (G[5] = signaling flag)

use super::*;
use crate::primitive::*;

const QTINY_NEG_6176: i64 = -6176;
const QMAX_6111: i64 = 6111;

// 10^34 - 1 (34 nines), hi/lo.
const COEFF_MAX_HI: i64 = 0x0001_ED09_BEAD_87C0;
const COEFF_MAX_LO: i64 = 0x378D_8E63_FFFF_FFFF;
// 10^33 - 1 (33 nines), hi/lo.
const PAYLOAD_MAX_HI: i64 = 0x0000_314D_C644_8D93;
const PAYLOAD_MAX_LO: i64 = 0x38C1_5B09_FFFF_FFFF;

// decimal64 canonical maxima, each fitting one 64-bit word.
const COEFF64_MAX: i64 = 9_999_999_999_999_999; // 10^16 - 1
const PAYLOAD64_MAX: i64 = 999_999_999_999_999; // 10^15 - 1

/// Encodes a `D128` value into its 128-bit BID representation.
///
/// The high 64 bits hold the sign, 17-bit combination field G, and upper 46 bits
/// of the 110-bit trailing significand T. The low 64 bits hold the lower 64 bits
/// of T.
pub(crate) fn bid128Encode(d: D128) -> U128 {
    let coeff: U128 = if d128_isFinite(d) {
        d128_u128(d)
    } else if d128_isNaN(d) {
        d128_nanPayload(d)
    } else {
        verify!("", d128_isInfinite(d));
        U128(0)
    };

    let coeff_hi64 = coeff.dw1();
    let most_sig_bits3 = ushr_64_64(coeff_hi64, 110 - 64) & 0x07;
    let sign_combo = encodeSignAndGCombinationFieldBid128(d, most_sig_bits3);
    let significand_hi46 = coeff_hi64 & ((1i64 << (110 - 64)) - 1);
    let bid_hi = sign_combo | significand_hi46;
    let bid_lo = coeff.dw0();
    fromLoHi_128_64x64(bid_lo, bid_hi)
}

/// Encodes the BID-128 sign bit and 17-bit G combination field, returning them
/// positioned in the upper 18 bits of an `i64` (sign in bit 63, G in bits 62..46).
///
/// For finite values, G encodes the biased exponent (14 bits) shifted left by 3
/// and OR'd with the top 3 coefficient bits.
/// For Infinity / NaN, G uses the reserved patterns.
fn encodeSignAndGCombinationFieldBid128(d: D128, mostSigBits3: i64) -> i64 {
    let sign_bit_long = d128_signBit(d) << 63;
    let g_combination_field: i64;
    if d128_isFinite(d) {
        let q_exp = d128_qExp(d);
        verify!("", q_exp >= QTINY_NEG_6176 && q_exp <= QMAX_6111);
        let biased_q_exp = q_exp - QTINY_NEG_6176;
        verify!("", (biased_q_exp & 0x3000) != 0x3000);
        g_combination_field = (biased_q_exp << 3) | mostSigBits3;
    } else if d128_isInfinite(d) {
        g_combination_field = 0b11110 << 12;
    } else {
        verify!("", d128_isNaN(d));
        if d128_isSignaling(d) {
            g_combination_field = 0b111111 << 11;
        } else {
            g_combination_field = 0b111110 << 11;
        }
    }
    sign_bit_long | (g_combination_field << 46)
}

/// Decodes a `D128` from its 128-bit BID encoding (IEEE 754-2019 Section 3.5.2).
///
/// Combination field decoding:
/// G[0:1] = 00,01,10        -- Case A: biased exponent E in G[0:9],
/// coefficient MSD bits in G[10:12]
/// G[0:3] = 1100,1101,1110  -- Case B: biased exponent E in G[2:11],
/// coefficient prefix = 100<G12>
/// G[0:4] = 11110           -- Infinity (lower bits discarded)
/// G[0:4] = 11111           -- NaN; G[5] selects signaling vs quiet,
/// T is the payload
///
/// Non-canonical finite coefficients (those exceeding 10^34 - 1) are treated as
/// zero per the IEEE specification. Non-canonical NaN payloads (>= 10^33) are
/// zeroed by `D128.nan`.
pub(crate) fn bid128Decode(bidHi: i64, bidLo: i64) -> D128 {
    let bias = 6176;
    let w5 = 17;
    let t = 110;

    let sign = ushr_64_64(bidHi, 63) != 0;
    let combination = ushr_64_64(bidHi, t - 64) & 0x1FFFF;
    let coeff_t_hi = bidHi & ((1i64 << (t - 64)) - 1);

    let top2 = combination >> (w5 - 2);
    let top4 = combination >> (w5 - 4);
    let top5 = combination >> (w5 - 5);

    let coeff_hi_prefix: i64;
    let q_exp: i64;

    if top2 != 0b11 {
        let biased_exponent_e = combination >> 3;
        q_exp = biased_exponent_e - bias;
        coeff_hi_prefix = combination & 0x07;
    } else if top4 != 0b1111 {
        let biased_exponent_e = (combination >> 1) & ((1 << 14) - 1);
        q_exp = biased_exponent_e - bias;
        coeff_hi_prefix = 8 + (combination & 1);
    } else if top5 == 0b11110 {
        return d128_infinity(sign);
    } else {
        verify!("", top5 == 0b11111);
        let is_signaling = ((combination >> (w5 - 6)) & 1) != 0;
        let payload_canon_lo: i64;
        let payload_canon_hi: i64;
        if ucmp_int_64x64(coeff_t_hi, PAYLOAD_MAX_HI) > 0
            || (coeff_t_hi == PAYLOAD_MAX_HI && ucmp_int_64x64(bidLo, PAYLOAD_MAX_LO) > 0)
        {
            payload_canon_lo = 0;
            payload_canon_hi = 0;
        } else {
            payload_canon_lo = bidLo;
            payload_canon_hi = coeff_t_hi;
        }
        return d128_nan_64x64(sign, is_signaling, payload_canon_lo, payload_canon_hi);
    }

    let dw1_bits = (coeff_hi_prefix << (t - 64)) | coeff_t_hi;
    let dw0_bits = bidLo;

    // Non-canonical finite coefficient (> 10^34 - 1) is treated as zero.
    if isZero_bool_128(dw0_bits, dw1_bits)
        || ucmp_int_64x64(dw1_bits, COEFF_MAX_HI) > 0
        || (dw1_bits == COEFF_MAX_HI && ucmp_int_64x64(dw0_bits, COEFF_MAX_LO) > 0)
    {
        return d128_zero(sign, q_exp);
    }
    decimalFNZ_64x64(sign, q_exp, dw0_bits, dw1_bits)
}

// Decode a D128 from a 128-bit BID-encoded value.
pub(crate) fn d128_from_bid128(bid: U128) -> D128 {
    bid128Decode(bid.dw1(), bid.dw0())
}

/// Encode this `D128` into a 128-bit BID-encoded value.
pub(crate) fn d128_to_bid128(x: D128) -> U128 {
    bid128Encode(x)
}

// Decodes a `D128` from a 64-bit BID-encoded decimal64 value (IEEE 754-2019
// Section 3.5.2). Every decimal64 value is a strict subset of decimal128, so this decode
// is exact and lossless -- there is no rounding, no context, and no signaling. The
// coefficient (<= 16 digits, < 2^54) and NaN payload (<= 15 digits) each fit in a
// single 64-bit word, so unlike `bid128Decode` this is entirely single-word.
//
// Non-canonical finite coefficients (those exceeding 10^16 - 1) are treated as
// zero per the IEEE specification. Non-canonical NaN payloads (>= 10^15) are
// canonicalized to zero.
pub(crate) fn bid64Decode(bid64: i64) -> D128 {
    let bias = 398;
    let w5 = 13; // combination field width
    let t = 50; // trailing significand width

    let sign = ushr_64_64(bid64, 63) != 0;
    let combination = ushr_64_64(bid64, t) & 0x1FFF;
    let coeff_t = bid64 & ((1i64 << t) - 1); // lower 50 bits of T

    let top2 = combination >> (w5 - 2);
    let top4 = combination >> (w5 - 4);
    let top5 = combination >> (w5 - 5);

    let coeff_prefix: i64;
    let q_exp: i64;

    if top2 != 0b11 {
        // Case A: biased exponent in top 10 bits, coeff prefix in low 3 bits.
        let biased_exponent_e = combination >> 3;
        q_exp = biased_exponent_e - bias;
        coeff_prefix = combination & 0x07;
    } else if top4 != 0b1111 {
        // Case B: biased exponent in middle 10 bits, coeff prefix = 8 + low bit.
        let biased_exponent_e = (combination >> 1) & ((1 << 10) - 1);
        q_exp = biased_exponent_e - bias;
        coeff_prefix = 8 + (combination & 1);
    } else if top5 == 0b11110 {
        return d128_infinity(sign);
    } else {
        verify!("", top5 == 0b11111);
        let is_signaling = ((combination >> (w5 - 6)) & 1) != 0;
        let payload_canon: i64 = if ucmp_int_64x64(coeff_t, PAYLOAD64_MAX) > 0 {
            0
        } else {
            coeff_t
        };
        return d128_nan_64x64(sign, is_signaling, payload_canon, 0);
    }

    // Finite: coefficient = prefix (bits 53..50) | T; fits one word, upper word 0.
    let coeff = (coeff_prefix << t) | coeff_t;

    // Non-canonical finite coefficient (> 10^16 - 1) is treated as zero.
    if coeff == 0 || ucmp_int_64x64(coeff, COEFF64_MAX) > 0 {
        return d128_zero(sign, q_exp);
    }
    decimalFNZ_64x64(sign, q_exp, coeff, 0)
}

// Decode a `D128` from a 64-bit BID-encoded decimal64 value, its bit pattern
// taken as one 64-bit word, mirroring the seam of `d128_from_bid128`.
pub(crate) fn d128_from_bid64(bid64: i64) -> D128 {
    bid64Decode(bid64)
}
