// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Shared test helpers (test builds only): the BigInt oracle views of i64
// limbs (Swift's PrimitiveTests/BigIntHelpers.swift), the SplitMix64 test RNG,
// and the trap check that stands in for Swift's `#expect(processExitsWith:)`.

use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use num_bigint::{BigInt, Sign};

use crate::primitive::{U128, U256};

pub(crate) type BI = BigInt;

/// A U128 from its decimal spelling (test vectors carry 128-bit values as strings).
pub(crate) fn u128_from_decimal(s: &str) -> U128 {
    U128(s.parse::<u128>().expect("a decimal u128"))
}

/// The unsigned value of a 64-bit limb.
pub(crate) fn ubig(x: i64) -> BI {
    BI::from(x as u64)
}

/// The unsigned value of (dw1:dw0).
pub(crate) fn big128(dw0: i64, dw1: i64) -> BI {
    (ubig(dw1) << 64) + ubig(dw0)
}

/// The unsigned value of (dw3:dw2:dw1:dw0).
pub(crate) fn big256(dw0: i64, dw1: i64, dw2: i64, dw3: i64) -> BI {
    (ubig(dw3) << 192) + (ubig(dw2) << 128) + (ubig(dw1) << 64) + ubig(dw0)
}

pub(crate) fn big256v(v: U256) -> BI {
    big256(v.dw0, v.dw1, v.dw2, v.dw3)
}

/// Little-endian 64-bit limbs of a non-negative BigInt, `n` of them (higher
/// limbs dropped).
pub(crate) fn limbs_of(x: &BI, n: usize) -> Vec<i64> {
    let (_, mag) = x.to_u64_digits();
    (0..n)
        .map(|i| if i < mag.len() { mag[i] as i64 } else { 0 })
        .collect()
}

pub(crate) fn u256_of(x: &BI) -> U256 {
    let l = limbs_of(x, 4);
    U256::new(l[0], l[1], l[2], l[3])
}

pub(crate) fn ten(k: i64) -> BI {
    BI::from(10u32).pow(k as u32)
}

/// Number of bits in the magnitude (0 for zero).
pub(crate) fn bit_len(x: &BI) -> i64 {
    x.bits() as i64
}

pub(crate) fn is_zero(x: &BI) -> bool {
    x.sign() == Sign::NoSign
}

/// Deterministic test RNG (SplitMix64), so a failure reproduces.
pub(crate) struct SplitMix64(pub(crate) u64);

impl SplitMix64 {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub(crate) fn next_u128(&mut self) -> u128 {
        let lo = self.next();
        let hi = self.next();
        ((hi as u128) << 64) | (lo as u128)
    }

    /// Uniform in lo..=hi (modulo bias is irrelevant for tests).
    pub(crate) fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

static HOOK: Once = Once::new();

/// Runs `f` and requires it to abort (the crate's `impossible` panics), as
/// Swift's `#expect(processExitsWith: .failure)`. The expected panic's message
/// is kept off stderr.
#[track_caller]
pub(crate) fn expect_trap<R>(what: &str, f: impl FnOnce() -> R) {
    HOOK.call_once(|| {
        let default = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !QUIET.with(|q| q.get()) {
                default(info);
            }
        }));
    });
    QUIET.with(|q| q.set(true));
    let r = panic::catch_unwind(AssertUnwindSafe(f));
    QUIET.with(|q| q.set(false));
    assert!(r.is_err(), "expected a trap: {what}");
}

/// Uniform-enough BigInt in [0, n) (n > 0): 64 spare random bits, reduced.
pub(crate) fn random_below(n: &BI, rng: &mut SplitMix64) -> BI {
    let words = (n.bits() as usize).div_ceil(64) + 1;
    let mut x = BI::from(0);
    for _ in 0..words {
        x = (x << 64) + BI::from(rng.next());
    }
    x % n
}
