// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Corpus validation for the decimal64 (DPD) decoder `d128_from_dpd64` against the
// Cowlishaw telco benchmark data in the shared `decimal128-resources` submodule.
// The telco inputs ship the same sequence of call durations in three encodings;
// two of them cross-check the DPD decoder end to end:
//   telco.testb / expon180.1e6b   big-endian u64 — the plain INTEGER duration
//   telco.testr / expon180.1e6r   decimal64 in DPD — the same value, dpd64-encoded
// Each 8-byte record in `.testr` decodes (via `d128_from_dpd64`) to a decimal
// whose value must equal the integer in the matching `.testb` record. The telco
// durations are canonical small integers (exponent 0), so the expected D128 is
// `decimalFNZ(false, 0, duration, 0)` (or zero) and the check is bitwise.
// Files are 8 * N bytes plus (for the 10-record smoke set) a trailing 0x0a byte
// that is not a full record; the read loop advances only on complete records.

use std::path::PathBuf;

use crate::core_::*;

fn telco_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/telco")
}

/// Decode every dpd64 record in `<stem>r` and assert it matches the integer
/// duration in the matching `<stem>b` record. Returns the record count checked,
/// or `None` if the files are absent (the large corpus is not guaranteed present
/// in every checkout).
fn cross_check(stem: &str) -> Option<usize> {
    let dpd_path = telco_root().join(format!("{stem}r"));
    let bin_path = telco_root().join(format!("{stem}b"));
    if !dpd_path.exists() || !bin_path.exists() {
        return None;
    }
    let dpd = std::fs::read(&dpd_path).expect("read dpd records");
    let bin = std::fs::read(&bin_path).expect("read integer records");
    let records = dpd.len().min(bin.len()) / 8;
    assert!(records > 0, "no full records in {stem}");
    for i in 0..records {
        let off = i * 8;
        let dpd_word = u64::from_be_bytes(dpd[off..off + 8].try_into().unwrap());
        let duration = u64::from_be_bytes(bin[off..off + 8].try_into().unwrap());
        let expected = if duration == 0 {
            d128_zero(false, 0)
        } else {
            decimalFNZ_64x64(false, 0, duration as i64, 0)
        };
        let decoded = d128_from_dpd64(dpd_word as i64);
        assert!(
            d128_bitwiseEQ(decoded, expected),
            "record {i} of {stem}: dpd64 {dpd_word:#x} decoded != integer {duration}"
        );
    }
    Some(records)
}

/// Ten-number smoke set (durations 308, 76, 68, 323, 82, 329, 14, 101, 522, 50).
#[test]
fn telco_smoke() {
    let n = cross_check("telco.test");
    assert_eq!(n, Some(10), "expected 10 smoke records");
}

/// One-million-number corpus (exponential distribution, mean 180, max 2641).
#[test]
fn telco_one_million() {
    if let Some(n) = cross_check("expon180.1e6") {
        assert_eq!(n, 1_000_000, "expected 1e6 records");
    }
}
