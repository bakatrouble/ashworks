//! Golden-file harness: curated ~50-file compile-only corpus.
//!
//! Blessed reference: the **binary** Apache Flex SDK 4.16.1 at `$FLEX_HOME`
//! (`bin/mxmlc` verified working) — never an ant build. See
//! `docs/workflow/reference-build.md` §6/§7 and
//! `docs/workflow/integration-matrix.md` for the coverage matrix.
//!
//! Corpus manifest: `tests/corpus.tsv` (single source of truth; the corpus
//! module parses it, `tests/collect_blessed.sh` reads it too). Tiers/kinds
//! follow `docs/workflow/inventory-corpus.md` §8.
//!
//! Per case the blessed tree holds (under `tests/blessed/cases/<name>/`):
//! exit code (`spec.json`), normalized stdout/stderr (`stdout.txt`,
//! `stderr.txt`), normalized link-report (`link-report.xml`, when the
//! reference emits one), output SWF bytes (`output.swf`, when emitted) plus
//! `swf-meta` fields in `spec.json` (masked-payload hash, volatile windows).
//!
//! Comparison rules: exit code exact; stdout/stderr/link-report exact after
//! normalization; SWF compared as decompressed payload after masking (see
//! allow-listed diffs). Anything NOT listed in [`normalize::ALLOWED_DIFFS`]
//! is a hard failure.
//!
//! The harness needs no third-party crates (SHA-256 is hand-rolled in
//! [`swf`]).

pub mod corpus;
pub mod inflate;
pub mod normalize;
pub mod reference;
pub mod sha256;
pub mod spec;
pub mod swf;
