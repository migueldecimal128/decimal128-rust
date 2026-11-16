use crate::primitive::*;

#[test]
fn test_trivial_passes() {
    let zero1 = U256::zero();
    let zero2 = U256::zero();
    assert!(zero1 == zero2);
}

#[test]
fn test_one() {
    let s = "1234";
    let parsed = u256_from_decimal(s);
    assert_eq!(u256_to_decimal_string(parsed), s);
}
