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
//! SHA-256 is hand-rolled in [`swf`]; dependencies are the workspace
//! `swf-inspect` crate, used by [`swf_diff`] to describe the first
//! semantic divergence when SWF bytes differ, and the `abc` crate,
//! used by [`verify`] to check every corpus SWF's ABC units.
//!
//! ABC verification is opt-in (`VERIFY_ABC=1`): the fabricated test
//! verifies each port-produced SWF and the blessed test verifies each
//! reference `output.swf`; failures beyond the allow-list in
//! `tests/fabricated/verify-allowlist.tsv` fail the test.

pub mod corpus;
pub mod inflate;
pub mod normalize;
pub mod reference;
pub mod sha256;
pub mod spec;
pub mod swf;
pub mod swf_diff;
pub mod verify;
