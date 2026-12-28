// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The Core divPow10 dispatch: divide a 128- or 256-bit coefficient by 10^pow10,
// returning the quotient and a classified residue. pow10 == 1 uses the divide-by-10
// magic; otherwise a single reciprocal-multiply kernel serves the q128res reductions of
// 128-, 192- and 256-bit dividends (D45/D47/D52). The Barrett q256res chunk loop runs
// only when the quotient is wider than 128 bits (more than 34 digits).

use super::residue::{
    residueFromDecadeWithDigitLen_128, residueFromDecadeWithDigitLen_256, residueMerge,
};
use crate::primitive::{
    BARRETT_POW10_MAX, Quot128Residue, Quot256Residue, RESIDUE_EXACT, RESIDUE_LT_HALF, U128, U256,
    bitLen_int_256, digitLen_int_128, digitLen_int_256, div1e1_q128res_128_magic,
    divPow10_q128res_128_barrett, divPow10_q128res_128_recipmul, divPow10_q128res_192_recipmul,
    divPow10_q128res_256_recipmul, divPow10_q256res_256_barrett, fromLoHi_128_64x64,
    isZero_bool_128,
};
use crate::verify::impossible;

/// x / 10^pow10 with the residue of the discarded digits. Tolerant entry point:
/// pow10 in 0...13000, in any relation to digitLen(x).
pub(crate) fn div_128_pow10_checked_q128res(x: U128, pow10: i64) -> Quot128Residue {
    verify!("", pow10 >= 0 && pow10 <= 13000);
    if pow10 == 0 {
        return Quot128Residue::from_quot(x, RESIDUE_EXACT);
    }
    let digit_len = digitLen_int_128(x.dw0(), x.dw1());
    if pow10 < digit_len {
        return div_128_pow10_q128res(x, pow10);
    }
    let residue: i64 = if pow10 > digit_len {
        if digit_len > 0 {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        }
    } else {
        // pow10 == digitLen
        residueFromDecadeWithDigitLen_128(x.dw0(), x.dw1(), digit_len)
    };
    Quot128Residue::from_quot(U128(0), residue)
}

/// x / 10^pow10 with the residue of the discarded digits. Requires 1 <= pow10 <
/// digitLen(x).
pub(crate) fn div_128_pow10_q128res(x: U128, pow10: i64) -> Quot128Residue {
    verify!("", pow10 >= 1 && pow10 < digitLen_int_128(x.dw0(), x.dw1()));
    // A single reciprocal-multiply kernel covers pow10 2..38 uniformly,
    // replacing the former barrett/direct/rrmp10 three-way split (a win or
    // break-even at every pow10 on both arm64 and x86, and it closes the 37/38
    // gap the rrmp10 path could not reach). pow10 == 1 keeps the divide-by-10
    // magic: divisor 10 collapses the residue to a single-digit lookup, which
    // the generic kernel cannot match at runtime pow10.
    if pow10 == 1 {
        return div1e1_q128res_128_magic(x.dw0(), x.dw1());
    }
    divPow10_q128res_128_recipmul(x.dw0(), x.dw1(), pow10)
}

pub(crate) fn div_256_pow10_checked_q256res(x: U256, pow10: i64) -> Quot256Residue {
    // qExp range is larger for fma, e.g. (6000 + 6000) - -6000.
    verify!("", pow10 >= 0 && pow10 <= 19000);
    if pow10 == 0 {
        return Quot256Residue::from_quot(x, RESIDUE_EXACT);
    }
    let digit_len = digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
    if pow10 < digit_len {
        // Fits-128 fast path: when the quotient fits 128 bits, one single-shot
        // recipmul (q128res) beats the multi-chunk Barrett loop; widen its
        // 128-bit quotient into Quot256Residue with a zero high half.
        if digit_len - pow10 <= 34 {
            let qr = div_256_pow10_q128res(x, pow10);
            return Quot256Residue::from_quot(U256::new(qr.quotDw0, qr.quotDw1, 0, 0), qr.residue);
        }
        return div_256_pow10_q256res(x, pow10);
    }
    let residue: i64 = if pow10 > digit_len {
        if digit_len > 0 {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        }
    } else {
        // pow10 == digitLen
        residueFromDecadeWithDigitLen_256(x, digit_len)
    };
    Quot256Residue::from_quot(U256::zero(), residue)
}

// currently only used by AddWide
#[inline(always)]
pub(crate) fn div_256_pow10_q256res(x: U256, pow10: i64) -> Quot256Residue {
    let mut pow10_remaining = pow10;
    let mut total_residue = RESIDUE_EXACT;
    let mut quotient = x;
    while pow10_remaining > 0 && !isZero_bool_128(quotient.dw2, quotient.dw3) {
        let chunk = pow10_remaining.min(BARRETT_POW10_MAX);
        let qr = divPow10_q256res_256_barrett(
            quotient.dw0,
            quotient.dw1,
            quotient.dw2,
            quotient.dw3,
            chunk,
        );
        let quot = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        total_residue = residueMerge(qr.residue, total_residue);
        quotient = quot;
        pow10_remaining -= chunk;
    }
    while pow10_remaining > 0 {
        verify!("", isZero_bool_128(quotient.dw2, quotient.dw3));
        let chunk = pow10_remaining.min(BARRETT_POW10_MAX);
        let qr = divPow10_q128res_128_barrett(quotient.dw0, quotient.dw1, chunk);
        total_residue = residueMerge(qr.residue, total_residue);
        quotient = U256::new(qr.quotDw0, qr.quotDw1, 0, 0);
        pow10_remaining -= chunk;
    }
    Quot256Residue::from_quot(quotient, total_residue)
}

pub(crate) fn div_256_pow10_q128res(x: U256, pow10: i64) -> Quot128Residue {
    if pow10 == 0 {
        if !isZero_bool_128(x.dw2, x.dw3) {
            impossible("div_256_pow10_q128res: pow10 == 0 quotient overflows U128");
        }
        return Quot128Residue::new(x.dw0, x.dw1, RESIDUE_EXACT);
    }
    if isZero_bool_128(x.dw2, x.dw3) {
        return div_128_pow10_q128res(fromLoHi_128_64x64(x.dw0, x.dw1), pow10);
    }
    // 3x3 fast path: when the stripped dividend A = x>>(pow10-1) fits 3 limbs
    // (A < 2^191) the reciprocal also fits 3 limbs, so the recip multiply is a
    // 192x192 comba -- 9 macs vs the 4x4's 16 (DivPow10RecipMul192WorkOrder.md).
    // aBits(A) = bitLen(x)-(pow10-1), so A < 2^191  <=>  bitLen(x) <= 190 + pow10.
    if bitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3) <= 190 + pow10 {
        return divPow10_q128res_192_recipmul(x.dw0, x.dw1, x.dw2, x.dw3, pow10);
    }
    // A single reciprocal-multiply kernel (D47) covers the whole 256-bit-dividend
    // q128res range pow10 1..77, replacing the former barrett(<=13)/barrett-loop(>13)
    // split. It is flat in k where the barrett-loop grew with k, so it is a win
    // across the range (and retires the rrmp10-256 machinery). Mirrors the 128-bit
    // recipmul collapse (D45).
    divPow10_q128res_256_recipmul(x.dw0, x.dw1, x.dw2, x.dw3, pow10)
}
