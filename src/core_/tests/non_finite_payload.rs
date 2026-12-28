// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// The NaN-payload getter. d128_nanPayload returns a 128-bit payload, not an
// (op, operands, result) tuple, so it stays bespoke — the predicate assertions
// are native cases (nonfinite.txt), and payload round-tripping through
// formatting is covered by nanpayload.txt / printnan.txt.

use crate::core_::*;

#[test]
fn payload_getter() {
    assert_eq!(d128_nanPayload(d128_infinity(false)).0, 0);
    assert_eq!(
        d128_nanPayload(d128_nan_64x64(false, true, 1234, 0)).0,
        1234
    );
    assert_eq!(d128_nanPayload(d128_nan_64x64(true, false, 999, 0)).0, 999);
}
