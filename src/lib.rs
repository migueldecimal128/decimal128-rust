// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

//! IEEE 754-2019 `decimal128` — native Rust port.
//!
//! The fifth transliteration of the shared **primitive → core → wrapper**
//! stack (Swift is the reference implementation). This port follows the Swift
//! *value-return* arm — `Copy` value structs, native 128-bit arithmetic, a
//! heap-free core — **not** the Java/Kotlin fill-in/thread-local-pool arm. See
//! `decimal128-www/CrossPlatformArchitecture.md`.
//!
//! ## Layering — single crate, module-enforced boundary (D-R1)
//!
//! Rust module privacy reproduces the "Core stays package-internal, only the
//! wrapper is the supported import" boundary that Swift gets from `package`
//! ACLs and Java/Kotlin from sealed modules:
//!
//! | tier        | visibility    | contents                                            |
//! |-------------|---------------|-----------------------------------------------------|
//! | [`primitive`] | `pub(crate)` | U128/U256, pow10 tables, divPow10 kernels           |
//! | [`core_`]     | `pub(crate)` | D128 engine, finalize, round, ops, math, codec      |
//! | crate root    | `pub`        | the [`Decimal128`] value-struct wrapper (Phase 7)   |
//!
//! ## Cross-cutting conventions
//!
//! - **Dwords are signed `i64`** at every API boundary (§4.3); unsigned
//!   semantics are recovered by casting to `u64`/`u128` *inside* bodies.
//! - **Overflowing arithmetic uses `wrapping_*`** — the Swift masking
//!   operators (`&+`, `&<<`, `&>>`) map there. Bare `+`/`<<` panic in debug
//!   builds and must not appear in primitive/core math (D-R5).
//! - **Assertions** go through [`verify!`](crate::verify)/`demand`/`impossible`
//!   (§9), never `assert!`/`unreachable!` directly.

#![cfg_attr(not(feature = "std"), no_std)]
#![forbid(unsafe_code)]
// The port lands bottom-up: lower-tier items exist before their callers across
// Phases 1–7. Remove once the public wrapper surface is complete.
#![allow(dead_code, unused_macros, unused_imports)]
// `let x: T;` followed by branch assignment is the shape the cross-port
// constraint regime produces — it transliterates line-for-line to C, Java,
// Kotlin, Go and Zig, none of which have Rust's if-as-expression. Rewriting
// these ~46 sites to `let x = if … { … } else { … };` would be more idiomatic
// Rust and *less* verifiable against the other eight ports, which is the
// trade CrossPlatformArchitecture.md decides against. Permanent, not a TODO.
#![allow(clippy::needless_late_init)]

#[macro_use]
mod verify;

mod core_;
mod primitive;
#[cfg(test)]
mod test_support;
mod wrapper;

pub use wrapper::*;
