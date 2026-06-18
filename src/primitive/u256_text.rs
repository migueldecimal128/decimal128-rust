// U256 decimal parse/print (Swift-local §3.4; debug + test support). These use
// `String`, so the module is gated on the `std` feature; the core compute path
// never touches them. Parsing accumulates 19-digit chunks through
// fusedMulPow10Add; printing extracts 19-digit chunks via the 256/64 divide.

use super::calc_bit_len_digit_len::digitLen_int_256;
use super::mul_pow10::fusedMulPow10Add_256_256x64;
use super::u256::U256;
use super::u256_divrem64::divRem256by64_typed;

/// Parses a non-negative decimal string (underscores allowed) into a U256.
/// Aborts on a non-digit or more than 77 significant digits.
pub(crate) fn u256_from_decimal(s: &str) -> U256 {
    let mut result = U256::zero();
    let mut accumulator19: u64 = 0;
    let mut accumulator19_digit_count: i64 = 0;
    let mut total_significant_digits: i64 = 0;
    let mut seen_non_zero = false;

    let bytes = s.as_bytes();
    let mut i_b = 0;
    while i_b < bytes.len() {
        let byte = bytes[i_b];
        i_b += 1;
        if byte == 0x5F {
            // '_'
            continue;
        }
        if !(0x30..=0x39).contains(&byte) {
            crate::verify::impossible("u256_from_decimal: invalid character");
        }
        let digit = (byte - 0x30) as u64;

        // Leading-zero stripping: skip '0' until a non-zero is seen.
        if !seen_non_zero {
            if digit == 0 {
                continue;
            }
            seen_non_zero = true;
        }

        total_significant_digits += 1;
        if total_significant_digits > 77 {
            crate::verify::impossible("u256_from_decimal: more than 77 significant digits");
        }

        accumulator19 = accumulator19.wrapping_mul(10).wrapping_add(digit);
        accumulator19_digit_count += 1;

        if accumulator19_digit_count == 19 {
            result = fusedMulPow10Add_256_256x64(result, 19, accumulator19);
            accumulator19 = 0;
            accumulator19_digit_count = 0;
        }
    }

    // Tail flush.
    if accumulator19_digit_count > 0 {
        result = fusedMulPow10Add_256_256x64(result, accumulator19_digit_count, accumulator19);
    }
    result
}

/// Renders a U256 as a decimal string.
pub(crate) fn u256_to_decimal_string(x: U256) -> String {
    let mut digit_count = digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
    if digit_count == 0 {
        return "0".to_string();
    }
    // Extract 19-digit chunks from the low end, prepending each. 10^19 fits in
    // u64, so the 256/64 divide gives hardware 128/64 division per limb.
    let chunk_divisor: u64 = 10_000_000_000_000_000_000;
    let mut current = x;
    let mut lower_chunks = String::new();
    while digit_count > 19 {
        let qr = divRem256by64_typed(current, chunk_divisor);
        let q = U256::new(qr.quotDw0, qr.quotDw1, qr.quotDw2, qr.quotDw3);
        let r = qr.remDw0 as u64;
        let chunk_str = r.to_string();
        let pad = 19 - chunk_str.len();
        lower_chunks = format!("{}{}{}", "0".repeat(pad), chunk_str, lower_chunks);
        current = q;
        digit_count -= 19;
    }
    // The final (most-significant) chunk uses only the remaining digits; all in lo.
    format!("{}{}", current.lo(), lower_chunks)
}
