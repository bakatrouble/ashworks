//! Compc case execution: run the port's `compc` (ashworks-compat), then compare the
//! reference SWC fingerprint (exit, normalized text, entry names/sizes,
//! catalog digest). Sizes jitter when `swc_volatile` is set (names only).

use std::path::{Path, PathBuf};

use super::areas::CaseInput;
use super::catalog_canon::{canon_catalog, canon_catalog_sorted};
use super::diag_shape::mask_diag_shape;
use super::exec::run_with_timeout;
use super::norm::{norm_std, sort_diag_blocks};
use super::outcome::{Outcome, text_outcome};
use super::runner::Ctx;
use super::stage::{build_compc_argv, stage};

/// Run one compc case end to end.
pub fn run(case: &CaseInput, ctx: &Ctx) -> Outcome {
    let fail = |status: &'static str, kind: &str, detail: String| Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status,
        kind: Some(kind.to_string()),
        detail,
        swf_divergence: String::new(),
        link_divergence: String::new(),
    };
    let Some(binary) = &ctx.compc_binary else {
        return fail(
            "diverge",
            "unsupported-tool",
            "ashworks-compat not built".into(),
        );
    };
    let work = ctx.work_root.join(format!("{}-{}", case.area, case.id));
    if let Err(e) = stage(case, &work) {
        return fail("crash", "crash", format!("stage: {e}"));
    }
    let argv = build_compc_argv(case, &work);
    let work_str = work.to_string_lossy().into_owned();
    let (code, raw_out, raw_err, timed_out) = run_with_timeout(
        binary,
        Some("compc"),
        &argv,
        &work,
        &ctx.flex_home,
        ctx.timeout,
    );
    if timed_out {
        return fail("timeout", "timeout", "no exit within timeout".into());
    }
    let Some(code) = code else {
        return fail(
            "crash",
            "crash",
            "no exit code (signal or spawn failure)".into(),
        );
    };
    if code == 101 || code > 125 {
        return fail("crash", "crash", format!("port crashed with exit {code}"));
    }
    if i64::from(code) != case.exit {
        return fail(
            "diverge",
            "exit-code",
            format!("exit: blessed {}, live {code}", case.exit),
        );
    }
    let stdout = String::from_utf8_lossy(&raw_out).into_owned();
    let stderr = String::from_utf8_lossy(&raw_err).into_owned();
    let live_out = sort_diag_blocks(&norm_std(
        &stdout,
        &work_str,
        &ctx.flex_home,
        &ctx.workspace,
    ));
    // DIAG-SHAPE on both sides (see `diag_shape`): the stored Java
    // stack trace and the port's clean line compare equal, with the
    // temp path and exit code still exact.
    let live_err = mask_diag_shape(&sort_diag_blocks(&norm_std(
        &stderr,
        &work_str,
        &ctx.flex_home,
        &ctx.workspace,
    )));
    if live_out != sort_diag_blocks(&case.stdout_exp) {
        return text_outcome(case, "stdout", &case.stdout_exp, &live_out);
    }
    if live_err != mask_diag_shape(&sort_diag_blocks(&case.stderr_exp)) {
        return text_outcome(case, "stderr", &case.stderr_exp, &live_err);
    }
    if let Some(problem) = compare_swc(case, &argv, &work) {
        return fail("diverge", &problem.0, problem.1);
    }
    Outcome {
        id: case.id.clone(),
        area: case.area.to_string(),
        status: "match",
        kind: None,
        detail: String::new(),
        swf_divergence: String::new(),
        link_divergence: String::new(),
    }
}

/// `(kind, detail)` of the first SWC divergence.
pub(super) fn compare_swc(
    case: &CaseInput,
    argv: &[String],
    work: &Path,
) -> Option<(String, String)> {
    let output = compc_output(argv, work);
    let (live_entries, live_catalog) = match &output {
        Some(path) if path.is_dir() => directory_payload(path),
        Some(path) if path.is_file() => archive_payload(path),
        _ => (Vec::new(), None),
    };
    let want = &case.swc_entries;
    if want.is_empty() && case.catalog_sha.is_none() {
        return if live_entries.is_empty() && live_catalog.is_none() {
            None
        } else {
            Some((
                "swc".into(),
                "unexpected SWC output (blessed has none)".into(),
            ))
        };
    }
    let want_names: Vec<&str> = want.iter().map(|(name, _)| name.as_str()).collect();
    let live_names: Vec<&str> = live_entries.iter().map(|(name, _)| name.as_str()).collect();
    if want_names != live_names {
        return Some((
            "swc".into(),
            format!(
                "swc entries: blessed [{}], live [{}]",
                want_names.join(", "),
                live_names.join(", ")
            ),
        ));
    }
    // Tier A note: SWC entry sizes are zip-entry sizes, not tag sizes, and
    // every non-empty compc case is `swc_volatile` (sizes jitter between
    // reference runs and are ignored here), so no ABC verdict is judged
    // by raw size on this path. Hashing the inner library.swf would add
    // strictness on volatile cases (run-varying gen-name/debug strings
    // live inside the ABC), not excuse a size — deliberately not applied.
    //
    // SWC-MASKED-BODY: a stored masked digest compares INSTEAD of
    // compressed size; entries without the field keep size equality.
    // Catalog size (FLEX-32 genco respell): `catalog.xml` entry
    // size depends on spelling (Java trailing spaces vs genco
    // spaced form), so when `catalog_sha256` is stored its size
    // is not judged — the masked catalog hash below judges the
    // content. Applies to any `catalog.xml` entry, never a case.
    if !case.swc_volatile {
        for ((name, want_size), (_, live_size)) in want.iter().zip(&live_entries) {
            if name == "catalog.xml" && case.catalog_sha.is_some() {
                continue;
            }
            if let Some(want_digest) = case.swc_masked.get(name) {
                let live_digest = live_entry_bytes(output.as_deref(), name)
                    .and_then(|bytes| golden_harness::swf::masked_swf_digest(&bytes));
                if live_digest.as_deref() == Some(want_digest.as_str()) {
                    continue;
                }
                return Some((
                    "swc".into(),
                    format!(
                        "entry {name} masked digest: blessed {}, live {}",
                        short(want_digest),
                        live_digest.as_deref().map_or("<unparseable>", short)
                    ),
                ));
            }
            if want_size != live_size {
                return Some((
                    "swc".into(),
                    format!("entry {name} size: blessed {want_size:?}, live {live_size:?}"),
                ));
            }
        }
    }
    if let Some(want_sha) = &case.catalog_sha {
        let live_sha = live_catalog.map(|text| {
            let canon = if case.catalog_scripts_sorted {
                canon_catalog_sorted(&text)
            } else {
                canon_catalog(&text)
            };
            golden_harness::sha256::sha256_hex(canon.as_bytes())
        });
        if live_sha.as_deref() != Some(want_sha.as_str()) {
            return Some((
                "swc".into(),
                format!(
                    "catalog sha: blessed {}, live {}",
                    short(want_sha),
                    live_sha.as_deref().map_or("<none>", short)
                ),
            ));
        }
    }
    None
}

/// Live bytes of one SWC entry: a file in a `-directory=true` output
/// tree, or a ZIP entry of a packaged archive.
fn live_entry_bytes(output: Option<&Path>, name: &str) -> Option<Vec<u8>> {
    match output {
        Some(path) if path.is_dir() => std::fs::read(path.join(name)).ok(),
        Some(path) if path.is_file() => swf_inspect::swc::swc_entry_bytes(path, name),
        _ => None,
    }
}

fn short(text: &str) -> &str {
    text.get(..12).unwrap_or(text)
}

/// Locate the `-output` value (already rewritten into the workdir).
fn compc_output(argv: &[String], work: &Path) -> Option<PathBuf> {
    for arg in argv {
        for flag in ["-output=", "--output="] {
            if let Some(value) = arg.strip_prefix(flag) {
                let path = PathBuf::from(value);
                return Some(if path.is_absolute() {
                    path
                } else {
                    work.join(path)
                });
            }
        }
    }
    None
}

/// Entries and catalog text of a `-directory=true` SWC directory.
fn directory_payload(root: &Path) -> (Vec<(String, Option<u64>)>, Option<String>) {
    let mut entries = Vec::new();
    collect_dir(root, root, &mut entries);
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let catalog = std::fs::read_to_string(root.join("catalog.xml")).ok();
    (entries, catalog)
}

fn collect_dir(root: &Path, dir: &Path, out: &mut Vec<(String, Option<u64>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_dir(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            let size = std::fs::metadata(&path).ok().map(|m| m.len());
            out.push((rel.to_string_lossy().replace('\\', "/"), size));
        }
    }
}

/// Entries and catalog text of a packaged `.swc` ZIP.
fn archive_payload(path: &Path) -> (Vec<(String, Option<u64>)>, Option<String>) {
    match swf_inspect::parse_swc_file(path) {
        Ok(parsed) => {
            let entries = parsed
                .entries
                .iter()
                .map(|e| (e.name.clone(), Some(e.size as u64)))
                .collect();
            (entries, parsed.catalog_xml)
        }
        Err(_) => (Vec::new(), None),
    }
}
