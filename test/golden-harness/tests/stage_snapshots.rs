//! Stage-boundary snapshot tests (R1): tokens / numbered
//! AST / Lowering facts over every `tests/fabricated/**/*.as`.
//!
//! One test per tier so a stage regression localizes to a single
//! failing test name (e.g. a lexer-only change fails
//! `stage_snapshot_tokens` while `stage_snapshot_ast` and
//! `stage_snapshot_facts` stay green). Goldens live under
//! `tests/stage_snapshots_golden/` mirroring the fabricated tree.
//!
//! Bless a tier after verifying the change semantically (AGENTS.md
//! parity scope): `STAGE_SNAPSHOTS_BLESS=1 cargo nextest run -p
//! golden-harness --test stage_snapshots`. Bless rewrites the
//! tier's files and prunes snapshots whose source disappeared.
//!
//! Rebless record (widened NodeIds — program/package/import/case/
//! catch/interface-method now numbered — plus the interface
//! get/set Attrs dedupe): facts id shifts verified as one
//! consistent renumbering per file (161 files byte-identical after
//! id remap); ast shifts are the new interface-method Debug fields
//! only (5 further files); the one remaining content change in
//! both tiers is IBase's accessor Attrs words (get/set are no
//! longer synthesized into `Attrs`).
//!
//! Scoped run: `cargo nextest run -p golden-harness --test
//! stage_snapshots` (pure in-process lex/parse/resolve; no
//! reference SDK, no compiler binary).

use golden_harness::corpus::{manifest_dir, workspace_root};
use golden_harness::stage_snapshot::{
    Tier, fabricated_sources, render_tier, snapshot_dir, snapshot_rel_path,
};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const MAX_REPORTED: usize = 25;

fn bless_mode() -> bool {
    std::env::var("STAGE_SNAPSHOTS_BLESS").is_ok_and(|v| v == "1")
}

/// First differing line between blessed and rendered text, for the
/// failure report (line numbers are 1-based; lines truncated).
fn first_diff(expected: &str, actual: &str) -> String {
    let mut exp = expected.lines();
    let mut act = actual.lines();
    let mut lineno = 0_usize;
    loop {
        lineno += 1;
        match (exp.next(), act.next()) {
            (Some(e), Some(a)) if e == a => {}
            (e, a) => {
                let cut = |s: Option<&str>| -> String {
                    s.map_or("<none>".to_string(), |line| {
                        let mut text: String = line.chars().take(160).collect();
                        if line.chars().count() > 160 {
                            text.push_str("...");
                        }
                        text
                    })
                };
                return format!("line {lineno}: expected {:?} actual {:?}", cut(e), cut(a));
            }
        }
    }
}

/// Every blessed file currently on disk for `tier` (relative to
/// the snapshot dir, forward slashes).
fn blessed_files(dir: &Path, tier: Tier) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if dir.is_dir() {
        collect_blessed(dir, dir, tier, &mut out);
    }
    out
}

fn collect_blessed(root: &Path, dir: &Path, tier: Tier, out: &mut BTreeSet<String>) {
    let read = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()));
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_blessed(root, &path, tier, out);
        } else if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with(tier.suffix()))
        {
            let rel = path
                .strip_prefix(root)
                .unwrap_or_else(|e| panic!("{} under {}: {e}", path.display(), root.display()));
            out.insert(
                rel.components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/"),
            );
        }
    }
}

fn run_tier(tier: Tier) {
    let root = workspace_root();
    let cases = fabricated_sources(&root);
    assert!(
        !cases.is_empty(),
        "no fabricated .as sources discovered under {}",
        root.join("tests").join("fabricated").display()
    );
    let snap_dir = snapshot_dir(&manifest_dir());
    let bless = bless_mode();
    let mut problems: Vec<String> = Vec::new();
    let mut expected_rels: BTreeSet<String> = BTreeSet::new();

    for case in &cases {
        let rel = snapshot_rel_path(&case.rel, tier);
        let rel_display = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        expected_rels.insert(rel_display.clone());
        let bytes = std::fs::read(&case.path)
            .unwrap_or_else(|e| panic!("read {}: {e}", case.path.display()));
        let rendered = render_tier(tier, &bytes, &case.rel);
        let blessed_path = snap_dir.join(&rel);
        if bless {
            if let Some(parent) = blessed_path.parent() {
                std::fs::create_dir_all(parent)
                    .unwrap_or_else(|e| panic!("mkdir {}: {e}", parent.display()));
            }
            std::fs::write(&blessed_path, &rendered)
                .unwrap_or_else(|e| panic!("write {}: {e}", blessed_path.display()));
            continue;
        }
        match std::fs::read_to_string(&blessed_path) {
            Ok(expected) => {
                if expected != rendered {
                    problems.push(format!(
                        "{} [{}]: {}",
                        case.rel,
                        tier.name(),
                        first_diff(&expected, &rendered)
                    ));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                problems.push(format!(
                    "{} [{}]: missing snapshot {}; bless with STAGE_SNAPSHOTS_BLESS=1",
                    case.rel,
                    tier.name(),
                    blessed_path.display()
                ));
            }
            Err(e) => problems.push(format!(
                "{} [{}]: read {}: {e}",
                case.rel,
                tier.name(),
                blessed_path.display()
            )),
        }
    }

    // Stale snapshots (source gone or renamed) fail the tier too:
    // the blessed set must equal the discovered set exactly.
    let on_disk = blessed_files(&snap_dir, tier);
    for stale in on_disk.difference(&expected_rels) {
        let stale_path: PathBuf = snap_dir.join(stale);
        if bless {
            let _ = std::fs::remove_file(&stale_path);
        } else {
            problems.push(format!(
                "stale snapshot {stale} [{}]: no matching fabricated source",
                tier.name()
            ));
        }
    }

    if problems.is_empty() {
        return;
    }
    let shown = problems.len().min(MAX_REPORTED);
    let mut message = format!(
        "stage-snapshot tier '{}': {} problem(s) ({} shown):\n",
        tier.name(),
        problems.len(),
        shown
    );
    for problem in &problems[..shown] {
        let _ = writeln!(message, "  {problem}");
    }
    if problems.len() > shown {
        let _ = writeln!(message, "  ... and {} more", problems.len() - shown);
    }
    panic!("{message}");
}

#[test]
fn stage_snapshot_tokens() {
    run_tier(Tier::Tokens);
}

#[test]
fn stage_snapshot_ast() {
    run_tier(Tier::Ast);
}

#[test]
fn stage_snapshot_facts() {
    run_tier(Tier::Facts);
}
