use std::path::{Path, PathBuf};

use flex_compiler_core::{NamespaceManifests, Source, SourcePath};

use super::validate::is_framework_uri;

// ---------------------------------------------------------------------------
// Directory / file resolution (flexlib-anchored, CWD-tolerant).
// ---------------------------------------------------------------------------

/// Resolve one raw config entry to a usable path: verbatim when it exists
/// from the working directory (Java resolves config paths against CWD),
/// else anchored at `flexlib` (where the shipped `flex-config.xml` entries
/// like `libs` / `themes/Spark/spark.css` live), else verbatim (missing —
/// callers treat absence as "nothing to stage", Java-tolerant).
#[must_use]
pub fn resolve_entry(entry: &str, flexlib: &str) -> String {
    if Path::new(entry).exists() {
        return entry.to_string();
    }
    let anchored = Path::new(flexlib).join(entry);
    if anchored.exists() {
        return anchored.to_string_lossy().into_owned();
    }
    entry.to_string()
}

/// Build the driver [`SourcePath`] directories: the target's parent first
/// (Java `addApplicationParentToSourcePath`), then the expanded
/// `-source-path` entries (CLI first, then each config layer in order).
/// `{locale}` expands per locale; `${flexlib}` anchors at the frameworks
/// dir; missing dirs are kept verbatim (harmless — `find_file` just misses).
#[must_use]
pub fn source_path_dirs(
    target_parent: &str,
    cli_source_path: &[String],
    config_source_path: &[String],
    flexlib: &str,
    locales: &[String],
) -> Vec<String> {
    let mut dirs = vec![target_parent.to_string()];
    let mut raw: Vec<String> = Vec::new();
    raw.extend(cli_source_path.iter().cloned());
    raw.extend(config_source_path.iter().cloned());
    for entry in flex_compiler_core::expand_path_list(&raw, flexlib, locales) {
        // Comma lists (`-source-path=foo,bar`) split here, like Java's
        // multi-value args; plain entries pass through untouched.
        for piece in entry.split(',') {
            let piece = piece.trim();
            if piece.is_empty() {
                continue;
            }
            let resolved = resolve_entry(piece, flexlib);
            if !dirs.contains(&resolved) {
                dirs.push(resolved);
            }
        }
    }
    dirs
}

/// Load every `*.swc` directly inside `dir` into the libpath (flat scan —
/// locale dirs are flat; nested trees go through the recursive cache scan
/// at the link layer instead). Returns the file count loaded.
pub fn load_swc_dir_flat(libpath: &mut flex_compiler_core::SwcLibpath, dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut loaded = 0;
    let mut names: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    names.sort();
    for path in names {
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("swc"))
            && libpath.load_one(&path).is_ok()
        {
            loaded += 1;
        }
    }
    loaded
}

/// Load locale resource SWCs (`{flexlib}/locale/{locale}/*.swc`) into the
/// libpath (mirrors the `locale/{locale}` library-path entry after Java's
/// `{locale}` expansion). Returns the SWC count loaded. Missing locale dirs
/// are not fatal (hermetic runs).
pub fn load_locale_swcs(
    libpath: &mut flex_compiler_core::SwcLibpath,
    flexlib: &str,
    locales: &[String],
) -> usize {
    let mut loaded = 0;
    for locale in locales {
        let dir = Path::new(flexlib).join("locale").join(locale);
        if dir.is_dir() {
            loaded += load_swc_dir_flat(libpath, &dir);
        }
    }
    loaded
}

/// Expand config `library-path` entries carrying `{locale}` and load each
/// hit (file or directory) into the libpath. Plain entries are skipped —
/// the CLI's whole-tree `libs/` scan already covers them.
pub fn load_locale_library_entries(
    libpath: &mut flex_compiler_core::SwcLibpath,
    library_path: &[String],
    flexlib: &str,
    locales: &[String],
) -> usize {
    let mut loaded = 0;
    for entry in library_path {
        if !entry.contains("{locale}") {
            continue;
        }
        for expanded in flex_compiler_core::expand_path_element(entry, flexlib, locales) {
            let candidate = resolve_entry(&expanded, flexlib);
            let path = Path::new(&candidate);
            if !path.exists() {
                continue;
            }
            if path.is_dir() {
                loaded += load_swc_dir_flat(libpath, path);
            } else if libpath.load_one(path).is_ok() {
                loaded += 1;
            }
        }
    }
    loaded
}

/// Resolve theme filenames (CLI `--theme` wins, else config `<theme>`):
/// comma-split like Java's multi-value args, `${flexlib}`-expanded and
/// flexlib-anchored. Returns existing files only; missing ones are reported
/// so the caller can fail loudly (a typo'd theme must not compile silently).
#[must_use]
pub fn resolve_themes(
    cli_themes: &[String],
    config_themes: &[String],
    flexlib: &str,
) -> (Vec<PathBuf>, Vec<String>) {
    let raw: Vec<String> = if cli_themes.is_empty() {
        config_themes.to_vec()
    } else {
        cli_themes.to_vec()
    };
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for entry in raw {
        for piece in entry.split(',') {
            let piece = piece.trim().replace("${flexlib}", flexlib);
            if piece.is_empty() {
                continue;
            }
            let resolved = resolve_entry(&piece, flexlib);
            let path = PathBuf::from(&resolved);
            if path.is_file() {
                if !found.contains(&path) {
                    found.push(path);
                }
            } else {
                missing.push(piece);
            }
        }
    }
    (found, missing)
}

/// Load namespace manifests: `manifest` paths anchor at `flexlib` (the SDK
/// ships them next to `flex-config.xml`); CLI `--namespace uri,manifest`
/// pairs append. Unreadable files are collected for the caller's warning —
/// one bad manifest never blocks the rest.
#[must_use]
pub fn load_manifests(
    config_namespaces: &[(String, String)],
    cli_namespaces: &[String],
    flexlib: &str,
) -> (NamespaceManifests, Vec<String>) {
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for (uri, manifest) in config_namespaces {
        entries.push((uri.clone(), PathBuf::from(resolve_entry(manifest, flexlib))));
    }
    for pair in cli_namespaces {
        match pair.split_once(',') {
            Some((uri, manifest)) => entries.push((
                uri.trim().to_string(),
                PathBuf::from(resolve_entry(manifest.trim(), flexlib)),
            )),
            None => entries.push((pair.clone(), PathBuf::from(pair.clone()))),
        }
    }
    let mut manifests = NamespaceManifests::empty();
    manifests.load(&entries);
    let unreadable: Vec<String> = entries
        .iter()
        .filter(|(_, file)| !file.is_file())
        .map(|(uri, file)| format!("{uri} ({})", file.display()))
        .collect();
    (manifests, unreadable)
}

/// Strict manifest loading through `flex-config` accumulation: layered
/// config `<namespace>` blocks (same-URI appends, first-seen order) plus CLI
/// `-namespace uri,manifest[,manifest…]` values, resolved by
/// [`flex_config::compat::wire::resolve_namespaces`].
///
/// Returns the loaded manifests plus reference error lines:
/// `NamespaceMissingManifest` from accumulation and `CannotOpen` for
/// manifests that cannot be opened (config layer → `flex-config.xml`
/// source, CLI layer → `command line`, like
/// `NamespacesConfiguration.cfgNamespace`).
#[must_use]
pub fn load_manifests_strict(
    xml_texts: &[&str],
    cli_namespaces: &[String],
    flexlib: &str,
) -> (NamespaceManifests, Vec<String>) {
    let (table, errors) = flex_config::compat::wire::resolve_namespaces(xml_texts, cli_namespaces);
    let mut error_lines: Vec<String> = errors.iter().map(ToString::to_string).collect();
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for (uri, manifests) in table.iter() {
        for manifest in manifests {
            entries.push((uri.clone(), PathBuf::from(resolve_entry(manifest, flexlib))));
        }
    }
    let mut manifests = NamespaceManifests::empty();
    manifests.load(&entries);
    // Attribute unreadable manifests to their layer: a manifest matching a
    // CLI value's segment comes from the command line, the rest from config
    // files (config groups accumulate first in `resolve_namespaces`).
    let cli_manifests: Vec<String> = cli_namespaces
        .iter()
        .filter_map(|value| {
            flex_config::compat::NamespaceTable::parse_cli_value(value, "command line")
                .ok()
                .map(|(_, ms)| ms)
        })
        .flatten()
        .collect();
    for (_, path) in &entries {
        if path.is_file() {
            continue;
        }
        let name = path.to_string_lossy().into_owned();
        let from_cli = cli_manifests
            .iter()
            .any(|m| resolve_entry(m, flexlib) == name || m == &name || path.ends_with(m.as_str()));
        let source = if from_cli {
            "command line"
        } else {
            "flex-config.xml"
        };
        error_lines
            .push(flex_config::compat::CompatError::cannot_open(source, &name).to_reference_line());
    }
    (manifests, error_lines)
}

// ---------------------------------------------------------------------------
// MXML component pre-staging.
// ---------------------------------------------------------------------------

/// Scan MXML text for `prefix:Local` component uses under each declared
/// `xmlns:prefix="uri"` (framework URIs need no staging — the SWC libpath
/// owns them), map each through [`component_qname`] (package-form URIs and
/// manifest mappings), and resolve hits on the source path.
///
/// Mirrors the `resolveInheritance` pull for the tags the adapters never
/// record as dependencies (MXML dep extraction reads `Script` imports
/// only): whatever is found becomes an extra driver root, compiled and
/// linked with the target; whatever is missing keeps the reference-shaped
/// diagnostic the CLI already emits.
pub fn stage_mxml_components(
    text: &str,
    source_path: &SourcePath,
    manifests: &NamespaceManifests,
) -> Vec<Source> {
    let mut staged = Vec::new();
    let prefixes = declared_namespaces(text);
    // Source lines are only needed for diagnostics upstream; staging just
    // needs each distinct (uri, local) use once.
    let mut uses: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let mut rest = line;
        while let Some(at) = rest.find('<') {
            let after = &rest[at + 1..];
            if after.starts_with('/') || after.starts_with('!') || after.starts_with('?') {
                rest = after;
                continue;
            }
            let end = after
                .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .unwrap_or(after.len());
            let tag = &after[..end];
            if let Some((prefix, local)) = tag.split_once(':') {
                let uri = prefixes.get(prefix).map_or("", String::as_str);
                if !local.is_empty() && !uses.iter().any(|(u, l)| u == uri && l == local) {
                    uses.push((uri.to_string(), local.to_string()));
                }
            }
            rest = after;
        }
    }
    for (uri, local) in uses {
        // Framework URIs resolve from SWCs — never staged from source.
        if is_framework_uri(&uri) {
            continue;
        }
        let Some(qname) = flex_compiler_core::component_qname(&uri, &local, manifests) else {
            continue;
        };
        // Package-form `foo.bar.*` URIs with a lowercase local (`bg01`)
        // name file implementations (`.fxg`, transcoders) — `find_file`
        // only matches compilable extensions, so those stay missing exactly
        // like the reference's `Could not resolve` path.
        if let Some(source) = source_path.resolve_source(&qname) {
            if !staged.iter().any(|s: &Source| s.name == source.name) {
                staged.push(source);
            }
        }
    }
    staged
}

/// `xmlns:prefix="uri"` declarations in one MXML document.
fn declared_namespaces(text: &str) -> std::collections::HashMap<String, String> {
    let mut prefixes = std::collections::HashMap::new();
    for line in text.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("xmlns:") {
            let after = &rest[at + 6..];
            let end = after
                .find(|c: char| !c.is_alphanumeric() && c != '_' && c != '.' && c != '-')
                .unwrap_or(after.len());
            let prefix = &after[..end];
            let mut uri = "";
            if let Some(eq) = after[end..].find('=') {
                let val = after[end + eq + 1..].trim_start();
                if let Some(q) = val.chars().next() {
                    if q == '"' || q == '\'' {
                        if let Some(close) = val[1..].find(q) {
                            uri = &val[1..=close];
                        }
                    }
                }
            }
            if !prefix.is_empty() {
                prefixes.insert(prefix.to_string(), uri.to_string());
            }
            rest = &after[end..];
        }
    }
    prefixes
}
