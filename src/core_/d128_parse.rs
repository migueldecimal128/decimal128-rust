// Parse a decimal128 (and the exact 48-digit D48, d48_parse) from text. Accepts an
// optional sign, a coefficient with an optional '.', an optional 'E'/'e' exponent, '_'
// digit separators, Inf / Infinity, and NaN / qNaN / sNaN with an optional decimal
// payload (words case-insensitive). `d128_parse_ctxnull` is the general body: on
// syntactic failure it returns None and signals invalidOperation on a non-None context.
// `d128_parseOrNaN` is best effort: a quiet NaN on failure, never None.
//
// Holder structs replace multiple return values: each packet fully describes its
// layer's output, so callers never carry loose locals alongside the status.

use super::round05_up::round05Up_finish_ctxnull;
use super::*;
use crate::primitive::*;

// MARK: - Parse result packets

struct D128ParseResult {
    status: ParseStatus,
    value: D128,
}

impl D128ParseResult {
    fn success(value: D128) -> D128ParseResult {
        D128ParseResult {
            status: ParseStatus::SUCCESS,
            value,
        }
    }
    fn failure(status: ParseStatus) -> D128ParseResult {
        D128ParseResult {
            status,
            value: D128_QNAN0,
        }
    }
}

struct FiniteParseResult {
    status: ParseStatus,
    sign: bool,
    qExp: i64,
    coeff: U128,
    residue: Residue,
}

impl FiniteParseResult {
    fn failure(status: ParseStatus) -> FiniteParseResult {
        FiniteParseResult {
            status,
            sign: false,
            qExp: 0,
            coeff: U128(0),
            residue: RESIDUE_EXACT,
        }
    }
}

// MARK: - Boundary API

/// Parse a `D128`, observing parse flags on `ctx` when non-nil. `ctx == nil`
/// means a quiet parse. Returns `nil` on syntactic failure.
pub(crate) fn d128_parse_ctxnull(s: &str, ctxnull: Option<&Context>) -> Option<D128> {
    let mut txt = Txt::new(s);
    let r = parseDec34_ctxnull(&mut txt, ctxnull);
    if r.status == ParseStatus::SUCCESS {
        return Some(r.value);
    }
    verify!("", d128_isNAN(r.value));
    let _ = ctxSignalInvalidOperation_ctxnull(ctxnull, InvalidCause::PARSE_MALFORMED, D128_QNAN0);
    None
}

/// Parse a `D128` using the default decimal128 context (tiesToEven, no flag
/// sink). Returns `nil` on syntactic failure.
pub(crate) fn d128_parse(s: &str) -> Option<D128> {
    d128_parse_ctxnull(s, None)
}

/// Parse a `D128`, observing flags raised during parsing on `ctx`.
pub(crate) fn d128_parse_ctx(s: &str, ctx: &Context) -> Option<D128> {
    d128_parse_ctxnull(s, Some(ctx))
}

/// Parse, or return a quiet NaN on failure ("best effort", never `nil`).
pub(crate) fn d128_parseOrNaN(s: &str) -> D128 {
    d128_parse(s).unwrap_or(D128_QNAN0)
}

/// Parse a `D48` exactly: an optional sign, digits with at most one '.', an
/// optional exponent; at most 48 significant digits. Traps on malformed or
/// inexact input. A zero parses to D48_ZERO (no -0).
pub(crate) fn d48_parse(s: &str) -> D48 {
    use crate::primitive::{U320, add_320_320x64, mulPow10_320};
    use crate::verify::impossible;
    let b = s.as_bytes();
    let mut i = 0;
    let mut sign = false;
    if (i < b.len()) && ((b[i] == ascii_plus) || (b[i] == ascii_minus)) {
        sign = b[i] == ascii_minus;
        i += 1;
    }
    let mut coeff = U320::zero();
    let mut sig_digits = 0;
    let mut any_digit = false;
    let mut frac_digits: i64 = 0;
    let mut has_dot = false;
    while i < b.len() {
        let ch = b[i];
        if (ch >= ascii_0) && (ch <= ascii_9) {
            any_digit = true;
            if has_dot {
                frac_digits += 1;
            }
            if !coeff.is_zero() || (ch != ascii_0) {
                sig_digits += 1;
            }
            if sig_digits > 48 {
                impossible("D48 parse: more than 48 significant digits");
            }
            coeff = add_320_320x64(mulPow10_320(coeff, 1), (ch - ascii_0) as i64);
        } else if (ch == ascii_dot) && !has_dot {
            has_dot = true;
        } else {
            break;
        }
        i += 1;
    }
    if !any_digit {
        impossible("D48 parse error");
    }
    let mut exp: i64 = 0;
    if (i < b.len()) && ((b[i] == b'e') || (b[i] == b'E')) {
        i += 1;
        let mut exp_sign = false;
        if (i < b.len()) && ((b[i] == ascii_plus) || (b[i] == ascii_minus)) {
            exp_sign = b[i] == ascii_minus;
            i += 1;
        }
        let start = i;
        while (i < b.len()) && (b[i] >= ascii_0) && (b[i] <= ascii_9) {
            exp = exp * 10 + (b[i] - ascii_0) as i64;
            if exp > 1_000_000_000 {
                impossible("D48 parse: exponent out of range");
            }
            i += 1;
        }
        if i == start {
            impossible("D48 parse error");
        }
        if exp_sign {
            exp = -exp;
        }
    }
    if i != b.len() {
        impossible("D48 parse error");
    }
    if coeff.is_zero() {
        return D48_ZERO; // the internal domain has no -0
    }
    d48_fromSignQExp_160(sign, exp - frac_digits, coeff.to_u192())
}

// MARK: - Byte cursor

struct Txt<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Txt<'a> {
    fn new(s: &'a str) -> Txt<'a> {
        Txt {
            bytes: s.as_bytes(),
            pos: 0,
        }
    }

    fn nextChar(&mut self) -> u8 {
        let b = if self.pos < self.bytes.len() {
            self.bytes[self.pos]
        } else {
            0
        };
        self.pos += 1;
        b
    }

    fn nextCharLowercase(&mut self) -> u8 {
        let b = if self.pos < self.bytes.len() {
            self.bytes[self.pos] | 0x20
        } else {
            0
        };
        self.pos += 1;
        b
    }
}

// MARK: - Layers

fn parseDec34_ctxnull(txt: &mut Txt, ctxnull: Option<&Context>) -> D128ParseResult {
    let ch_first = txt.nextChar();
    let mut ch = ch_first;
    let sign = ch == ascii_minus;
    if ch == ascii_plus || ch == ascii_minus {
        ch = txt.nextChar();
    }
    if (ch >= ascii_0 && ch <= ascii_9) || ch == ascii_dot {
        let r = parseFiniteValueText(sign, ch, txt, 34);
        if r.status == ParseStatus::SUCCESS {
            let rounding = if let Some(c) = ctxnull {
                c.round
            } else {
                Round::ROUND_TIES_TO_EVEN
            };
            let value = if rounding == Round::ROUND_05_UP {
                // Cold route: toward zero, then fix the last digit (round05_up.rs).
                let tz = Context::with_rounding(Round::ROUND_TOWARD_ZERO);
                let t = finalize_128_ctxnull(
                    r.sign,
                    r.qExp,
                    r.coeff,
                    r.residue,
                    Round::ROUND_TOWARD_ZERO,
                    Some(&tz),
                );
                round05Up_finish_ctxnull(t, &tz, ctxnull)
            } else {
                finalize_128_ctxnull(r.sign, r.qExp, r.coeff, r.residue, rounding, ctxnull)
            };
            return D128ParseResult::success(value);
        }
        return D128ParseResult::failure(r.status);
    }
    let ch_lower = ch | 0x20;
    if ch_lower == ascii_i {
        return parseInfinityText(sign, ch, txt);
    }
    if ch_lower == ascii_n || ch_lower == ascii_s || ch_lower == ascii_q {
        return parseNanText(sign, ch, txt);
    }
    if ch_first == 0 {
        return D128ParseResult::failure(ParseStatus::EMPTY_STRING);
    }
    D128ParseResult::failure(ParseStatus::INVALID_FORMAT)
}

const INFINITY_BYTES: i64 = (ascii_i as i64)
    | ((ascii_n as i64) << 8)
    | ((ascii_f as i64) << 16)
    | ((ascii_i as i64) << 24)
    | ((ascii_n as i64) << 32)
    | ((ascii_i as i64) << 40)
    | ((ascii_t as i64) << 48)
    | ((ascii_y as i64) << 56);

fn parseInfinityText(sign: bool, chFirst: u8, txt: &mut Txt) -> D128ParseResult {
    let mut ch = chFirst | 0x20;
    let mut ch_prev: u8 = 0;
    let mut i: i64 = 0;
    while i < 8 {
        let target = (ushr_64_64(INFINITY_BYTES, i << 3) & 0x7F) as u8;
        if ch != target {
            if ch == 0 {
                break;
            } else {
                return D128ParseResult::failure(ParseStatus::FAILURE_PARSING_INFINITY);
            }
        }
        ch_prev = ch;
        ch = txt.nextCharLowercase();
        i += 1;
    }
    if ch != 0 || (ch_prev != ascii_f && ch_prev != ascii_y) {
        return D128ParseResult::failure(ParseStatus::FAILURE_PARSING_INFINITY);
    }
    D128ParseResult::success(d128_infinity(sign))
}

// Parse `NaN`, `qNaN` or `sNaN` (case-insensitive) with an optional decimal
// payload. The payload may be written bare (`NaN123`) or parenthesised
// (`NaN(123)`); the two spellings produce bit-identical values.
//
// The parenthesised form is positional and balanced: the `(` must follow the
// word immediately, at least one digit must appear, and the `)` must be the
// last character of the input. So `NaN()`, `NaN(1`, `NaN(1]`, `NaN(1)2(3)`
// and `NaN (1)` are all rejected, and `NaN[1]` / `NaN{1}` are not this form
// at all. The payload alphabet stays decimal digits -- this is a
// paren-tolerant spelling of our own payload syntax, not C `strtod`'s
// `NAN(n-char-sequence)`, which reads letters and underscores too.
//
// Rendering never emits parentheses: `NaN(123)` prints back as `NaN123`.
fn parseNanText(sign: bool, chFirst: u8, txt: &mut Txt) -> D128ParseResult {
    let mut ch = chFirst | 0x20;
    let has_s = ch == ascii_s;
    let has_q = ch == ascii_q;
    if has_s || has_q {
        ch = txt.nextCharLowercase();
    }
    if ch != ascii_n || txt.nextCharLowercase() != ascii_a || txt.nextCharLowercase() != ascii_n {
        return D128ParseResult::failure(ParseStatus::FAILURE_PARSING_NAN);
    }
    let mut accumulator: i64 = 0;
    let mut first19accumulator: i64 = 0;
    let mut remaining_digit_count = 0;
    ch = txt.nextChar();
    let has_paren = ch == ascii_lParen;
    if has_paren {
        ch = txt.nextChar();
    }
    let mut payload_digit_count = 0;
    // The loop stops ON the first non-digit rather than failing there, so the
    // terminating character is available to the balance check below.
    while ch >= ascii_0 && ch <= ascii_9 {
        if payload_digit_count < 33 {
            let d = ch.wrapping_sub(ascii_0);
            if payload_digit_count < 19 {
                accumulator = accumulator.wrapping_mul(10).wrapping_add(d as i64);
            } else if payload_digit_count == 19 {
                first19accumulator = accumulator;
                accumulator = d as i64;
                remaining_digit_count = 1;
            } else {
                accumulator = accumulator.wrapping_mul(10).wrapping_add(d as i64);
                remaining_digit_count += 1;
            }
        } else {
            accumulator = 0;
            first19accumulator = 0;
            remaining_digit_count = 0;
        }
        payload_digit_count += 1;
        ch = txt.nextChar();
    }
    if has_paren {
        // at least one digit, and the ')' must be the last character of the input
        if payload_digit_count == 0 || ch != ascii_rParen || txt.nextChar() != 0 {
            return D128ParseResult::failure(ParseStatus::FAILURE_PARSING_NAN);
        }
    } else if ch != 0 {
        // unchanged: a bare payload runs to end of input
        return D128ParseResult::failure(ParseStatus::FAILURE_PARSING_NAN);
    }
    let payload = if first19accumulator == 0 {
        U128(accumulator as u64 as u128)
    } else {
        let c = mulPow10_128_128(first19accumulator, 0, remaining_digit_count);
        add_128_128x128(c.dw0(), c.dw1(), accumulator, 0)
    };
    D128ParseResult::success(d128_nan_64x64(sign, has_s, payload.dw0(), payload.dw1()))
}

fn parseFiniteValueText(
    sign: bool,
    chFirst: u8,
    txt: &mut Txt,
    maxDigitLen: i64,
) -> FiniteParseResult {
    let mut residue = RESIDUE_EXACT;
    let mut has_coefficient_digit = false;
    let mut significant_digit_count: i64 = 0;
    let mut has_dot = false;
    let mut exp_sign = false;

    let mut ch = chFirst;
    verify!("", ch != 0);

    let mut ch_prev: u8 = 0;
    let mut fractional_digit_count: i64 = 0;
    let mut exp: i64 = 0;
    let mut accumulator: i64 = 0;
    let mut first19accumulator: i64 = 0;
    let mut remaining_digit_count: i64 = 0;

    while (ch >= ascii_0 && ch <= ascii_9) || ch == ascii_dot || ch == ascii_underbar {
        if ch >= ascii_0 && ch <= ascii_9 {
            let d = ch.wrapping_sub(ascii_0);
            has_coefficient_digit = true;
            // count after flushing leading zeros
            significant_digit_count += ((significant_digit_count + d as i64) != 0) as i64;
            if significant_digit_count < maxDigitLen + 1 {
                if significant_digit_count < 20 {
                    accumulator = accumulator.wrapping_mul(10).wrapping_add(d as i64);
                } else if significant_digit_count == 20 {
                    first19accumulator = accumulator;
                    accumulator = d as i64;
                    remaining_digit_count = 1;
                } else {
                    accumulator = accumulator.wrapping_mul(10).wrapping_add(d as i64);
                    remaining_digit_count += 1;
                }
            } else if significant_digit_count == maxDigitLen + 1 {
                residue = residueFromDecimalDigit(d as i64);
            } else {
                residue = residueMerge(residue, residueFromDecimalDigit(d as i64));
            }
            fractional_digit_count += has_dot as i64;
        } else if ch == ascii_dot {
            if has_dot {
                return FiniteParseResult::failure(ParseStatus::DOUBLE_DOT);
            }
            if ch_prev == ascii_underbar {
                return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
            }
            has_dot = true;
        } else if ch == ascii_underbar {
            if ch_prev < ascii_0 || ch_prev > ascii_9 {
                return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
            }
        } else {
            crate::verify::impossible("cannot be here");
        }
        ch_prev = ch;
        ch = txt.nextChar();
    }
    if !has_coefficient_digit {
        return FiniteParseResult::failure(ParseStatus::NO_COEFFICIENT_DIGIT);
    }
    if ch_prev == ascii_underbar {
        return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
    }
    if (ch | 0x20) == ascii_e {
        if ch_prev == ascii_underbar {
            return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
        }
        ch_prev = ch;
        ch = txt.nextChar();
        if ch == ascii_minus || ch == ascii_plus {
            exp_sign = ch == ascii_minus;
            ch = txt.nextChar();
        }
        let mut has_exp_digit = false;
        let mut exp_significant_digit_count: i64 = 0;
        while (ch >= ascii_0 && ch <= ascii_9) || ch == ascii_underbar {
            if ch >= ascii_0 && ch <= ascii_9 {
                has_exp_digit = true;
                let e_digit = ch.wrapping_sub(ascii_0);
                exp_significant_digit_count +=
                    ((exp_significant_digit_count | e_digit as i64) != 0) as i64;
                exp = exp
                    .wrapping_mul(10)
                    .wrapping_add(ch.wrapping_sub(ascii_0) as i64);
            } else if ch_prev < ascii_0 || ch_prev > ascii_9 {
                return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
            }
            ch_prev = ch;
            ch = txt.nextChar();
        }
        if ch_prev == ascii_underbar {
            return FiniteParseResult::failure(ParseStatus::INVALID_UNDERSCORE_LOCATION);
        }
        if !has_exp_digit {
            return FiniteParseResult::failure(ParseStatus::NO_EXPONENT_DIGIT);
        }
        if exp_significant_digit_count > 4 {
            exp = 9999;
        }
    }
    if ch != 0 {
        return FiniteParseResult::failure(ParseStatus::UNEXPECTED_CHAR);
    }

    let signed_exp = if exp_sign { -exp } else { exp };
    let q_exp =
        signed_exp - fractional_digit_count + (significant_digit_count - maxDigitLen).max(0);

    let coeff = if first19accumulator == 0 {
        U128(accumulator as u64 as u128)
    } else {
        let c = mulPow10_128_128(first19accumulator, 0, remaining_digit_count);
        add_128_128x128(c.dw0(), c.dw1(), accumulator, 0)
    };

    FiniteParseResult {
        status: ParseStatus::SUCCESS,
        sign,
        qExp: q_exp,
        coeff,
        residue,
    }
}
