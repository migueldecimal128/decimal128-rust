// In-crate test tree for the Core tier. White-box (`pub(crate)`) tests must live
// in the crate — an external `tests/` crate sees only the public API — so they
// are gathered here, gated `#[cfg(test)]` (compiled out of every non-test
// build). `wave_*` are the per-wave unit tests; `rosetta` is the conformance
// harness (std-only, since it reads the corpora from the filesystem).

mod codec_hex;
mod d48;
#[cfg(feature = "std")]
mod d48_bounds;
mod d48_constants;
#[cfg(feature = "std")]
mod d48_gap_lines;
mod d48_n_edges;
mod nan_paren_payload;
#[cfg(feature = "std")]
mod result_digest;

mod wave_a;
mod wave_b;
mod wave_c;
mod wave_d;
mod wave_f;
mod wave_g;
mod wave_h;
mod wave_i;
mod wave_j;

#[cfg(feature = "std")]
mod rosetta;
