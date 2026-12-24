//! XFL `scripts/*.as` source materialization: folder roots,
//! zip inline entries, and source-path dirs (extracted from
//! `xfl_sources` for the layout cap). Sources are handed to the
//! compiler verbatim: decompiler output is fixed in the
//! decompiler, never rewritten here.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ash_resolve::Source;

use super::compile::CompileRequest;
use crate::mxmlc::staging;

/// Dotted QNames pulled sibling sources provide, from each source's
/// path relative to a source-path directory (`a/b/C.as` → `a.b.C`).
pub(crate) fn pulled_qnames(pulled: &[Source], dirs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for source in pulled {
        let path = Path::new(&source.name);
        for dir in dirs {
            let Ok(rel) = path.strip_prefix(dir) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let dotted = rel
                .trim_end_matches(".as")
                .trim_end_matches(".mxml")
                .replace('/', ".");
            if !dotted.is_empty() && !out.contains(&dotted) {
                out.push(dotted);
            }
            break;
        }
    }
    out
}

/// `pkg.Class` → `pkg/Class.as` (package-relative script path).
pub(crate) fn qname_relpath(qname: &str) -> String {
    format!("{}.as", qname.replace('.', "/"))
}

/// Script sources for the closure: folder packages keep disk
/// file identity; zip packages materialize every `scripts/*.as`
/// entry inline, since PreLink pulls cannot read the archive.
/// Roots are the authored document/linkage files; pulls
/// resolve the rest.
pub(crate) struct ScriptSources {
    pub(crate) roots: Vec<Source>,
    pub(crate) overlays: BTreeMap<PathBuf, String>,
    /// Disk/virtual path string of the document root file
    /// (or first root) for `is_root` unit marking.
    pub(crate) root_target: String,
    pub(crate) source_dirs: Vec<String>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "driver wiring threads the script-source pieces verbatim"
)]
pub(crate) fn script_sources(
    request: &CompileRequest<'_>,
    package: &ash_xfl::XflPackage,
    root_qnames: &[String],
    authored_dirs: &[String],
    cli_dirs: &[String],
    config_dirs: &[String],
    locales: &[String],
    stderr: &mut dyn std::fmt::Write,
) -> Result<ScriptSources, ExitCode> {
    let target = request.target;
    let tokens = &request.tokens;
    let folder = Path::new(target).is_dir();
    let root = Path::new(target);
    let scripts_display = if folder {
        root.join("scripts").to_string_lossy().into_owned()
    } else {
        format!("{}/scripts", target.trim_end_matches('/'))
    };
    let mut overlays: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut roots: Vec<Source> = Vec::new();
    let mut root_target = String::new();
    if folder {
        let scripts_dir = root.join("scripts");
        for qname in root_qnames {
            let path = scripts_dir.join(qname_relpath(qname));
            if !path.is_file() {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: XFL scripts source not found for {qname} (scripts/{})",
                    qname_relpath(qname)
                );
                return Err(ExitCode::from(1));
            }
            if root_target.is_empty() {
                root_target = path.to_string_lossy().into_owned();
            }
            let mut source = Source::file(&path, ash_resolve::mime::AS);
            source.is_root = true;
            roots.push(source);
        }
    } else {
        let entries = package.entries().map_err(|_| ExitCode::from(1))?;
        let script_entries: Vec<String> = entries
            .iter()
            .map(|e| e.name.clone())
            .filter(|name| {
                name.to_ascii_lowercase().starts_with("scripts/")
                    && name.to_ascii_lowercase().ends_with(".as")
            })
            .collect();
        let root_rels: HashSet<String> = root_qnames
            .iter()
            .map(|q| format!("scripts/{}", qname_relpath(q)))
            .collect();
        for name in &script_entries {
            let Ok(text) = package.read_text(name) else {
                continue;
            };
            let display = format!("{}/{name}", target.trim_end_matches('/'));
            if root_target.is_empty() && root_rels.contains(name) {
                root_target.clone_from(&display);
            }
            let mut source = Source::inline(display, ash_resolve::mime::AS, text);
            source.is_root = root_rels.contains(name);
            roots.push(source);
        }
        for rel in &root_rels {
            if !script_entries.iter().any(|name| name == rel) {
                let _ = writeln!(
                    stderr,
                    "{target}: Error: XFL scripts source not found ({rel})"
                );
                return Err(ExitCode::from(1));
            }
        }
        if root_target.is_empty() {
            root_target.clone_from(&scripts_display);
        }
    }
    // Editor unsaved-buffer overlays pass through unchanged.
    if let Some(user) = &request.overlays {
        for (path, text) in *user {
            overlays.insert(path.clone(), text.clone());
        }
    }
    let mut dirs = staging::paths::source_path_dirs(
        &scripts_display,
        cli_dirs,
        config_dirs,
        &tokens.flexlib,
        locales,
    );
    for (index, dir) in authored_dirs.iter().enumerate() {
        let at = (index + 1).min(dirs.len());
        if !dirs.contains(dir) {
            dirs.insert(at, dir.clone());
        }
    }
    Ok(ScriptSources {
        roots,
        overlays,
        root_target,
        source_dirs: dirs,
    })
}

/// Authored `AS3PackagePaths` entries resolved against the
/// package root (folder disk paths or zip-virtual strings).
pub(crate) fn authored_source_dirs(
    package: &ash_xfl::XflPackage,
    folder: bool,
    target: &str,
) -> Vec<String> {
    let Some(raw) = package
        .parse_publish_settings()
        .ok()
        .flatten()
        .and_then(|s| {
            s.active()
                .and_then(|p| p.flash.as_ref())
                .and_then(|f| f.as3_package_paths.clone())
        })
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for piece in raw.split([';', ',']) {
        let piece = piece.trim().trim_matches('"');
        if piece.is_empty() || piece == "." {
            continue;
        }
        if folder {
            out.push(Path::new(target).join(piece).to_string_lossy().into_owned());
        } else {
            out.push(format!("{}/{piece}", target.trim_end_matches('/')));
        }
    }
    out
}
