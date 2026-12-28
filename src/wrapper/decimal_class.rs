// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! The 10-way IEEE 754 number class (`WrapperLayer.md §2.2`, §4.9). Rust's
//! `core::num::FpCategory` has only five cases, so the wrapper defines its own
//! enum with discriminants mirroring the engine's `CLASS_*` codes (0–9).

/// IEEE 754-2019 Section 5.7.2 class of a `Decimal128`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i64)]
pub enum DecimalClass {
    SignalingNaN = 0,
    QuietNaN = 1,
    NegativeInfinity = 2,
    NegativeNormal = 3,
    NegativeSubnormal = 4,
    NegativeZero = 5,
    PositiveZero = 6,
    PositiveSubnormal = 7,
    PositiveNormal = 8,
    PositiveInfinity = 9,
}

impl DecimalClass {
    pub(crate) fn from_code(code: i64) -> DecimalClass {
        match code {
            0 => DecimalClass::SignalingNaN,
            1 => DecimalClass::QuietNaN,
            2 => DecimalClass::NegativeInfinity,
            3 => DecimalClass::NegativeNormal,
            4 => DecimalClass::NegativeSubnormal,
            5 => DecimalClass::NegativeZero,
            6 => DecimalClass::PositiveZero,
            7 => DecimalClass::PositiveSubnormal,
            8 => DecimalClass::PositiveNormal,
            _ => DecimalClass::PositiveInfinity,
        }
    }
}
