//! Golden-file harness: curated compile-only corpus.
//!
//! Reference compiler: the **binary** Apache Flex SDK 4.16.1 at `$FLEX_HOME`
//! (`bin/mxmlc` verified working) — never an ant build. See
//! `docs/workflow/reference-build.md` §6/§7 and
//! `docs/workflow/integration-matrix.md` for the coverage matrix.
//!
//! Corpus manifest: `tests/corpus.tsv` (single source of truth; the corpus
//! module parses it, `tests/collect_blessed.sh` reads it too). Tiers/kinds
//! follow `docs/workflow/inventory-corpus.md` §8.
//!
//! Per case the reference tree holds:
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
//! SHA-256 is hand-rolled in [`swf`]; dependencies are the workspace
//! `swf-inspect` crate, used by [`swf_diff`] to describe the first
//! semantic divergence when SWF bytes differ, and the `abc` crate,
//! used by [`verify`] to check every reference SWF's ABC units.
//!
//! ABC verification is opt-in (`VERIFY_ABC=1`): each produced SWF is
//! compared with its reference; failures beyond the allow-list fail the
//! test.

pub mod abc_canon;
pub(crate) mod abc_canon_encode;
pub(crate) mod abc_canon_hash;
pub(crate) mod abc_canon_keys;
pub(crate) mod abc_canon_parse;
pub(crate) mod abc_canon_shape;
pub(crate) mod abc_ops;
pub mod corpus;
pub mod corpus_stage;
pub mod font3_cmp;
pub mod inflate;
pub mod normalize;
pub mod parity_compile;
pub(crate) mod parity_mask;
pub mod reference;
pub mod reference_sdk;
pub mod sha256;
pub mod shape_cmp;
pub mod spec;
pub mod sprite3_cmp;
pub mod sprite_cmp;
pub mod stage_snapshot;
mod stage_snapshot_kind;
pub mod swf;
pub mod swf_diff;
pub mod swf_parity;
mod swf_parity_runs;
pub mod verify;
