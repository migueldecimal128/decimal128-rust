// Correctness tests for the Phase-2 wave-4 RRMP10 kernels.
//
// Strategy: construct each dividend FROM a known quotient and remainder —
// x = qk * 10^K + r — then check the kernel recovers `qk` and the residue
// classifying `r`. Every record in RRMP10_PARAMS is walked and exercised at the
// smallest dividend in its q-range, with r in {0, 1, half, half+1} so the four
// residue classes (EXACT, LT_HALF, HALF, GT_HALF) are all hit.

use crate::primitive::*;

#[test]
fn rrmp10_lookup_accessors() {
    assert!(rrmp10Lookup128(0) == 1);
    assert!(rrmp10Lookup256_34(0) == 0x67);
    assert!(rrmp10Lookup256_38(0) == 0xD0);
}

#[test]
fn rrmp10_all_records_quotient_and_residue() {
    let mut p: i64 = 1;
    while p < 242 {
        let desc = RRMP10_PARAMS[p as usize];
        let q_min = (desc >> 56) as i64;
        let k = ((desc >> 40) & 0xFF) as i64;
        let m_len = (desc & 0xFFFF) as i64;

        // Quotient digit count for the smallest dividend in this record's range.
        let dq = q_min - k;
        if dq >= 1 {
            // qk: a dq-digit value, not a power-of-ten boundary.
            let qk: u128 = 10u128.pow((dq - 1) as u32) + 1;
            let base = mulPow10_256_256(qk as i64, (qk >> 64) as i64, 0, 0, k);
            let half = mulPow10_256_256(5, 0, 0, 0, k - 1); // 10^K / 2
            let half1 = add_256_256x64(half.dw0, half.dw1, half.dw2, half.dw3, 1);

            let cases: [(U256, i64); 4] = [
                (U256::zero(), 0),     // remainder 0 -> EXACT
                (U256::from_lo(1), 1), // tiny remainder -> LT_HALF
                (half, 2),             // exactly half -> HALF
                (half1, 3),            // just over half -> GT_HALF
            ];

            for (r, exp) in cases {
                let x = add_256_256x256(
                    base.dw0, base.dw1, base.dw2, base.dw3, r.dw0, r.dw1, r.dw2, r.dw3,
                );
                let dl = digitLen_int_256(x.dw0, x.dw1, x.dw2, x.dw3);
                let res = if dl <= 38 {
                    divPow10_q128res_128_rrmp10(x.dw0, x.dw1, p, k)
                } else {
                    divPow10_q128res_256_rrmp10(x.dw0, x.dw1, x.dw2, x.dw3, p, k)
                };
                let q = fromLoHi_128_64x64(res.quotDw0, res.quotDw1).0;
                assert!(q == qk, "record p={p} k={k}: quotient");
                assert!(
                    res.residue == exp,
                    "record p={p} k={k}: residue (r case {exp})"
                );
            }
        }

        p += 1 + m_len;
    }
}
