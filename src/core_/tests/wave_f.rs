// Wave-F kept coverage: `square`. The add/sub/multiply and IEEE-compare
// value-sanity that used to live here is redundant with the shared Rosetta
// corpus (dqAdd/dqSubtract/dqMultiply/dqCompare + native add/subtract/multiply/
// compare/isequal/isless), so it was consolidated away. `square` is retained:
// it has no dectest/Intel corpus (only the hand-authored native/square.txt),
// so this keeps a direct in-crate check on the op.

use crate::core_::*;
use crate::primitive::*;

/// Build a finite-nonzero D128 = coeff * 10^qExp.
fn fnz(sign: bool, q_exp: i64, coeff: u128) -> D128 {
    decimalFNZ_128(sign, q_exp, U128(coeff))
}

fn assert_fnz(d: D128, sign: bool, q_exp: i64, coeff: u128) {
    assert!(d128_signFlag(d) == sign, "sign");
    assert!(d128_qExp(d) == q_exp, "qExp: got {}", d128_qExp(d));
    assert!(d128_u128(d).0 == coeff, "coeff: got {}", d128_u128(d).0);
}

#[test]
fn square() {
    // 12^2 = 144
    assert_fnz(d128_square_tte(fnz(false, 0, 12)), false, 0, 144);
    // 10^17 squared = 10^34, stored as 10^33 e1 (35 digits -> 34).
    assert_fnz(
        d128_square_tte(fnz(false, 0, 100_000_000_000_000_000)),
        false,
        1,
        pow10U128(33).0,
    );
}
