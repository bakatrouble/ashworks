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

/// Build a compc argv: rewrite `-output`/`-link-report` values into the
/// workdir, never inject flags the reference command did not have.
#[must_use]
pub fn build_compc_argv(case: &CaseInput, work: &Path) -> Vec<String> {
    case.cmd
        .iter()
        .skip(1)
        .map(|arg| rewrite_output_arg(arg, work).0)
        .collect()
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
/// Locate the emitted output. `fallback` mirrors the cli-config
/// fingerprint generator, which — unlike the other areas — scans staged
/// `.swf`/`.swc` candidates when `-output` was never written (`rebless`
/// `swf_tags`): an aborted config-error compile compares against the same
/// leftover fixture the reference recorded.
pub fn find_output(work: &Path, argv: &[String], fallback: bool) -> Option<PathBuf> {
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
    if has_output_flag && !fallback {
        return None;
    }
    if has_output_flag {
        let mut swfs: Vec<PathBuf> = Vec::new();
        collect_swfs(work, &mut swfs);
        swfs.sort();
        if let Some(first) = swfs.into_iter().next() {
            return Some(first);
        }
        let Ok(entries) = std::fs::read_dir(work) else {
            return None;
        };
        let mut swc_paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|e| e == "swc"))
            .collect();
        swc_paths.sort();
        return swc_paths.into_iter().next();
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

/// Locate the written link report: the `-link-report=` target
/// (resolved against the workdir when relative), else the
/// conventional workdir `link-report.xml`. Staged case sources with
/// other `.xml` names (e.g. an external-XML fixture) are never
/// mistaken for the report.
#[must_use]
pub fn link_path(argv: &[String], work: &Path) -> Option<PathBuf> {
    for arg in argv {
        for flag in ["-link-report=", "--link-report="] {
            if let Some(value) = arg.strip_prefix(flag) {
                let path = PathBuf::from(value);
                let path = if path.is_absolute() {
                    path
                } else {
                    work.join(path)
                };
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    let conventional = work.join("link-report.xml");
    conventional.is_file().then_some(conventional)
}

#[cfg(test)]
mod tests {
    use super::link_path;
    use std::path::PathBuf;

    /// Regression (e50-xml-source-broken): a staged non-report `.xml`
    /// fixture must never be mistaken for the link report; only the
    /// configured `-link-report=` target or the conventional
    /// workdir `link-report.xml` counts.
    #[test]
    fn link_path_ignores_staged_xml_fixtures() {
        let work = std::env::temp_dir().join(format!("linkpath-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).expect("scratch dir");
        std::fs::write(work.join("broken.xml"), "<root><a><b></root>").expect("fixture xml");
        std::fs::write(work.join("Main.mxml"), "<s:Application/>").expect("fixture mxml");

        let argv_abs: Vec<String> = vec![
            format!("-link-report={}", work.join("link-report.xml").display()),
            "Main.mxml".to_string(),
        ];
        assert_eq!(link_path(&argv_abs, &work), None);

        let argv_rel: Vec<String> = vec![
            "-link-report=link-report.xml".to_string(),
            "Main.mxml".to_string(),
        ];
        assert_eq!(link_path(&argv_rel, &work), None);
        assert_eq!(link_path(&["Main.mxml".to_string()], &work), None);

        std::fs::write(work.join("link-report.xml"), "<report/>").expect("report");
        let report: PathBuf = work.join("link-report.xml");
        assert_eq!(link_path(&argv_abs, &work), Some(report.clone()));
        assert_eq!(link_path(&argv_rel, &work), Some(report.clone()));
        assert_eq!(link_path(&["Main.mxml".to_string()], &work), Some(report));

        let _ = std::fs::remove_dir_all(&work);
    }
}
