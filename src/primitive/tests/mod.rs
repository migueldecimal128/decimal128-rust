// In-crate test tree for the Primitive tier — the per-wave ground-truth tests,
// gathered here and gated `#[cfg(test)]` (compiled out of every non-test build).
// White-box (`pub(crate)`) tests must live in the crate; an external `tests/`
// crate sees only the public API.

mod div192;
mod recipmul;
mod recipmul192;
mod recipmul256;
mod u256_div;
mod u320;
mod wave1;
mod wave2;
mod wave3;
mod wave5;
