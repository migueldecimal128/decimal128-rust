// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// 256-bit division dispatch: fast paths for narrow divisors and narrow dividends,
// otherwise Moller-Granlund reciprocal division (U256DivMG). The divider behind the
// D128 divide (u256DivResidue_128) and the sqrt wide-quotient consumer.

use super::u256_div_mg::{div_256_128_q128r128_mg, div_256_128_q256r128_mg};
use crate::primitive::{
    Quot128Rem128, Quot128Residue, Quot256Rem128, U128, U256, cmp_int_128x128,
    divRem_q128r64_192x64, divRem_q128r128_128x128, divRem_q256r64_256x64, isZero_bool_128,
    residueFromRemainderDivisor_128,
};

/// Returns `(x / y, x % y)`.
pub(crate) fn u256DivRem128(x: U256, y: U128) -> Quot256Rem128 {
    // Divisor fits in 64 bits: delegate to the 64-bit-divisor path.
    if (y.0 >> 64) == 0 {
        let qr = divRem_q256r64_256x64(x.dw0, x.dw1, x.dw2, x.dw3, y.dw0());
        return Quot256Rem128::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3, qr.remDw0, 0);
    }

    // x fits in 128 bits — one 128/128 divide.
    if isZero_bool_128(x.dw2, x.dw3) {
        if cmp_int_128x128(x.dw0, x.dw1, y.dw0(), y.dw1()) < 0 {
            return Quot256Rem128::new(0, 0, 0, 0, x.dw0, x.dw1);
        }
        let qr = divRem_q128r128_128x128(x.dw0, x.dw1, y.dw0(), y.dw1());
        return Quot256Rem128::new(qr.quotDw0, qr.quotDw1, 0, 0, qr.remDw0, qr.remDw1);
    }

    // x > 2^128 and y > 2^64: Möller–Granlund reciprocal divide, full quotient
    // (the sqrt caller consumes the whole U256 quotient; the <=128-bit
    // divide path is intercepted earlier in u256DivRem_128).
    div_256_128_q256r128_mg(x, y)
}

pub(crate) fn u256DivRem_128(x: U256, y: U128) -> Quot128Rem128 {
    // The D128 divide path (quotient <= 128 bits by contract) routes a one-word
    // divisor through the 192/64 primitive (D54) and its class-N case
    // (x > 2^128, y > 2^64) through the branch-light 2-step M&G divide;
    // sqrt reaches the wide-quotient loop via u256DivRem128 directly.
    if (y.0 >> 64) == 0 {
        // The 128-bit quotient bound means x.dw3 == 0 and x.dw2 <u y, so two
        // chained 128/64 steps suffice.
        verify!(
            "quotient exceeds 128 bits",
            x.dw3 == 0 && (x.dw2 as u64) < (y.dw0() as u64)
        );
        let qr = divRem_q128r64_192x64(x.dw0, x.dw1, x.dw2, y.dw0());
        return Quot128Rem128::new(qr.quotDw0, qr.quotDw1, qr.remDw0, 0);
    }
    if !isZero_bool_128(x.dw2, x.dw3) {
        return div_256_128_q128r128_mg(x, y);
    }
    let qr = u256DivRem128(x, y);
    verify!("", (qr.quotDw2 | qr.quotDw3) == 0);
    Quot128Rem128::new(qr.quotDw0, qr.quotDw1, qr.remDw0, qr.remDw1)
}

/// x / y with the residue of the discarded remainder (128-bit divisor; the
/// quotient fits in 128 bits). The divider behind D128 divide.
#[inline(always)]
pub(crate) fn u256DivResidue_128(x: U256, y: U128) -> Quot128Residue {
    let qr = u256DivRem_128(x, y);
    let residue = residueFromRemainderDivisor_128(qr.remDw0, qr.remDw1, y.dw0(), y.dw1());
    Quot128Residue::new(qr.quotDw0, qr.quotDw1, residue)
}
