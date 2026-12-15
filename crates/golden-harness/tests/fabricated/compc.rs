//! Compc case execution: run the port's `compc-cli`, then compare the
//! reference SWC fingerprint (exit, normalized text, entry names/sizes,
//! catalog digest). Sizes jitter when `swc_volatile` is set (names only).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};

use super::areas::CaseInput;
use super::diag_shape::mask_diag_shape;
use super::exec::run_with_timeout;
use super::json::{canon_catalog, canon_catalog_sorted};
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
        return fail("diverge", "unsupported-tool", "compc-cli not built".into());
    };
    let work = ctx.work_root.join(format!("{}-{}", case.area, case.id));
    if let Err(e) = stage(case, &work) {
        return fail("crash", "crash", format!("stage: {e}"));
    }
    let argv = build_compc_argv(case, &work);
    let work_str = work.to_string_lossy().into_owned();
    let (code, raw_out, raw_err, timed_out) =
        run_with_timeout(binary, &argv, &work, &ctx.flex_home, ctx.timeout);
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
fn compare_swc(case: &CaseInput, argv: &[String], work: &Path) -> Option<(String, String)> {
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
    if !case.swc_volatile {
        for ((name, want_size), (_, live_size)) in want.iter().zip(&live_entries) {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::super::areas::CaseInput;
    use super::super::link::SizeMode;
    use super::super::tags::TagTable;
    use super::compare_swc;

    // Same synthetic SWF vectors as the unit digest tests: FWS with
    // ProductInfo/EnableDebugger2/Metadata/DoABC(PATH_A), and the
    // masked digest both twins produce for it.
    const SWF_A: &str = "46575309b1000000000c0000005a0a0300000006000000041015cd5b0700000000c71162b3020100000e1075194e4f2d50415353574f52440062133c64633a646174653e323032362d30312d30313c2f64633a646174653e68656c6c6fbf144c00000000000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c01294700000000";
    const DIGEST_A: &str = "bcaa68fe1ca0a683c567dd28df1b9c923b554caf6800fe973c700d1a4f7b14aa";
    const PATH_A: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
    const PATH_OTHER: &str = "00000000746573740010002e0000000004142f746d702f6161613b3b4f746865722e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
            .collect()
    }

    fn find_subslice(hay: &[u8], needle: &[u8]) -> usize {
        hay.windows(needle.len())
            .position(|w| w == needle)
            .expect("subsequence present")
    }

    fn swap_doabc(swf: &[u8], new_payload: &[u8]) -> Vec<u8> {
        let old_payload = unhex(PATH_A);
        let at = find_subslice(swf, &old_payload);
        let mut out = Vec::with_capacity(swf.len() + new_payload.len());
        out.extend_from_slice(&swf[..at]);
        out.extend_from_slice(new_payload);
        out.extend_from_slice(&swf[at + old_payload.len()..]);
        let delta = i64::try_from(new_payload.len()).expect("len fits i64")
            - i64::try_from(old_payload.len()).expect("len fits i64");
        for field_at in [at - 4, 4] {
            let cur = i64::from(u32::from_le_bytes([
                out[field_at],
                out[field_at + 1],
                out[field_at + 2],
                out[field_at + 3],
            ]));
            let next = u32::try_from(cur + delta).expect("len fits");
            out[field_at..field_at + 4].copy_from_slice(&next.to_le_bytes());
        }
        out
    }

    fn stage_dir(test_name: &str, library: &[u8]) -> PathBuf {
        let work = std::env::temp_dir().join(format!(
            "golden-swc-mask-{}-{test_name}",
            std::process::id()
        ));
        let out_dir = work.join("out56");
        std::fs::create_dir_all(&out_dir).expect("mkdir");
        std::fs::write(out_dir.join("catalog.xml"), b"0123456789").expect("catalog");
        std::fs::write(out_dir.join("library.swf"), library).expect("library");
        work
    }

    fn case(masked: BTreeMap<String, String>, library_size: u64) -> CaseInput {
        CaseInput {
            area: "link-swc",
            id: "synthetic-swc-mask".to_string(),
            dir: PathBuf::new(),
            cmd: Vec::new(),
            exit: 0,
            stdout_exp: String::new(),
            stderr_exp: String::new(),
            link_sha: None,
            dump_sha: None,
            tags: Vec::new(),
            swf_abc_sha256: None,
            swf_volatile: false,
            names_only: false,
            table: TagTable::Css,
            swc_entries: vec![
                ("catalog.xml".to_string(), Some(10)),
                ("library.swf".to_string(), Some(library_size)),
            ],
            swc_volatile: false,
            catalog_sha: None,
            swc_masked: masked,
            inject_lr_output: false,
            size_mode: SizeMode::Keep,
            debug_sizes_on_volatile: false,
            catalog_scripts_sorted: false,
        }
    }

    fn compare(work: &Path, case: &CaseInput) -> Option<(String, String)> {
        let argv = vec!["-output=out56".to_string()];
        compare_swc(case, &argv, work)
    }

    #[test]
    fn masked_field_replaces_size_and_masks() {
        // Live variant: different date/reserved/dc-date bytes only.
        let mut live = unhex(SWF_A);
        let date_at = find_subslice(&live, &1_111_111_111_111u64.to_le_bytes());
        live[date_at..date_at + 8].copy_from_slice(&2_222_222_222_222u64.to_le_bytes());
        let reserved_at = find_subslice(&live, &[0x75, 0x19]);
        live[reserved_at..reserved_at + 2].copy_from_slice(&[0, 0]);
        let work = stage_dir("masked-ok", &live);
        let mut masked = BTreeMap::new();
        masked.insert("library.swf".to_string(), DIGEST_A.to_string());
        // Blessed size deliberately wrong: digest must replace it.
        let case = case(masked, 999);
        assert_eq!(compare(&work, &case), None);
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn masked_field_content_mutation_diverges() {
        let live = swap_doabc(&unhex(SWF_A), &unhex(PATH_OTHER));
        let work = stage_dir("masked-bad", &live);
        let mut masked = BTreeMap::new();
        masked.insert("library.swf".to_string(), DIGEST_A.to_string());
        let case = case(masked, 999);
        let out = compare(&work, &case).expect("must diverge");
        assert_eq!(out.0, "swc");
        assert!(out.1.contains("masked digest"), "detail: {}", out.1);
        let _ = std::fs::remove_dir_all(&work);
    }

    #[test]
    fn absent_masked_field_keeps_size_equality() {
        let live = unhex(SWF_A);
        let work = stage_dir("size-mode", &live);
        let ok = case(BTreeMap::new(), live.len() as u64);
        assert_eq!(compare(&work, &ok), None);
        let bad = case(BTreeMap::new(), 999);
        let out = compare(&work, &bad).expect("size must still diverge");
        assert!(out.1.contains("size"), "detail: {}", out.1);
        let _ = std::fs::remove_dir_all(&work);
    }
}
