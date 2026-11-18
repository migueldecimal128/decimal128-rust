// Magnitude comparison over D48: -1 / 0 / +1 (Swift D48Compare.swift, C
// D48Compare.c).
//
// One deliberate difference from d38_cmpMag (D48ZigPrototypeWorkOrder.md Phase
// 1): D38 aligns by multiplying the larger-exponent coefficient up, which needs
// the exponent gap to fit the wide type. D48 first compares scientific
// exponents (exact for nonzero values), so any gap is safe; alignment then
// needs at most 47 extra digits.

use super::d48::{D48, d48_isZero, d48_qExp, d48_sciExp, d48_u320};
use crate::primitive::{cmp_int_320x320, mulPow10_320};

/// Magnitude comparison over D48: -1 / 0 / +1.
///
/// One deliberate difference from d38_cmpMag: D38 aligns by multiplying the
/// larger-exponent coefficient up, which needs the exponent gap to fit the wide
/// type. D48 first compares scientific
/// exponents (exact for nonzero values), so any gap is safe; alignment then
/// needs at most 47 extra digits.
pub(crate) fn d48_cmpMag(x: D48, y: D48) -> i64 {
    let x_zero = d48_isZero(x);
    let y_zero = d48_isZero(y);
    if x_zero || y_zero {
        return (if x_zero { 0 } else { 1 }) - (if y_zero { 0 } else { 1 });
    }
    let xs = d48_sciExp(x);
    let ys = d48_sciExp(y);
    if xs != ys {
        return if xs > ys { 1 } else { -1 };
    }
    // Same leading-digit position: |qDelta| = |digitLen difference| <= 47.
    let q_delta = d48_qExp(x) - d48_qExp(y);
    if q_delta >= 0 {
        return cmp_int_320x320(mulPow10_320(d48_u320(x), q_delta), d48_u320(y));
    }
    cmp_int_320x320(d48_u320(x), mulPow10_320(d48_u320(y), -q_delta))
}
