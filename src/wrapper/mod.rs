//! The public **wrapper** tier — the idiomatic `Decimal128` surface over the
//! `pub(crate)` engine (`WrapperLayer.md`). Unlike the engine, the wrapper is
//! not bound by the cross-language constraint regime: it uses Rust's full idiom
//! (operators, `PartialEq`/`PartialOrd`, native `u128` interchange). Re-exported
//! at the crate root by `lib.rs`.
//!
//! In place: the supporting public types and the `Decimal128` value type with
//! construction, well-known values, the operator triad, and IEEE
//! `PartialEq`/`PartialOrd`. The arithmetic-method / classification / parse /
//! format / interchange surface lands in later phases.

mod comparison;
mod context;
mod decimal128;
#[cfg(feature = "std")]
mod finance;
mod flags;
#[cfg(feature = "std")]
mod format;
mod ieee_class;
mod interchange;
mod math;
mod ordering;
mod rounding;
mod style;

pub use comparison::DecimalComparison;
pub use context::DecimalContext;
pub use decimal128::{Decimal128, TryFromDecimalError};
#[cfg(feature = "std")]
pub use finance::{AmortizationRow, Finance};
pub use flags::DecimalFlags;
pub use ieee_class::IeeeClass;
pub use rounding::Rounding;
pub use style::DecimalStyle;
