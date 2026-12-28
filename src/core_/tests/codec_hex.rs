// SPDX-FileCopyrightText: 2026 MiguelDecimal128
// SPDX-License-Identifier: MIT

// Test-corpus operand hex parsers. `bid128ParseIntelHex` decodes the Intel BID
// readtest `[hi,lo]` / `[hilo]` hex dialect; `dpd128ParseDecTestHex` decodes the
// IBM dectest `#`-prefixed DPD hex dialect. These parse test-corpus operand
// dialects, not a core codec concern, so they live in the cfg(test) harness
// rather than in core_ codec. Both return `None` on any malformed input. Names
// stay camelCase to match sibling ports.
#![allow(non_snake_case)]

use crate::primitive::*;

// MARK: - Intel BID test-vector hex parser

pub(crate) fn bid128ParseIntelHex(s: &str) -> Option<U128> {
    let chars = s.as_bytes();
    let n = chars.len();
    if n != 34 && n != 35 {
        return None;
    }
    if chars[0] != b'[' || chars[n - 1] != b']' {
        return None;
    }
    let hi_start: usize;
    let lo_start: usize;
    if n == 35 {
        if chars[17] != b',' {
            return None;
        }
        hi_start = 1;
        lo_start = 18;
    } else {
        hi_start = 1;
        lo_start = 17;
    }
    let hi = parseHex16(chars, hi_start)?;
    let lo = parseHex16(chars, lo_start)?;
    Some(fromLoHi_128_64x64(lo, hi))
}

// MARK: - IBM dectest hex parser

pub(crate) fn dpd128ParseDecTestHex(s: &str) -> Option<U128> {
    let chars = s.as_bytes();
    if chars.len() != 33 {
        return None;
    }
    if chars[0] != b'#' {
        return None;
    }
    let hi = parseHex16(chars, 1)?;
    let lo = parseHex16(chars, 17)?;
    Some(fromLoHi_128_64x64(lo, hi))
}

// MARK: - Shared hex helper

fn parseHex16(chars: &[u8], off: usize) -> Option<i64> {
    let mut dw: i64 = 0;
    let mut i = 0;
    while i < 16 {
        let ch = chars[off + i];
        let nib: i64 = if ch.is_ascii_digit() {
            (ch - b'0') as i64
        } else if (b'A'..=b'F').contains(&ch) {
            (ch - b'A' + 10) as i64
        } else if (b'a'..=b'f').contains(&ch) {
            (ch - b'a' + 10) as i64
        } else {
            return None;
        };
        dw = (dw << 4) | nib;
        i += 1;
    }
    Some(dw)
}

/// Parses the dectest `#` + 16-hex-digit decimal64 spelling; `None` on
/// malformed input.
pub(crate) fn dpd64ParseDecTestHex(s: &str) -> Option<u64> {
    let chars = s.as_bytes();
    if chars.len() != 17 || chars[0] != b'#' {
        return None;
    }
    parseHex16(chars, 1).map(|bits| bits as u64)
}
