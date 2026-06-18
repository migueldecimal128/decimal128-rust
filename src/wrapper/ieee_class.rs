//! The 10-way IEEE 754 number class (`WrapperLayer.md §2.2`, §4.9). Rust's
//! `core::num::FpCategory` has only five cases, so the wrapper defines its own
//! enum with discriminants mirroring the engine's `CLASS_*` codes (0–9).

/// IEEE 754-2019 §5.7.2 class of a `Decimal128`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i64)]
pub enum IeeeClass {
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

impl IeeeClass {
    pub(crate) fn from_code(code: i64) -> IeeeClass {
        match code {
            0 => IeeeClass::SignalingNaN,
            1 => IeeeClass::QuietNaN,
            2 => IeeeClass::NegativeInfinity,
            3 => IeeeClass::NegativeNormal,
            4 => IeeeClass::NegativeSubnormal,
            5 => IeeeClass::NegativeZero,
            6 => IeeeClass::PositiveZero,
            7 => IeeeClass::PositiveSubnormal,
            8 => IeeeClass::PositiveNormal,
            _ => IeeeClass::PositiveInfinity,
        }
    }
}
