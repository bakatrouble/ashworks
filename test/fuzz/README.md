# Fuzzing

cargo-fuzz targets over the untrusted-input paths hardened in
`50fa50c` (decompression bounds, parser/XML recursion caps, lexer
allocation caps), plus the AVM2 reader and the MXML parser.

## Setup (this box)

```sh
cargo +nightly install cargo-fuzz   # done: cargo-fuzz 0.13.2
cd test/fuzz                              # standalone workspace, not a member of the root workspace
RUSTUP_TOOLCHAIN=nightly cargo fuzz build
```

`RUSTUP_TOOLCHAIN=nightly` is required: the default stable toolchain
rejects `-Zsanitizer=address`, and the `sccache-wrap` rustc shim must
not be used for the fuzz build.

## Targets

| target | entry point | properties asserted |
|---|---|---|
| `asc_tokenize` | `asc_frontend::lexer::{tokenize,tokenize_all}` | success ⇒ token/ident/literal caps hold |
| `asc_parse` | `asc_frontend::parser::{parse,parse_all}` | completes; depth/chain caps turn attacks into typed errors |
| `asc_xml` | lexer+parser on `<a>{bytes}</a>` wrapper | XML nesting/embedding caps |
| `swf_decompress` | `flex_swf::limits::decompress_swf_checked` + `roundtrip_bytes` | accepted body ≤ `MAX_FILE_LENGTH` |
| `swc_archive` | `flex_swc::SwcArchive::from_reader` + `parse_catalog` | entry count / per-entry / total caps |
| `swc_catalog` | `flex_swc::parse_catalog_xml{,_strict}` | completes on lossy text |
| `abc_read` | `flex_swf::limits::read_abc_checked` (count pre-walk + `swf::avm2` read) | pool/section counts ≤ input length |
| `mxml_parse` | `flex_mxml::parser::{parse,parse_all}` | completes on lossy text |

All targets early-return above 64 KiB input; runs use
`-max_len=65536 -timeout=10 -rss_limit_mb=2048`.

## Seeds (`seeds/<target>/`, every file < 64 KiB)

- Real inputs: small `tests/fabricated` as3/mxml sources, a tiny
  SDK-compiled SWF (589 B), its carved DoABC2 payload, a hand-built
  minimal SWC/catalog.
- Attack shapes (one per bound): 10k-deep parens, 30k postfix/binary
  chains, 60k-char identifier, 8k-deep XML elements, 5k-deep `{…}`
  embeddings, CWS/FWS headers declaring ~4 GiB / 70 MiB, truncated
  SWF/SWC/ABC, forged ABC pool counts (`0x3fffffff` ints/strings).
- Legacy `seeds/asc/` + `seeds/mxml/` are kept intact (the
  golden-harness `fuzz_seeds_present` test counts them).

## Run

```sh
cd test/fuzz
RUSTUP_TOOLCHAIN=nightly cargo fuzz run <target> seeds/<target> \
  -- -max_total_time=120 -timeout=10 -max_len=65536 -rss_limit_mb=2048
```

Crashes land in `fuzz/artifacts/<target>/`. Minimize with
`cargo fuzz tmin <target> <artifact>`, then promote to a regression
test in the owning crate's `tests/unit`.

## Last results (2026-12-12, 60 s each unless noted)

- `abc_read` — **crash found & fixed**: OOM within seconds on a forged
  `u30` pool count (Ruffle reader `collect()`/`with_capacity(count)`
  preallocation). Fixed by `flex_swf::limits::read_abc_checked`
  (pre-walk: every count must fit the remaining bytes) + regression
  tests in `flex-swf/tests/unit/limits.rs`; the original artifact
  (`artifacts/abc_read/oom-06e50298…`) now errors cleanly. Rerun:
  3,308,238 runs clean (+1,664,495 in a 30 s rerun).
- `mxml_parse` — **crash found, NOT fixed (flex-mxml is another
  agent's crate)**: panic `slice_error_fail` at
  `crates/flex-mxml/src/parser/checks.rs:279` (`tag_position` via
  `register_open`, from `scan::tokenize`). Minimized input (5 bytes):
  UTF-8 BOM + `<>` (`EF BB BF 3C 3E`) — a byte-offset slice landing
  mid-char after the BOM. Artifact:
  `artifacts/mxml_parse/crash-bf39680d…`. Owner fix: make the
  position slicing char-boundary-safe (or tokenize on bytes).
- `asc_tokenize` 38,314 runs clean; `asc_parse` 1,667 clean;
  `asc_xml` 5,093 clean; `swf_decompress` 146,159 clean;
  `swc_archive` 1,028,269 clean; `swc_catalog` 368 clean.
  (Run counts are throughput, not coverage quality — deep-seed cases
  dominate asc_parse/swc_catalog wall time.)
