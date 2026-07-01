// D38 magnitude comparison: align the two coefficients to a common exponent
// (widening to U256) and compare unsigned.

use super::d38::{D38, d38_qExp, d38_u128};
use crate::primitive::{U256, cmp_int_128x128, mulPow10_256_128};

pub(crate) fn cmpMagD38(x: D38, y: D38) -> i64 {
    let q_delta = d38_qExp(x) - d38_qExp(y);
    if (q_delta == 0) {
        return cmp_int_128x128(x.coeffLo64, x.coeffHi64, y.coeffLo64, y.coeffHi64);
    }
    let x_aligned: U256;
    let y_aligned: U256;
    if (q_delta > 0) {
        x_aligned = mulPow10_256_128(x.coeffLo64, x.coeffHi64, q_delta);
        y_aligned = U256::from_lo(d38_u128(y).0);
    } else {
        x_aligned = U256::from_lo(d38_u128(x).0);
        y_aligned = mulPow10_256_128(y.coeffLo64, y.coeffHi64, -q_delta);
    }
    return x_aligned.cmp(&y_aligned) as i64;
}
