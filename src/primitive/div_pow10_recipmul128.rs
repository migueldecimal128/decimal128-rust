// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Single reciprocal-multiply kernel for x / 10^pow10 (128-bit dividend), pow10 1..38,
// returning the quotient and a classified residue: one 128x128->256 multiply plus a
// shift, uniform across the whole range. Backs the Core divPow10 dispatch for
// pow10 >= 2 (pow10 == 1 keeps the divide-by-10 magic). M = ceil(2^S / 5^k) with
// S = S128 + 128: multiplying the 2^(k-1)-stripped dividend by M and shifting right by
// S yields 2*(x / 10^k) -- stripping one bit short of 2^k deliberately keeps the
// half-ulp bit as the LSB. Both tables are 1-based (index 0 unused).
//
// In Rust: native u128 is permitted inside primitive bodies (CrossPlatformArchitecture.md
// Section 4.6).

use super::quot128_residue::Quot128Residue;
use super::residue::{RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_HALF, RESIDUE_LT_HALF, Residue};
use super::u128::U128;
use super::u256_mul::mul_256_128x128;
use crate::verify::impossible;

static RMP10_128_M: [u128; 39] = [
    0, // index 0 unused (pow10 is 1-based)
    272225893536750770770699685945414569165,
    54445178707350154154139937189082913833,
    87112285931760246646623899502532662133,
    69689828745408197317299119602026129707,
    27875931498163278926919647840810451883,
    5575186299632655785383929568162090377,
    2230074519853062314153571827264836151,
    1784059615882449851322857461811868921,
    1427247692705959881058285969449495137,
    570899077082383952423314387779798055,
    114179815416476790484662877555959611,
    91343852333181432387730302044767689,
    73075081866545145910184241635814151,
    29230032746618058364073696654325661,
    23384026197294446691258957323460529,
    2338402619729444669125895732346053,
    3741444191567111470601433171753685,
    748288838313422294120286634350737,
    2394524282602951341184917229922359,
    59863107065073783529622930748059,
    191561942608236107294793378393789,
    153249554086588885835834702715031,
    61299821634635554334333881086013,
    24519928653854221733733552434405,
    4903985730770844346746710486881,
    3923188584616675477397368389505,
    784637716923335095479473677901,
    627710173538668076383578942321,
    502168138830934461106863153857,
    803469022129495137770981046171,
    321387608851798055108392418469,
    32138760885179805510839241847,
    51422017416287688817342786955,
    10284403483257537763468557391,
    8227522786606030210774845913,
    13164036458569648337239753461,
    5265614583427859334895901385,
    1053122916685571866979180277,
];

static RMP10_128_S128: [u8; 39] = [
    0, 2, 2, 5, 7, 8, 8, 9, 11, 13, 14, 14, 16, 18, 19, 21, 20, 23, 23, 27, 24, 28, 30, 31, 32, 32,
    34, 34, 36, 38, 41, 42, 41, 44, 44, 46, 49, 50, 50,
];

// Dword accessors over the RMP10_128_M table; dw0/dw1 are the low/high 64 bits
// of the 5^k reciprocal M. Mirrors rmp10_256_dw*.
#[inline(always)]
fn rmp10_128_dw0(k: i64) -> i64 {
    RMP10_128_M[k as usize] as i64
}
#[inline(always)]
fn rmp10_128_dw1(k: i64) -> i64 {
    (RMP10_128_M[k as usize] >> 64) as i64
}

/// Single reciprocal-multiply kernel for x / 10^pow10 (128-bit dividend), pow10
/// 1..38, returning the quotient and the classified residue. One 128*128->256
/// multiply plus a shift, uniform across the whole range. Backs Core's divPow10
/// dispatch for pow10 >= 2 (pow10 == 1 keeps the divide-by-10 magic).
pub(crate) fn divPow10_q128res_128_recipmul(xDw0: i64, xDw1: i64, pow10: i64) -> Quot128Residue {
    if pow10 > 0 && pow10 <= 38 {
        let m =
            ((rmp10_128_dw1(pow10) as u64 as u128) << 64) | (rmp10_128_dw0(pow10) as u64 as u128);
        let s128 = RMP10_128_S128[pow10 as usize] as u32; // = S - 128

        let x = ((xDw1 as u64 as u128) << 64) | (xDw0 as u64 as u128);

        // Strip k-1 low bits (the 2^(k-1) factor of 10^k); track them as sticky.
        let strip = (pow10 - 1) as u32;
        let dividend_alfa = x >> strip;
        let alfa_mask = (1u128 << strip) - 1;
        let sticky_alfa = (x & alfa_mask) != 0;

        // Multiply the stripped dividend by the 5^k reciprocal -> 256-bit product.
        let p = mul_256_128x128(
            dividend_alfa as i64,
            (dividend_alfa >> 64) as i64,
            m as i64,
            (m >> 64) as i64,
        );
        let p_high = p.hi();
        let p_low = p.lo();

        // quotPlusRound = prod >> S; q = quotPlusRound >> 1; round bit is the LSB.
        let quot_plus_round = p_high >> s128;
        let q = quot_plus_round >> 1;
        let round_bit = (quot_plus_round & 1) != 0;

        // stickyBeta = (prod mod 2^S) >= M, without a 256-bit compare.
        let high_frac = p_high & ((1u128 << s128) - 1);
        let sticky_beta = (high_frac != 0) || (p_low >= m);

        let sticky = sticky_alfa || sticky_beta;

        let residue: Residue = if round_bit && sticky {
            RESIDUE_GT_HALF
        } else if round_bit {
            RESIDUE_HALF
        } else if sticky {
            RESIDUE_LT_HALF
        } else {
            RESIDUE_EXACT
        };

        return Quot128Residue::from_quot(U128(q), residue);
    }
    impossible("why am I here?")
}
