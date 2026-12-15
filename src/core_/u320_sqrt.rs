// Exact integer floor square root of a 48-digit coefficient, separate from U256Sqrt's
// sqrtFloorScaled, which d128_sqrt uses. Scales the coefficient into a 95-96 digit
// integer R whose exact floor root is 48 digits, then classifies the exact remainder.
// The root is the Newton isqrt_320 kernel (U320Isqrt). Nothing in the library uses it
// now; it is kept from the D48 work.

use crate::primitive::{
    RESIDUE_EXACT, RESIDUE_GT_HALF, RESIDUE_LT_HALF, Residue, U192, U320, cmp_int_320x320,
    isqrt_320, mul_320_192x192, mulPow10_320, sub_320_320x320,
};

pub(crate) struct SqrtFloor48 {
    pub(crate) resultQExp: i64,
    pub(crate) s: U320,
    pub(crate) residue: Residue,
}

/// Scales the coefficient into a 95-96 digit integer R whose exact floor root
/// has 48 digits, then classifies the exact remainder. The root is the Newton
/// isqrt_320 kernel.
pub(crate) fn sqrtFloorScaled48(coeff: U192, qExp: i64, digitLen: i64) -> SqrtFloor48 {
    verify!("", !coeff.is_zero());
    let mut scale_up = 96 - digitLen;
    if ((scale_up - qExp) & 1) != 0 {
        scale_up -= 1; // keep (scaleUp - qExp) even
    }
    let r = mulPow10_320(U320::from_u192(coeff), scale_up);

    let s = U320::from_u192(isqrt_320(r)); // exact: s^2 <= R < (s+1)^2
    let rem = sub_320_320x320(r, mul_320_192x192(s.to_u192(), s.to_u192())); // 0 <= rem <= 2s

    // rem == 0 -> exact; rem <= s -> below half; else above half. A HALF tie is
    // impossible: (s+1/2)^2 = s^2+s+1/4 and rem is an integer.
    let residue = if rem.is_zero() {
        RESIDUE_EXACT
    } else if cmp_int_320x320(rem, s) <= 0 {
        RESIDUE_LT_HALF
    } else {
        RESIDUE_GT_HALF
    };

    let result_q_exp = (qExp - scale_up) >> 1; // (qExp - scaleUp) is even => exact
    SqrtFloor48 {
        resultQExp: result_q_exp,
        s,
        residue,
    }
}
