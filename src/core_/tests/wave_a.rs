// Tests for the Phase-3 wave-A foundational core types: Exception754/Flags,
// the Round decision tables (checked against IEEE 754 semantics), and the
// core Residue classifiers.

use crate::core_::*;
use crate::primitive::*;

fn u256_of_pow10(k: i64) -> U256 {
    if k <= 38 {
        U256::from_lo(pow10U128(k).0)
    } else {
        let i = k - 39;
        U256::new(
            pow10_256_dw0(i),
            pow10_256_dw1(i),
            pow10_256_dw2(i),
            pow10_256_dw3(i),
        )
    }
}

#[test]
fn exception_masks() {
    assert!(Exception754::INVALID_OPERATION.mask() == 1);
    assert!(Exception754::DIVISION_BY_ZERO.mask() == 2);
    assert!(Exception754::OVERFLOW.mask() == 4);
    assert!(Exception754::UNDERFLOW.mask() == 8);
    assert!(Exception754::INEXACT.mask() == 16);
}

#[test]
fn flags_set_clear() {
    let mut f = Flags::new();
    assert!(f.raw() == 0);
    f.set(Exception754::INEXACT);
    assert!(f.isSet(Exception754::INEXACT));
    assert!(!f.isSet(Exception754::OVERFLOW));
    assert!(f.raw() == 16);
    f.set(Exception754::OVERFLOW);
    assert!(f.raw() == 20);
    f.clear(Exception754::INEXACT);
    assert!(f.raw() == 4);
    f.clearAll();
    assert!(f.raw() == 0);
}

fn expected_round_up(r: Round, sign: bool, is_odd: bool, residue: i64) -> bool {
    match r.code {
        0 => residue == 3 || (residue == 2 && is_odd), // ties to even
        1 => residue >= 2,                             // ties to away
        2 => false,                                    // toward zero
        3 => residue != 0 && !sign,                    // toward +inf
        4 => residue != 0 && sign,                     // toward -inf
        _ => false,
    }
}

#[test]
fn needs_round_up_matches_ieee() {
    let roundings = [
        Round::ROUND_TIES_TO_EVEN,
        Round::ROUND_TIES_TO_AWAY,
        Round::ROUND_TOWARD_ZERO,
        Round::ROUND_TOWARD_POSITIVE,
        Round::ROUND_TOWARD_NEGATIVE,
    ];
    for r in roundings {
        for sign in [false, true] {
            for is_odd in [false, true] {
                for residue in 0..=3i64 {
                    let exp = expected_round_up(r, sign, is_odd, residue);
                    assert!(
                        needsRoundUp(r, sign, is_odd, residue) == exp,
                        "code={} sign={sign} odd={is_odd} res={residue}",
                        r.code
                    );
                }
            }
        }
    }
}

#[test]
fn rounding_overflow_underflow_tables() {
    // overflow -> infinity
    assert!(roundingOverflowsToInfinity(
        Round::ROUND_TIES_TO_EVEN,
        false
    ));
    assert!(roundingOverflowsToInfinity(Round::ROUND_TIES_TO_EVEN, true));
    assert!(roundingOverflowsToInfinity(
        Round::ROUND_TIES_TO_AWAY,
        false
    ));
    assert!(!roundingOverflowsToInfinity(
        Round::ROUND_TOWARD_ZERO,
        false
    ));
    assert!(!roundingOverflowsToInfinity(Round::ROUND_TOWARD_ZERO, true));
    assert!(roundingOverflowsToInfinity(
        Round::ROUND_TOWARD_POSITIVE,
        false
    )); // !sign
    assert!(!roundingOverflowsToInfinity(
        Round::ROUND_TOWARD_POSITIVE,
        true
    ));
    assert!(!roundingOverflowsToInfinity(
        Round::ROUND_TOWARD_NEGATIVE,
        false
    ));
    assert!(roundingOverflowsToInfinity(
        Round::ROUND_TOWARD_NEGATIVE,
        true
    )); // sign

    // underflow -> zero
    assert!(roundingUnderflowsToZero(Round::ROUND_TIES_TO_EVEN, false));
    assert!(roundingUnderflowsToZero(Round::ROUND_TOWARD_ZERO, true));
    assert!(roundingUnderflowsToZero(Round::ROUND_TOWARD_POSITIVE, true)); // sign
    assert!(!roundingUnderflowsToZero(
        Round::ROUND_TOWARD_POSITIVE,
        false
    ));
    assert!(!roundingUnderflowsToZero(
        Round::ROUND_TOWARD_NEGATIVE,
        true
    ));
    assert!(roundingUnderflowsToZero(
        Round::ROUND_TOWARD_NEGATIVE,
        false
    )); // !sign
}

#[test]
fn residue_merge_and_inverse() {
    assert!(residueSubtractionInverse(0) == 0);
    assert!(residueSubtractionInverse(1) == 3);
    assert!(residueSubtractionInverse(2) == 2);
    assert!(residueSubtractionInverse(3) == 1);

    assert!(residueMerge(0, 0) == 0);
    assert!(residueMerge(2, 0) == 2);
    assert!(residueMerge(3, 0) == 3);
    assert!(residueMerge(0, 1) == 1);
    assert!(residueMerge(0, 3) == 1);
    assert!(residueMerge(2, 2) == 3);
}

#[test]
fn residue_from_remainder_divisor_256() {
    let div = u256_of_pow10(40);
    let half = mulPow10_256_256(5, 0, 0, 0, 39); // 5*10^39 = 10^40 / 2
    let half1 = add_256_256x64(half.dw0, half.dw1, half.dw2, half.dw3, 1);
    assert!(residueFromRemainderDivisor_256(U256::zero(), div) == 0); // EXACT
    assert!(residueFromRemainderDivisor_256(U256::from_lo(1), div) == 1); // LT
    assert!(residueFromRemainderDivisor_256(half, div) == 2); // HALF
    assert!(residueFromRemainderDivisor_256(half1, div) == 3); // GT
}

#[test]
fn residue_from_decade() {
    // digitLen 5 -> half = 50000
    assert!(residueFromDecadeWithDigitLen_128(50000, 0, 5) == 2); // HALF
    assert!(residueFromDecadeWithDigitLen_128(49999, 0, 5) == 1); // LT
    assert!(residueFromDecadeWithDigitLen_128(50001, 0, 5) == 3); // GT
    assert!(residueFromDecadeWithDigitLen_128(0, 0, 39) == 1); // digitLen 39 -> LT_HALF

    // 256: small value (hi == 0) delegates to the 128 path.
    assert!(residueFromDecadeWithDigitLen_256(U256::from_lo(50000), 5) == 2);
    // big: digitLen 40 -> half = 5*10^39.
    let half40 = mulPow10_256_256(5, 0, 0, 0, 39);
    assert!(residueFromDecadeWithDigitLen_256(half40, 40) == 2); // HALF
    assert!(residueFromDecadeWithDigitLen_256(u256_of_pow10(39), 40) == 1); // 10^39 < half -> LT
}
