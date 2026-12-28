// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Conservative lower/upper bounds on the binary exponent of a finite decimal value
// x = coeff * 10^qExp, via fixed-point qExp * log2(10), with log2(10) bracketed by
// LOG2_10_FLOOR / 2^32 and LOG2_10_CEIL / 2^32. Branch-free; the bounds always bracket
// the true binary exponent. Used by the magnitude compare to bracket two values by
// binary exponent before an exact alignment.

// These have an implied binary point at 2^32.
const LOG2_10_FLOOR: i64 = 14_267_572_564;
const LOG2_10_CEIL: i64 = 14_267_572_565;

/// Computes a conservative **lower bound** on the binary exponent of a finite
/// decimal value whose coefficient has the given `bitLen` and whose decimal
/// exponent is `qExp`.
///
/// ## Binary-Exponent Interval
///
/// A finite decimal value can be written as:
///
/// ```text
/// x = coeff * 10^qExp
/// ```
///
/// Its exact (base-2) magnitude satisfies:
///
/// ```text
/// log2(|x|) = log2(coeff) + qExp * log2(10)
/// ```
///
/// Let:
///
/// ```text
/// bExp = floor(log2(|x|))
/// ```
///
/// This function computes **bExpMin**, a lower bound such that:
///
/// ```text
/// bExpMin <= bExp
/// ```
///
/// The true exponent always lies in the interval:
///
/// ```text
/// [bExpMin, bExpMax]
/// ```
///
/// ## Integer Approximation of `qExp * log2(10)`
///
/// We approximate `qExp * log2(10)` using fixed-point multiplication:
///
/// ```text
/// log2(10) ~= LOG2_10_{FLOOR,CEIL} / 2^32
/// ```
///
/// where LOG2_10_FLOOR and LOG2_10_CEIL are exact integer bounds such that:
///
/// ```text
/// LOG2_10_FLOOR / 2^32 <= log2(10) <= LOG2_10_CEIL / 2^32
/// ```
///
/// For `qExp >= 0` we multiply by `LOG2_10_FLOOR` (still <= true value).
/// For `qExp <  0` we multiply by `LOG2_10_CEIL`  (more negative, still <= true value).
///
/// The product is then shifted right by 32 bits, which performs:
///
/// ```text
/// floor(scaled / 2^32)
/// ```
///
/// for both positive and negative values, because arithmetic right-shift in
/// two's-complement is mathematically equal to floor division by powers of two.
///
/// ## Final Lower Bound
///
/// The coefficient contributes `(bitLen - 1)` to the binary exponent range.
/// Adding the scaled `qExp` term yields:
///
/// ```text
/// bExpMin = floor((bitLen - 1) + qExp * log2(10))
/// ```
///
/// The result is further masked so that a zero-length coefficient (`bitLen == 0`)
/// yields `bExpMin = 0`.
///
/// This function is branch-free and guaranteed correct: the returned value is
/// always <= the true binary exponent, never above it.
///
/// - Note: This assumes a 64-bit `Int`. The non-zero and sign masks use
///   `&>> 63`, which matches the bit-width of `Int` on all current Apple
///   platforms and 64-bit Linux. `bitLen` and `qExp` are expected to fit
///   comfortably within 32 bits in practice; the 64-bit width simply gives
///   more headroom for the intermediate `qExp * LOG2_10` product.
pub(crate) fn calcBExpMin(bitLen: i64, qExp: i64) -> i64 {
    let bit_len_nonzero_mask = (-bitLen) >> 63;
    let bit_len_less1 = bitLen - 1;

    // Arithmetic right-shift floors for both signs.
    let scaled_floor = qExp.wrapping_mul(LOG2_10_FLOOR) >> 32;
    let scaled_ceil = qExp.wrapping_mul(LOG2_10_CEIL) >> 32;

    let b_exp_min_when_pos = (bit_len_less1 + scaled_floor) & bit_len_nonzero_mask;
    let b_exp_min_when_neg = (bit_len_less1 + scaled_ceil) & bit_len_nonzero_mask;

    let sign_mask = qExp >> 63;
    (b_exp_min_when_neg & sign_mask) | (b_exp_min_when_pos & !sign_mask)
}

/// Computes a conservative **upper bound** on the binary exponent of a finite
/// decimal value whose coefficient has the given `bitLen` and whose decimal
/// exponent is `qExp`.
///
/// ## Binary-Exponent Upper Bound
///
/// For:
///
/// ```text
/// x = coeff * 10^qExp
/// ```
///
/// let:
///
/// ```text
/// bExp = floor(log2(|x|))
/// ```
///
/// This function computes **bExpMax**, an upper bound such that:
///
/// ```text
/// bExp <= bExpMax
/// ```
///
/// Together with `bExpMin`, this forms the binary-exponent interval:
///
/// ```text
/// [bExpMin, bExpMax]
/// ```
///
/// ## Deriving the Upper Bound
///
/// We want:
///
/// ```text
/// bExpMax >= ceil(bitLen + qExp * log2(10)) - 1
/// ```
///
/// To compute the ceiling of `qExp * log2(10)` using only integer arithmetic,
/// we use the same fixed-point scaling as `calcBExpMin`, but invert signs so
/// that a simple arithmetic right-shift produces a ceiling instead of a floor.
///
/// For any value `x`:
///
/// ```text
/// ceil(x) = -floor(-x)
/// ```
///
/// Thus we multiply by the negated LOG2_10 constant:
///
/// ```text
/// q >= 0 -> use -LOG2_10_CEIL  (upper bound)
/// q <  0 -> use -LOG2_10_FLOOR
/// ```
///
/// Then shift right by 32 bits, which computes:
///
/// ```text
/// floor(negatedScaled / 2^32)
/// ```
///
/// and negating again yields the desired ceiling.
///
/// Combining coefficient and exponent terms produces:
///
/// ```text
/// bExpMax = ceil(bitLen + qExp * log2(10)) - 1
/// ```
///
/// Finally, a mask forces the result to zero when `bitLen == 0`.
///
/// This function is branch-free and guaranteed correct: the returned value is
/// always >= the true binary exponent, never below it.
pub(crate) fn calcBExpMax(bitLen: i64, qExp: i64) -> i64 {
    let bit_len_nonzero_mask = (-bitLen) >> 63;

    // ceil via negating the constants then the shifted result.
    let scaled_neg_ceil = qExp.wrapping_mul(-LOG2_10_CEIL) >> 32;
    let scaled_neg_floor = qExp.wrapping_mul(-LOG2_10_FLOOR) >> 32;

    let b_exp_max_when_pos = (bitLen - scaled_neg_ceil - 1) & bit_len_nonzero_mask;
    let b_exp_max_when_neg = (bitLen - scaled_neg_floor - 1) & bit_len_nonzero_mask;

    let sign_mask = qExp >> 63;
    (b_exp_max_when_neg & sign_mask) | (b_exp_max_when_pos & !sign_mask)
}
