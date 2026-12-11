# Fuzzing (sketch — cargo-fuzz NOT installed on this box)

Scanner-level fuzzing for the future `flex-mxml` and `asc-frontend`
scanners. Status: **seeds only**; targets are sketches awaiting the scanner
APIs and a nightly toolchain with `cargo-fuzz`.

## Layout

- `fuzz_targets/fuzz_mxml_scan.rs` — libFuzzer entry for MXML scanning.
- `fuzz_targets/fuzz_asc_scan.rs` — libFuzzer entry for ASC scanning.
- `seeds/mxml/` (6), `seeds/asc/` (6) — starter corpus. Half are real
  SDK-tree excerpts (minimal app, HelloWorld view, Rect comp, VO class,
  loader, FlexUnit test); half are scanner edge cases (empty, unterminated
  tag/comment/string, 40-deep nesting, generics+E4X+regex).
- `Cargo.toml` — sketch manifest, deliberately **not** a workspace member
  (it needs nightly + `libfuzzer-sys`, unavailable offline).

## Wiring checklist (when scanner APIs land)

1. `rustup toolchain install nightly`, `cargo install cargo-fuzz`.
2. Uncomment the `flex-mxml` / `asc-frontend` path deps in `fuzz/Cargo.toml`.
3. Replace the `TODO` lines in the targets with the real `scan()` calls.
4. `cargo fuzz run fuzz_mxml_scan seeds/mxml -- -max_len=65536`.
5. Promote crashing inputs to regression tests in the owning crate.

## Golden-harness link

`tests/golden.rs::fuzz_seeds_present` asserts both seed dirs exist with
≥6 files, so seed regressions fail `cargo test -p golden-harness` without
needing libFuzzer at all.
