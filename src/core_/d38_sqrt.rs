// Correctly-rounded square root in the D38 domain (round-half-even, no flags),
// used by the ln/log10 Pade argument reduction. Uses the shared exact-integer
// floor-root core, finalized at 38 digits.

use super::d38::{D38, d38_digitLen, d38_isZero, d38_qExp, d38_signFlag, d38_u128};
use super::d38_finalize::finalize38_256;
use super::u256_sqrt::sqrtFloorScaled;

pub(crate) fn d38_sqrt(x: D38) -> D38 {
    if (d38_isZero(x)) {
        // sqrt(+0) = +0 with halved exponent; the internal domain has no -0.
        return D38::from_sign_qexp(false, d38_qExp(x) >> 1, 0, 0);
    }
    verify!("", !d38_signFlag(x));

    let f = sqrtFloorScaled(d38_u128(x), d38_qExp(x), d38_digitLen(x));
    return finalize38_256(false, f.resultQExp, f.s, f.residue);
}
