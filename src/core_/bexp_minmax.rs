// Conservative lower/upper bounds on the binary exponent of a finite decimal
// value `x = coeff * 10^qExp`, via fixed-point `qExp * log2(10)`. Branch-free
// and guaranteed: bExpMin <= true bExp <= bExpMax. Used by the magnitude
// compare's binary-bracket pre-check.

// These have an implied binary point at 2^32.
const LOG2_10_FLOOR: i64 = 14_267_572_564;
const LOG2_10_CEIL: i64 = 14_267_572_565;

/// Lower bound on floor(log2(|coeff * 10^qExp|)). Zero when bitLen == 0.
pub(crate) fn calcBExpMin(bitLen: i64, qExp: i64) -> i64 {
    let bit_len_nonzero_mask = (-bitLen) >> 63;
    let bit_len_less1 = bitLen - 1;

    // Arithmetic right-shift floors for both signs.
    let scaled_floor = qExp.wrapping_mul(LOG2_10_FLOOR) >> 32;
    let scaled_ceil = qExp.wrapping_mul(LOG2_10_CEIL) >> 32;

    let b_exp_min_when_pos = (bit_len_less1 + scaled_floor) & bit_len_nonzero_mask;
    let b_exp_min_when_neg = (bit_len_less1 + scaled_ceil) & bit_len_nonzero_mask;

    let sign_mask = qExp >> 63;
    return (b_exp_min_when_neg & sign_mask) | (b_exp_min_when_pos & !sign_mask);
}

/// Upper bound on floor(log2(|coeff * 10^qExp|)). Zero when bitLen == 0.
pub(crate) fn calcBExpMax(bitLen: i64, qExp: i64) -> i64 {
    let bit_len_nonzero_mask = (-bitLen) >> 63;

    // ceil via negating the constants then the shifted result.
    let scaled_neg_ceil = qExp.wrapping_mul(-LOG2_10_CEIL) >> 32;
    let scaled_neg_floor = qExp.wrapping_mul(-LOG2_10_FLOOR) >> 32;

    let b_exp_max_when_pos = (bitLen - scaled_neg_ceil - 1) & bit_len_nonzero_mask;
    let b_exp_max_when_neg = (bitLen - scaled_neg_floor - 1) & bit_len_nonzero_mask;

    let sign_mask = qExp >> 63;
    return (b_exp_max_when_neg & sign_mask) | (b_exp_max_when_pos & !sign_mask);
}
