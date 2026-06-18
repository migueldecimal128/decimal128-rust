//! The public **wrapper** tier — the idiomatic `Decimal128` surface over the
//! `pub(crate)` engine (`WrapperLayer.md`). Unlike the engine, the wrapper is
//! not bound by the cross-language constraint regime: it uses Rust's full idiom
//! (operators, `PartialEq`/`PartialOrd`, native `u128` interchange). Re-exported
//! at the crate root by `lib.rs`.
//!
//! Phase 1 (this commit): the supporting public types. The `Decimal128` value
//! type and its operations land in later phases.

mod comparison;
mod context;
mod flags;
mod ieee_class;
mod rounding;
mod style;

pub use comparison::DecimalComparison;
pub use context::DecimalContext;
pub use flags::DecimalFlags;
pub use ieee_class::IeeeClass;
pub use rounding::Rounding;
pub use style::DecimalStyle;
