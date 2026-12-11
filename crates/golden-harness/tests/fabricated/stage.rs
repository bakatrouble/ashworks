//! Case staging and artifact location for the fabricated parity harness.
//!
//! Each case stages its sources into a fresh workdir (like the reference
//! `rebless.sh`: copy everything except the fingerprint files), builds the
//! port argv from the reference command, and locates the emitted outputs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::{Path, PathBuf};

use super::areas::CaseInput;

const SKIP_FILES: [&str; 3] = ["fingerprint.json", "expect.json", "case.json"];

/// Recreate `work` and copy the case sources into it.
pub fn stage(case: &CaseInput, work: &Path) -> Result<(), String> {
    if work.exists() {
        std::fs::remove_dir_all(work).map_err(|e| format!("clear {}: {e}", work.display()))?;
    }
    std::fs::create_dir_all(work).map_err(|e| format!("mkdir {}: {e}", work.display()))?;
    let entries =
        std::fs::read_dir(&case.dir).map_err(|e| format!("read {}: {e}", case.dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if SKIP_FILES.contains(&name.as_str()) {
            continue;
        }
        let src = entry.path();
        let dst = work.join(&name);
        if src.is_dir() {
            copy_tree(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).map_err(|e| format!("copy {}: {e}", src.display()))?;
        }
    }
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let entries = std::fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let dst_path = dst.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &dst_path)?;
        } else {
            std::fs::copy(entry.path(), &dst_path)
                .map_err(|e| format!("copy {}: {e}", entry.path().display()))?;
        }
    }
    Ok(())
}

/// Build our argv from the reference command: drop the tool word (`mxmlc`
/// or `compc`), rewrite `-link-report`/`-output`/`-dump-config` values to
/// the workdir, and (for the always-instrumented areas) append them when
/// absent.
#[must_use]
pub fn build_argv(case: &CaseInput, work: &Path) -> Vec<String> {
    let mut argv: Vec<String> = Vec::new();
    let mut has_lr = false;
    let mut has_out = false;
    for arg in case.cmd.iter().skip(1) {
        let (replaced, is_lr, is_out) = rewrite_output_arg(arg, work);
        has_lr = has_lr || is_lr;
        has_out = has_out || is_out;
        argv.push(replaced);
    }
    if case.inject_lr_output {
        if !has_lr {
            argv.push(format!(
                "-link-report={}",
                work.join("link-report.xml").display()
            ));
        }
        if !has_out {
            argv.push(format!("-output={}", work.join("output.swf").display()));
        }
    }
    argv
}

fn rewrite_output_arg(arg: &str, work: &Path) -> (String, bool, bool) {
    for (flag, is_lr, is_out) in [
        ("-link-report=", true, false),
        ("--link-report=", true, false),
        ("-output=", false, true),
        ("--output=", false, true),
        ("-dump-config=", false, false),
        ("--dump-config=", false, false),
    ] {
        if let Some(value) = arg.strip_prefix(flag) {
            let path = Path::new(value);
            let abs = if path.is_absolute() {
                path.to_path_buf()
            } else {
                work.join(path)
            };
            return (format!("{flag}{}", abs.display()), is_lr, is_out);
        }
    }
    (arg.to_string(), false, false)
}

/// Find the output artifact the reference would have fingerprinted: the
/// `-output=` target only. The area generators fingerprint exactly
/// `work/output.swf` (always injected where `inject_lr_output` holds), so
/// a missing target means "no output" — falling back to a workdir scan
/// would trip over shipped `.swc` inputs on failed compiles.
#[must_use]
pub fn find_output(work: &Path, argv: &[String]) -> Option<PathBuf> {
    let mut has_output_flag = false;
    for arg in argv {
        for flag in ["-output=", "--output="] {
            if let Some(value) = arg.strip_prefix(flag) {
                has_output_flag = true;
                let path = PathBuf::from(value);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    if has_output_flag {
        return None;
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    collect_swfs(work, &mut cands);
    cands.sort();
    cands.into_iter().next()
}

fn collect_swfs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_swfs(&path, out);
        } else if path.extension().is_some_and(|e| e == "swf" || e == "swc") {
            out.push(path);
        }
    }
}

/// Locate the written `-dump-config` file, if any.
#[must_use]
pub fn dump_path(argv: &[String], work: &Path) -> Option<PathBuf> {
    for arg in argv {
        for flag in ["-dump-config=", "--dump-config="] {
            if let Some(value) = arg.strip_prefix(flag) {
                return Some(PathBuf::from(value));
            }
        }
    }
    let cand = work.join("dump.xml");
    cand.is_file().then_some(cand)
}

/// Locate the written link report: the `-link-report=` target, else the
/// conventional workdir file, else any non-dump `*.xml`.
#[must_use]
pub fn link_path(argv: &[String], work: &Path) -> Option<PathBuf> {
    for arg in argv {
        for flag in ["-link-report=", "--link-report="] {
            if let Some(value) = arg.strip_prefix(flag) {
                let path = PathBuf::from(value);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    let mut cands: Vec<PathBuf> = vec![work.join("link-report.xml")];
    if let Ok(entries) = work.read_dir() {
        cands.extend(entries.flatten().map(|e| e.path()).filter(|p| {
            p.extension().is_some_and(|e| e == "xml")
                && p.file_name().is_some_and(|n| n != "dump.xml")
        }));
    }
    cands.into_iter().find(|p| p.is_file())
}
