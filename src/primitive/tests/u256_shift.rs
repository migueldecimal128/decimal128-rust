// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

use crate::primitive::*;
use crate::test_support::*;

const MAX: i64 = -1;

fn s() -> [U256; 5] {
    [
        U256::new(0, 0, 0, 0),
        U256::new(1, 0, 0, 0),
        U256::new(MAX, MAX, MAX, MAX),
        U256::new(
            0x0123_4567_89AB_CDEF,
            0x89AB_CDEF_0123_4567u64 as i64,
            0xDEAD_BEEF_CAFE_BABEu64 as i64,
            0x42,
        ),
        U256::new(MAX, 0, MAX, 0),
    ]
}

#[test]
fn shr_across_all_boundaries() {
    let counts = [0, 1, 7, 63, 64, 65, 127, 128, 129, 191, 200, 255];
    for x in s() {
        let bx = big256v(x);
        for n in counts {
            assert_eq!(
                big256v(shr_256_256(x.dw0, x.dw1, x.dw2, x.dw3, n)),
                &bx >> n,
                "shr {n}"
            );
        }
    }
}

#[test]
fn shl1_and_shr1() {
    let mod256 = BI::from(1) << 256;
    for x in s() {
        let bx = big256v(x);
        assert_eq!(
            big256v(shl1_256_256(x.dw0, x.dw1, x.dw2, x.dw3)),
            (&bx << 1) % &mod256
        );
        assert_eq!(big256v(shr1_256_256(x.dw0, x.dw1, x.dw2, x.dw3)), &bx >> 1);
    }
}
