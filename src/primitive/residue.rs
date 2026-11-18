// A residue classifies the remainder discarded by a truncating operation,
// relative to half an ulp of the kept result (D17):
//
//   RESIDUE_EXACT   (0) — remainder == 0
//   RESIDUE_LT_HALF (1) — 0 < 2·remainder < divisor
//   RESIDUE_HALF    (2) — 2·remainder == divisor
//   RESIDUE_GT_HALF (3) — 2·remainder > divisor
//
// Encoding: bit 1 is the round bit (≥ half), bit 0 is the sticky bit —
// `residue = (round << 1) | sticky` — the universal IEEE round/sticky pair. A
// residue is a 2-bit value carried in an Int, a bit bucket like the dwords.

use super::primitive_tables::{pow10_128_dw0, pow10_128_dw1};
use super::tier0::{ucmp_int_64x64, ushr_64_64};
use super::u128_arith::{cmp_int_128x128, isZero_bool_128, shl_128_128};

pub(crate) type Residue = i64;

pub(crate) const RESIDUE_EXACT: Residue = 0;
pub(crate) const RESIDUE_LT_HALF: Residue = 1;
pub(crate) const RESIDUE_HALF: Residue = 2;
pub(crate) const RESIDUE_GT_HALF: Residue = 3;

/// Debug spelling of a residue value.
pub(crate) fn residueName(residue: Residue) -> &'static str {
    if residue == 0 {
        "EXACT"
    } else if residue == 1 {
        "LT_HALF"
    } else if residue == 2 {
        "HALF"
    } else if residue == 3 {
        "GT_HALF"
    } else {
        "<<< INVALID RESIDUE >>>"
    }
}

// Residue of a single discarded decimal digit: 0 → EXACT, 1–4 → LT_HALF,
// 5 → HALF, 6–9 → GT_HALF, packed two bits per digit.
const DIGIT_MAP: i64 = 0b11_11_11_11_10_01_01_01_01_00;

/// Residue of a single discarded decimal digit: 0 -> EXACT, 1-4 -> LT_HALF, 5
/// -> HALF, 6-9 -> GT_HALF.
#[inline(always)]
pub(crate) fn residueFromDecimalDigit(digit: i64) -> Residue {
    verify!("", digit < 10);
    (DIGIT_MAP >> (digit << 1)) & 3
}

// Residue of the remainder of a truncating division (D42). The _pow10 forms
// look up the 10^pow10 divisor; the _divisor forms take an arbitrary divisor.

/// Residue of the remainder of a truncating division. The divPow10 kernels
/// classify in place and return Quot*Residue directly (the D17 shape). The
/// _pow10 forms look up the 10^pow10 divisor; the _divisor forms take an
/// arbitrary divisor (also used by Core's general-division residue).
pub(crate) fn residueFromRemainderPow10_64(remainder: i64, pow10: i64) -> Residue {
    residueFromRemainderDivisor_64(remainder, pow10_128_dw0(pow10))
}

pub(crate) fn residueFromRemainderDivisor_64(remainder: i64, divisor: i64) -> Residue {
    if ushr_64_64(remainder, 63) == 0 {
        if remainder == 0 {
            return RESIDUE_EXACT;
        }
        let doubled = remainder.wrapping_shl(1);
        // doubled vs divisor: -1 → LT, 0 → HALF, +1 → GT; map LT=1, HALF=2, GT=3
        let c = ucmp_int_64x64(doubled, divisor);
        let ge = (c >= 0) as i64;
        let eq = (c == 0) as i64;
        // round = ge, sticky = !eq  →  LT:0|1=1, HALF:1|0=2, GT:1|1=3
        return (ge << 1) | (1 ^ eq);
    }
    RESIDUE_GT_HALF
}

/// Residue of a 128-bit remainder against 10^pow10.
pub(crate) fn residueFromRemainderPow10_128(remDw0: i64, remDw1: i64, pow10: i64) -> Residue {
    verify!("", pow10 >= 0 && pow10 <= 38);
    residueFromRemainderDivisor_128(remDw0, remDw1, pow10_128_dw0(pow10), pow10_128_dw1(pow10))
}

pub(crate) fn residueFromRemainderDivisor_128(
    remDw0: i64,
    remDw1: i64,
    divDw0: i64,
    divDw1: i64,
) -> Residue {
    if (remDw1 >> 63) == 0 {
        if isZero_bool_128(remDw0, remDw1) {
            return RESIDUE_EXACT;
        }
        let doubled = shl_128_128(remDw0, remDw1, 1);
        let c = cmp_int_128x128(doubled.dw0(), doubled.dw1(), divDw0, divDw1);
        let ge = (c >= 0) as i64;
        let eq = (c == 0) as i64;
        return (ge << 1) | (1 ^ eq);
    }
    RESIDUE_GT_HALF
}
