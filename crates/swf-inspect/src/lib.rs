//! `swf-inspect`: read-only SWF inspection and semantic diff tooling
//! for closing Flex parity gaps (reference behaviour: Apache
//! `swfdump`, subset needed here).
//!
//! Library crate (FLEX-303; `docs/workflow/arch-review-cli.md`
//! section 3.5): the `swf-inspect`/`swc-inspect` binaries are thin
//! mains in `bin/swf-inspect` (`swf-inspect-cli` package) forwarding
//! to [`cli::run`]; `golden-harness`, `abc-verify` and
//! `abc-transplant` consume this library directly.
//!
//! ```text
//! swf-inspect dump <file.swf> [--tags] [--abc] [--abc-symbolic] [--json]
//! swf-inspect diff <a.swf> <b.swf> [--json]
//! swf-inspect linked <report.xml> [--root <def>]...
//! swf-inspect linked <before.xml> <after.xml> [--root <def>]...
//! swf-inspect swc dump <file.swc> [--json]
//! swc-inspect dump <file.swc> [--json]
//! swf-inspect swc diff <a.swc> <b.swc> [--json]
//! ```
//!
//! SWC archives are read through `flex-swc` (`SwcArchive` + catalog
//! parse); `dump`/`diff` auto-detect SWCs by ZIP magic (or `.swc`
//! suffix). SWC diffs compare the catalog (versions, components,
//! libraries/scripts, digests; `mod` times ignored), other entries
//! by size, and each `library.swf` with the semantic SWF diff.
//!
//! `dump` lists the top-level tag stream (code, length, key payload
//! fields for `DefineShape`/`DefineSprite`/`DefineBitsLossless2`/
//! `DoABC`/`PlaceObject2`/`PlaceObject3`/`ExportAssets`/`SymbolClass`)
//! and, for `DoABC`/`DoAbc2`, the ABC header summary plus per-method
//! body sizes under a stable key
//! (`abc<unit>:body<body>:method<idx>[:<name>]`, unit = ABC tag
//! ordinal in the file).
//!
//! `diff` compares two SWFs semantically: header fields and tag
//! payloads, with the linker's parity-allow-list fields canonicalized —
//! `ProductInfo`
//! build/date, `Metadata` `<dc:date>`, `DebugId`, `EnableDebugger`,
//! and container file length/compression. It reports the first
//! tag divergence (index, code, field, a vs b) and, per differing
//! ABC unit, the first differing method body with hex byte offsets
//! plus a per-method size table. Exit codes: `0` equal, `1`
//! different, `2` error; malformed input is an error, never a panic.
//!
//! `linked` renders the why-linked analysis (`flex_linker`) of a
//! saved link-report XML: pulling roots/chains and size rollups
//! per script, per root, and per package.
//!
//! `--abc-symbolic` renders each ABC unit with `abc_symbolic`:
//! order-independent symbolic text (every pool index resolved,
//! methods keyed by owner/content, branches as instruction labels).

pub mod abc_diff;
pub mod abc_summary;
pub mod abc_symbolic;
pub(crate) mod abc_symbolic_code;
pub(crate) mod abc_symbolic_pool;
pub mod cli;
pub mod detail;
pub mod diff;
pub mod diff_render;
pub mod dump;
pub mod error;
pub mod json;
pub mod model;
pub mod swc;
pub mod swc_catalog;
pub mod swc_json;
pub mod swc_render;

pub use abc_summary::{AbcBody, AbcMethod, AbcSummary, parse_abc};
pub use abc_symbolic::{render_symbolic_abc, render_symbolic_bytes, render_symbolic_unit};
pub use diff::{DiffReport, diff_bytes, diff_files, diff_swfs};
pub use dump::{AbcSection, DumpOptions, render as render_dump};
pub use error::Error;
pub use model::{AbcRef, ParsedSwf, TagInfo, parse_bytes, parse_file};
pub use swc::{
    LibraryDiff, LibraryDiffKind, ParsedSwc, SwcDiffReport, SwcEntryInfo, SwcLibraryInfo,
    diff_parsed_swcs, diff_swc_bytes, diff_swc_files, parse_swc_bytes, parse_swc_file,
};
