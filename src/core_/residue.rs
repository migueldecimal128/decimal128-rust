// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// A residue classifies the remainder discarded by a truncating operation, relative to
// half an ulp of the kept result (D17):
//   RESIDUE_EXACT   (0) -- remainder == 0
//   RESIDUE_LT_HALF (1) -- 0 < 2*remainder < divisor
//   RESIDUE_HALF    (2) -- 2*remainder == divisor
//   RESIDUE_GT_HALF (3) -- 2*remainder > divisor
// Encoding: bit 1 is the round bit (>= half), bit 0 is the sticky bit -- residue =
// (round << 1) | sticky. A residue is a plain 2-bit Int defined at the primitive layer
// (no wrapper type). The primitive layer holds the constants and the classifiers over
// 64- and 128-bit remainders; the Core helpers merge residues, map them through
// subtraction, and classify 256-bit remainders and decades. Direction semantics -- what
// a residue means under a rounding mode -- live in Round.

use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_LT_HALF, Residue, U256, cmp_int_128x128,
    isZero_bool_128, pow10_128_dw0, pow10_128_dw1, pow10_256_dw0, pow10_256_dw1, pow10_256_dw2,
    pow10_256_dw3, shl1_256_256, shr_128_128, shr1_256_256,
};

/// Merges two residues from a single quantity (left = the higher-order
/// truncation).
pub(crate) fn residueMerge(leftResidue: Residue, rightResidue: Residue) -> Residue {
    verify!("", ((leftResidue | rightResidue) & !3) == 0);
    // The final & 3 masking is not strictly required.
    (leftResidue | (rightResidue >> 1) | (rightResidue & 1)) & 3
}

/// The residue of the additive inverse (subtraction) of a value.
pub(crate) fn residueSubtractionInverse(residue: Residue) -> Residue {
    verify!("", (residue & !3) == 0);
    // Subtraction inverse map (nybbles, low = index 0):
    //   0->0, 1->3, 2->2, 3->1   = 0x1230
    let inverse_map: i64 = 0x1230;
    (inverse_map >> (residue << 2)) & 0x3
}

/// Residue of a 256-bit remainder against a 256-bit divisor.
pub(crate) fn residueFromRemainderDivisor_256(remainder: U256, divisor: U256) -> Residue {
    if (remainder.dw3 >> 63) == 0 {
        if isZero_bool_128(remainder.dw2 | remainder.dw0, remainder.dw3 | remainder.dw1) {
            return RESIDUE_EXACT;
        }
        let doubled = shl1_256_256(remainder.dw0, remainder.dw1, remainder.dw2, remainder.dw3);
        // doubled vs divisor: LT=1, HALF=2, GT=3.
        let ge = (doubled >= divisor) as i64;
        let eq = (doubled == divisor) as i64;
        return (ge << 1) | (1 ^ eq);
    }
    RESIDUE_GT_HALF
}

/// Residue of truncating an entire decade (all digitLen digits) from a value.
pub(crate) fn residueFromDecadeWithDigitLen_128(dw0: i64, dw1: i64, digitLen: i64) -> Residue {
    // Cannot merge with residueFromRemainderDivisor_128: digitLen could be 39
    // but 10^39 does not fit in 128 bits.
    if digitLen >= 0 && digitLen <= 38 {
        let half_pow10 = shr_128_128(pow10_128_dw0(digitLen), pow10_128_dw1(digitLen), 1);
        let c = cmp_int_128x128(dw0, dw1, half_pow10.dw0(), half_pow10.dw1());
        let ge = (c >= 0) as i64;
        let eq = (c == 0) as i64;
        return (ge << 1) | (1 ^ eq);
    }
    verify!("", digitLen == 39);
    RESIDUE_LT_HALF
}

pub(crate) fn residueFromDecadeWithDigitLen_256(u256: U256, digitLen: i64) -> Residue {
    if isZero_bool_128(u256.dw2, u256.dw3) {
        verify!("", digitLen >= 0 && digitLen <= 39);
        return residueFromDecadeWithDigitLen_128(u256.dw0, u256.dw1, digitLen);
    }
    if digitLen >= 39 && digitLen <= 77 {
        let i = digitLen - 39;
        let half_pow10 = shr1_256_256(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        );
        let ge = (u256 >= half_pow10) as i64;
        let eq = (u256 == half_pow10) as i64;
        return (ge << 1) | (1 ^ eq);
    }
    crate::verify::impossible("invalid digitLen")
}
