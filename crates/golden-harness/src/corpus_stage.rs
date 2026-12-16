//! Corpus staging plans (`root:`/`sib:`/`pkg:` flags): which SDK
//! files land where in a compile workdir, and the pure path/glob
//! helpers behind the plan. Split from `corpus.rs` for the layout
//! line cap; mirrored by `tests/collect_blessed.sh` and
//! `tests/coverage/measure.sh` (see `docs/workflow/integration-multifile.md`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::corpus::Case;

/// One `sib:<glob>[=<dest-dir>]` staging declaration: files matching
/// `glob` (relative to the case source's SDK directory; `*` inside a
/// segment, `**` across segments) are staged beside the staged source
/// at their source-relative path, or into `dest` (a directory relative
/// to the staged source directory) when given. Composite skins
/// (slice 7) stage sibling `.mxml` skin files this way — same-dir
/// globs land at their package path beside the main source and
/// resolve through the workdir `sourcepath:.` root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiblingSpec {
    pub glob: &'static str,
    pub dest: Option<&'static str>,
}

/// One `asset:<src>=<dest>` staging declaration (see
/// [`Case::asset_specs`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetSpec {
    pub src: &'static str,
    pub dest: &'static str,
}

impl Case {
    /// SDK-relative staging root from a `root:<prefix>` flag: the main
    /// source is staged at `<prefix>`-relative depth under the workdir
    /// (so `../../` asset references resolve inside the workdir), and
    /// `sib:` destinations anchor at that staged directory.
    #[must_use]
    pub fn stage_root_prefix(&self) -> Option<&'static str> {
        self.flags
            .split(',')
            .find_map(|flag| flag.strip_prefix("root:"))
    }

    /// Checked-in binary asset specs from `asset:<src>=<dest>` flags:
    /// `src` is relative to `tests/assets/` in this repo (vendored
    /// binaries the SDK source tree does not carry, e.g. the bin
    /// SDK's compiled `flex_skins.swf`), `dest` is the workdir-
    /// relative destination. In flag order.
    #[must_use]
    pub fn asset_specs(&self) -> Vec<AssetSpec> {
        self.flags
            .split(',')
            .filter_map(|flag| flag.strip_prefix("asset:"))
            .map(|spec| match spec.split_once('=') {
                Some((src, dest)) => AssetSpec { src, dest },
                None => AssetSpec {
                    src: spec,
                    dest: spec.rsplit('/').next().unwrap_or(spec),
                },
            })
            .collect()
    }

    /// Sibling staging specs from `sib:` flags, in flag order.
    #[must_use]
    pub fn sibling_specs(&self) -> Vec<SiblingSpec> {
        self.flags
            .split(',')
            .filter_map(|flag| flag.strip_prefix("sib:"))
            .map(|spec| match spec.split_once('=') {
                Some((glob, dest)) => SiblingSpec {
                    glob,
                    dest: Some(dest),
                },
                None => SiblingSpec {
                    glob: spec,
                    dest: None,
                },
            })
            .collect()
    }

    /// Workdir-relative path of the staged main source: `src` minus
    /// the `root:` prefix (or the bare basename without one).
    #[must_use]
    pub fn staged_rel_src(&self) -> String {
        match self.stage_root_prefix() {
            Some(prefix) => {
                let rest = self.src.strip_prefix(prefix).unwrap_or_else(|| {
                    panic!(
                        "case {}: root:{prefix} is not a prefix of src {}",
                        self.name, self.src
                    )
                });
                let rest = rest.strip_prefix('/').unwrap_or(rest);
                assert!(
                    !rest.is_empty() && normalize_rel(rest).is_some(),
                    "case {}: staged rel src escapes workdir: {rest}",
                    self.name
                );
                rest.to_string()
            }
            None => self.src.rsplit('/').next().unwrap_or(self.src).to_string(),
        }
    }

    /// Every file staging must copy for this case: `(absolute SDK
    /// source, workdir-relative destination)` pairs — the main source,
    /// `pkg:` `.fxg` siblings, and `sib:` glob matches. Destinations
    /// are lexically normalized and guaranteed inside the workdir.
    pub fn staged_files(&self, sdk_root: &Path) -> Result<Vec<(PathBuf, String)>, String> {
        let mut out = vec![(sdk_root.join(self.src), self.staged_rel_src())];
        let src_dir_rel = parent_rel(self.src);
        let staged_dir = parent_rel(&self.staged_rel_src());
        for dir in self.pkg_sibling_dirs() {
            let dir_abs = sdk_root.join(&src_dir_rel);
            for file in fxg_siblings(&dir_abs)? {
                let base = file
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .ok_or_else(|| format!("bad fxg sibling path: {}", file.display()))?;
                let dest = normalize_rel(&format!("{dir}/{base}"))
                    .ok_or_else(|| format!("case {}: pkg dest escapes workdir", self.name))?;
                out.push((file, dest));
            }
        }
        for spec in self.sibling_specs() {
            for matched in enumerate_glob_matches(sdk_root, &src_dir_rel, spec.glob)
                .map_err(|e| format!("case {}: {e}", self.name))?
            {
                let dest = sibling_dest(sdk_root, &staged_dir, &src_dir_rel, &spec, &matched)
                    .ok_or_else(|| {
                        format!(
                            "case {}: sib:{} dest escapes workdir ({})",
                            self.name,
                            spec.glob,
                            matched.display()
                        )
                    })?;
                out.push((matched, dest));
            }
        }
        for spec in self.asset_specs() {
            let src_abs = crate::corpus::workspace_root()
                .join("tests/assets")
                .join(spec.src);
            if !src_abs.is_file() {
                return Err(format!(
                    "case {}: asset:{} not found ({})",
                    self.name,
                    spec.src,
                    src_abs.display()
                ));
            }
            let dest = normalize_rel(spec.dest).ok_or_else(|| {
                format!(
                    "case {}: asset dest escapes workdir ({})",
                    self.name, spec.dest
                )
            })?;
            out.push((src_abs, dest));
        }
        Ok(out)
    }
}

/// Parent directory of a forward-slash relative path (`""` at the root).
fn parent_rel(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

/// Sorted `.fxg` files directly inside `dir` (the `pkg:` sibling set).
fn fxg_siblings(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let entries = std::fs::read_dir(dir)
        .map_err(|e| format!("read fxg sibling dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("fxg sibling entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "fxg") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// Lexically normalize a forward-slash relative path (`.`/`..`
/// folding). `None` when the path is absolute or escapes its root.
#[must_use]
pub fn normalize_rel(path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut segs: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if segs.last() == Some(&"..") || segs.is_empty() {
                    segs.push("..");
                } else {
                    segs.pop();
                }
            }
            other => segs.push(other),
        }
    }
    if segs.first() == Some(&"..") {
        return None;
    }
    Some(segs.join("/"))
}

/// Forward-slash path of `to` relative to directory `from` (common
/// prefix stripped, `..` for the remainder of `from`). Both inputs
/// must be normalized.
#[must_use]
pub fn rel_diff(from: &str, to: &str) -> String {
    let from_segs: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let to_segs: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let common = from_segs
        .iter()
        .zip(&to_segs)
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<&str> = vec![".."; from_segs.len() - common];
    parts.extend(&to_segs[common..]);
    parts.join("/")
}

/// Join two forward-slash relative fragments (either may be empty).
fn join_rel(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        (false, false) => format!("{a}/{b}"),
    }
}

/// Destination of one `sib:` match: beside the staged source, or in
/// the override dir (relative to the staged source dir) plus basename.
fn sibling_dest(
    sdk_root: &Path,
    staged_dir: &str,
    src_dir_rel: &str,
    spec: &SiblingSpec,
    matched_abs: &Path,
) -> Option<String> {
    let base = matched_abs.file_name()?.to_string_lossy().into_owned();
    let rel = if let Some(dest) = spec.dest {
        join_rel(&join_rel(staged_dir, dest), &base)
    } else {
        let matched_rel = matched_abs
            .strip_prefix(sdk_root)
            .ok()?
            .to_string_lossy()
            .replace('\\', "/");
        let sdk_rel = normalize_rel(&matched_rel)?;
        let from_src = rel_diff(&normalize_rel(src_dir_rel)?, &sdk_rel);
        join_rel(staged_dir, &from_src)
    };
    normalize_rel(&rel)
}

/// Files under `sdk_root` matching `glob` relative to `src_dir_rel`
/// (an SDK-relative directory). Leading literal segments (including
/// `.`/`..`) resolve lexically first; the remaining pattern matches
/// paths under that base (`*` per segment, `**` across segments).
fn enumerate_glob_matches(
    sdk_root: &Path,
    src_dir_rel: &str,
    glob: &str,
) -> Result<Vec<PathBuf>, String> {
    let segs: Vec<&str> = glob.split('/').collect();
    let mut base = sdk_root.join(src_dir_rel);
    let mut index = 0;
    while index < segs.len() && !segs[index].contains('*') {
        base = base.join(segs[index]);
        index += 1;
    }
    if index == segs.len() {
        return if base.is_file() {
            Ok(vec![base])
        } else {
            Err(format!("sib:{glob} matched no file ({})", base.display()))
        };
    }
    let pattern = segs[index..].join("/");
    let mut all = Vec::new();
    collect_files(&base, &mut all, &mut HashSet::new()).map_err(|e| format!("sib:{glob}: {e}"))?;
    let mut out: Vec<PathBuf> = all
        .into_iter()
        .filter(|path| {
            path.strip_prefix(&base)
                .is_ok_and(|rel| glob_match(&pattern, &rel.to_string_lossy().replace('\\', "/")))
        })
        .collect();
    out.sort();
    if out.is_empty() {
        return Err(format!(
            "sib:{glob} matched no files under {}",
            base.display()
        ));
    }
    Ok(out)
}

/// Recursively collect files under `dir` (symlink roots honored via
/// `Path::is_dir`, which follows links). Cycle policy mirrors the
/// SWC corpus walks: symlinked directories are followed, but each
/// canonical directory is visited at most once, so a cyclic link
/// in the SDK tree terminates instead of descending forever.
fn collect_files(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
) -> Result<(), String> {
    let canonical = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if !seen.insert(canonical) {
        return Ok(());
    }
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("read sib dir {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("sib entry in {}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out, seen)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

/// Segment-wise glob match: `*` matches any run of non-`/` characters
/// inside a segment; a `**` segment matches zero or more segments.
#[must_use]
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let pattern_segs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let path_segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    glob_segments(&pattern_segs, &path_segs)
}

fn glob_segments(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => {
            glob_segments(rest, path) || (!path.is_empty() && glob_segments(pattern, &path[1..]))
        }
        Some((&head, rest)) => {
            !path.is_empty() && segment_match(head, path[0]) && glob_segments(rest, &path[1..])
        }
    }
}

/// One-segment wildcard match (`*` = any run of characters).
#[must_use]
pub fn segment_match(pattern: &str, name: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = name.chars().collect();
    segment_match_at(&pat, &text, 0, 0)
}

fn segment_match_at(pattern: &[char], text: &[char], mut pi: usize, mut ti: usize) -> bool {
    let mut star: Option<(usize, usize)> = None;
    while ti < text.len() {
        if pi < pattern.len() && pattern[pi] == text[ti] {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some((pi, ti));
            pi += 1;
        } else if let Some((star_pi, star_ti)) = star {
            pi = star_pi + 1;
            ti = star_ti + 1;
            star = Some((star_pi, ti));
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}
