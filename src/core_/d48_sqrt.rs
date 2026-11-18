// D48 square root (round-half-even) via the exact scaled integer floor root
// (Swift D48Sqrt.swift, C D48Sqrt.c).

use super::d48::*;
use super::d48_finalize::d48_finalize_320;
use super::u320_sqrt::sqrtFloorScaled48;
use crate::primitive::U192;

/// D48 square root (ties-to-even) via the exact scaled integer floor root.
pub(crate) fn d48_sqrt(x: D48) -> D48 {
    if d48_isZero(x) {
        // sqrt(+-0) = +0 with halved exponent; the internal domain has no -0.
        return d48_fromSignQExp_160(false, d48_qExp(x) >> 1, U192::zero());
    }
    verify!("", !d48_signFlag(x));
    let f = sqrtFloorScaled48(d48_u160(x), d48_qExp(x), d48_digitLen(x));
    d48_finalize_320(false, f.resultQExp, f.s, f.residue)
}
