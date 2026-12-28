// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Trailing-zero decimal-digit stripping (D18, relocated by D20): strips up to
// maxToStrip trailing zero digits from a nonzero c. Bulk removal goes through the
// exact-remainder Barrett pow10 unit in chunks of BARRETT_POW10_MAX; a nonzero
// remainder ends the bulk phase and the dword tail helper finishes the job. The
// trailing-zero count is platform-local (D21).

use super::div_pow10_barrett::{BARRETT_POW10_MAX, divPow10_q128r64_128_barrett};
use super::mul_pow10::mulPow10_128_128_typed;
use super::primitive_tables::pow10_128_dw0;
use super::stripped128_strip_count::Stripped128StripCount;
use super::u128_arith::{add_128_128x128, fromLoHi_128_64x64};

/// Strips up to `maxToStrip` trailing zero decimal digits from `c`
/// (D18 shape). Bulk removal goes through the
/// exact-remainder Barrett pow10 unit in chunks of BARRETT_POW10_MAX;
/// a nonzero remainder ends the bulk phase and the dword tail helper
/// finishes the job.
pub(crate) fn strip_s128sc_128(cDw0: i64, cDw1: i64, maxToStrip: i64) -> Stripped128StripCount {
    verify!("", (cDw0 | cDw1) != 0);
    let mut stripped128 = fromLoHi_128_64x64(cDw0, cDw1);
    let mut remaining = maxToStrip;
    let mut strip_count_128: i64 = 0;
    loop {
        // dw0's trailing-zero count is 64 when dw0 == 0; that exceeds
        // BARRETT_POW10_MAX, so the chunk computation below is unaffected.
        let ntz_bits = (stripped128.dw0() as u64).trailing_zeros() as i64;
        if ntz_bits == 0 || remaining == 0 {
            return Stripped128StripCount::from_stripped(stripped128, strip_count_128);
        }
        let chunk = ntz_bits.min(remaining).min(BARRETT_POW10_MAX);
        let qr = divPow10_q128r64_128_barrett(stripped128.dw0(), stripped128.dw1(), chunk);
        let q = fromLoHi_128_64x64(qr.quotDw0, qr.quotDw1);
        let rem = qr.remDw0 as u64;
        if rem != 0 {
            let (stripped64, strip_count_64) = u64StripTrailingZeroDigits(rem, remaining);
            let scaled = mulPow10_128_128_typed(q, chunk - strip_count_64);
            let stripped = add_128_128x128(scaled.dw0(), scaled.dw1(), stripped64 as i64, 0);
            let strip_count = strip_count_128 + strip_count_64;
            return Stripped128StripCount::from_stripped(stripped, strip_count);
        }
        stripped128 = q;
        strip_count_128 += chunk;
        remaining -= chunk;
    }
}

/// Strips up to maxToStrip trailing zero digits from a single dword (< 10^14),
/// descending by powers of two; returns the stripped value and the count.
fn u64StripTrailingZeroDigits(dw: u64, maxToStrip: i64) -> (u64, i64) {
    verify!("", dw != 0);
    verify!("", dw < pow10_128_dw0(14) as u64);
    let mut t = dw;
    let mut ntz_bits = dw.trailing_zeros() as i64;
    let mut limit = maxToStrip;
    let mut ntzd: i64 = 0;

    if ntz_bits >= 8 && limit >= 8 && t >= 100_000_000 && t % 100_000_000 == 0 {
        t /= 100_000_000;
        ntz_bits = t.trailing_zeros() as i64;
        limit -= 8;
        ntzd += 8;
    }
    if ntz_bits >= 4 && limit >= 4 && t >= 10_000 && t % 10_000 == 0 {
        t /= 10_000;
        ntz_bits = t.trailing_zeros() as i64;
        limit -= 4;
        ntzd += 4;
    }
    if ntz_bits >= 2 && limit >= 2 && t >= 100 && t % 100 == 0 {
        t /= 100;
        ntz_bits = t.trailing_zeros() as i64;
        limit -= 2;
        ntzd += 2;
    }
    if ntz_bits >= 1 && limit >= 1 && t >= 10 && t % 10 == 0 {
        t /= 10;
        ntzd += 1;
    }
    (t, ntzd)
}
