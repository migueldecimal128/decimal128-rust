// The largest/smallest representable finite decimal128 magnitudes. (From the
// Swift D128NextUpDown.swift; the rest of next-up/next-down lands later.)

use super::d128::{D128, decimalFNZ_64x64, decimalFNZ_128};
use crate::primitive::{pow10_128_dw0, pow10_128_dw1, sub_128_128x128};

pub(crate) fn maxFiniteMagnitude(sign: bool) -> D128 {
    // (10^34 - 1) x 10^6111
    return decimalFNZ_128(
        sign,
        6111,
        sub_128_128x128(pow10_128_dw0(34), pow10_128_dw1(34), 1, 0),
    );
}

pub(crate) fn minFiniteMagnitude(sign: bool) -> D128 {
    // 1 x 10^-6176
    return decimalFNZ_64x64(sign, -6176, 1, 0);
}
