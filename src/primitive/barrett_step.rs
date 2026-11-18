// Single Barrett-reduction step for a 64-bit dividend chunk (D10).
//
// Given dividend `dw`, denominator `denom`, and precomputed reciprocal
// `mu = floor(2^64 / denom)`, returns `(q, r)` with `dw = q*denom + r` and
// `0 <= r < denom`. `qHat = (dw * mu) >> 64` is never above the true quotient
// and at most 1 below it, so one conditional subtract corrects exactly.
// Requires `dw < 2^64` and a contract-satisfying `mu`/`denom` pair.

use super::quot64_rem64::Quot64Rem64;
use super::tier0::umulHi_64_64x64;

/// Single Barrett-reduction step for a 64-bit dividend chunk (D10).
///
/// Given dividend `dw`, denominator `denom`, and precomputed reciprocal
/// `mu = floor(2^64 / denom)`, returns `(q, r)` with `dw = q * denom + r`
/// and `0 <= r < denom`.
///
/// `qHat = (dw * mu) >> 64` is never above the true quotient and at most 1
/// below it, so a single conditional subtract corrects `q` and `r` exactly.
/// Requires `dw < 2^64` and a `mu`/`denom` pair satisfying the contract
/// above (e.g. a tabulated `5^k` denominator); a wider dividend could need
/// more than one correction.
#[inline(always)]
pub(crate) fn divRem_q64r64_64x64x64_mu_barrettStep(dw: i64, denom: i64, mu: i64) -> Quot64Rem64 {
    let dwu = dw as u64;
    let denomu = denom as u64;
    let q_hat = umulHi_64_64x64(dw, mu) as u64;
    let r_hat = dwu.wrapping_sub(q_hat.wrapping_mul(denomu));
    let (r_minus_denom, underflow) = r_hat.overflowing_sub(denomu);
    let q = q_hat.wrapping_add((!underflow) as u64);
    let r = if underflow { r_hat } else { r_minus_denom };
    Quot64Rem64::new(q as i64, r as i64)
}
