//! Root resolution: `-include-classes`, `-include-sources`, namespace
//! manifests and the reference "could not find source" diagnostics.
//!
//! Mirrors `Compc`/`SwcAPI.setupClasses` + `setupNamespaceComponents`:
//! class names resolve through the `-source-path` directories (package
//! directories), a namespace URI maps to a manifest whose components name
//! classes, and a namespace with no components is unknown.

use std::path::{Path, PathBuf};

use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

use crate::compc::args::CompcInvocation;
use crate::compc::help::HELP_SUFFIX;
use crate::compc::help::start_message;
use crate::mxmlc::cli::driver_typed::{DiagnosticCollector, collect_block};

/// One root source the library compiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootSource {
    /// On-disk path.
    pub path: PathBuf,
    /// Colon QName (`com.ico:Iconed2`) for defs and messages.
    pub qname: String,
    /// Source-relative slash name without extension (`com/ico/Iconed2`).
    pub source_name: String,
}

/// One manifest-mapped component (`<component id class/>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub class_name: String,
    pub id: String,
    pub uri: String,
}

/// Resolved roots plus manifest components for the catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roots {
    pub sources: Vec<RootSource>,
    pub components: Vec<Component>,
}

/// Root/config failures with the reference stderr shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootError {
    MissingClass { qname: String },
    MissingClassInNamespace { qname: String, uri: String },
    UnknownNamespace { uri: String },
    MissingIconFile { icon: String, source_name: String },
    MissingResourceBundle { name: String },
}

impl RootError {
    /// Typed block, CLI-help suffix, and stdout banner flag for this
    /// failure.
    fn block(&self) -> (DiagnosticBlock, &'static str, bool) {
        let message = match self {
            Self::MissingClass { qname } => format!("could not find source for class {qname}."),
            Self::MissingClassInNamespace { qname, uri } => {
                format!("could not find source for class {qname} in namespace {uri}.")
            }
            Self::UnknownNamespace { uri } => format!("unknown namespace '{uri}'"),
            Self::MissingIconFile { icon, source_name } => {
                format!("could not find IconFile '{icon}' referenced in {source_name}.")
            }
            Self::MissingResourceBundle { name } => {
                format!("could not find source for resource bundle {name}.")
            }
        };
        let (code, suffix, banner) = match self {
            Self::UnknownNamespace { .. } => (ReportedCode::Config, HELP_SUFFIX, true),
            // `SwcException.NoResourceBundleSource` is logged with its
            // trailing empty line by the reference toolkit.
            Self::MissingResourceBundle { .. } => (ReportedCode::ResourceBundle, "\n", false),
            _ => (ReportedCode::MissingSource, "", false),
        };
        let block = DiagnosticBlock::pathless_error(message).with_code(code);
        (block, suffix, banner)
    }

    /// Print the failure exactly like the reference (`start_message` only for
    /// the configuration-level unknown-namespace error) and return 1.
    pub fn emit(
        &self,
        stdout: &mut dyn std::fmt::Write,
        stderr: &mut dyn std::fmt::Write,
    ) -> std::process::ExitCode {
        self.emit_recorded(stdout, stderr, None)
    }

    /// [`Self::emit`] plus typed record collection.
    pub(crate) fn emit_recorded(
        &self,
        stdout: &mut dyn std::fmt::Write,
        stderr: &mut dyn std::fmt::Write,
        records: Option<&DiagnosticCollector>,
    ) -> std::process::ExitCode {
        let (block, suffix, banner) = self.block();
        if banner {
            let _ = write!(stdout, "{}", start_message());
        }
        let _ = write!(stderr, "{}{suffix}", block.render());
        collect_block(records, &block);
        std::process::ExitCode::from(1)
    }
}

/// Dotted class name → colon QName (`com.ico.Iconed2` → `com.ico:Iconed2`).
/// Only the last dot is the package separator; `:` forms pass through.
#[must_use]
pub fn to_colon(name: &str) -> String {
    ash_ids::QName::parse_any(name).colon().to_string()
}

/// Source-path directories (`-source-path`, CLI wins) in search order.
pub(crate) fn source_dirs(args: &CompcInvocation) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let raw = if args.source_path.is_empty() {
        vec![".".to_string()]
    } else {
        args.source_path.clone()
    };
    for entry in raw {
        let path = PathBuf::from(entry);
        if !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

/// Directory part of a sourcepath-relative name (`com/dir/Helper` →
/// `com/dir`, flat names → `""`): Java `Source.getRelativePath()`.
#[must_use]
pub fn relative_dir(source_name: &str) -> String {
    source_name
        .rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_string())
}

fn slash_path(qname: &str) -> String {
    qname.replace('.', "/")
}

/// Resolve one class through the source path.
fn find_class(dirs: &[PathBuf], qname: &str) -> Option<(PathBuf, String)> {
    let rel = format!("{}.as", slash_path(qname));
    for dir in dirs {
        let path = dir.join(&rel);
        if path.is_file() {
            return Some((path, rel.trim_end_matches(".as").to_string()));
        }
    }
    None
}

fn root_for(path: PathBuf, qname: String, source_name: String) -> RootSource {
    RootSource {
        path,
        qname,
        source_name,
    }
}

/// Collect `.as`/`.mxml` files under one `-include-sources` directory entry.
fn collect_include_sources(dirs: &[PathBuf], entry: &str, out: &mut Vec<RootSource>) {
    // Resolve the entry under a source-path directory, but keep source names
    // relative to that directory (the reference's `SourcePath` names):
    // `-source-path=. -include-sources=com` names `com/dir/Helper`.
    let mut bases: Vec<(PathBuf, PathBuf)> =
        dirs.iter().map(|d| (d.join(entry), d.clone())).collect();
    bases.push((PathBuf::from(entry), PathBuf::new()));
    let Some((base, root)) = bases.into_iter().find(|(base, _)| base.is_dir()) else {
        return;
    };
    let mut files: Vec<PathBuf> = Vec::new();
    walk(&base, &mut files);
    files.sort();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .map_or_else(|_| path.clone(), Path::to_path_buf);
        let source_name = rel.with_extension("").to_string_lossy().replace('\\', "/");
        let qname = to_colon(&source_name.replace('/', "."));
        out.push(root_for(path, qname, source_name));
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("as") || e.eq_ignore_ascii_case("mxml"))
        {
            out.push(path);
        }
    }
}

/// Parse `<componentPackage><component id=… class=…/>…</componentPackage>`
/// via the shared ash-resolve manifest scan (the previous local
/// scan advanced its cursor to the truncated tag end, so only
/// the first component was ever read).
fn parse_manifest(text: &str) -> Vec<(String, String)> {
    ash_resolve::resolve::parse_manifest_components(text)
}

/// Resolve `-include-classes`, `-include-sources` and `-include-namespaces`
/// in the reference order (classes, sources, namespace components).
pub fn resolve(args: &CompcInvocation) -> Result<Roots, RootError> {
    let dirs = source_dirs(args);
    let mut roots = Roots::default();
    for qname in &args.include_classes {
        let (path, source_name) =
            find_class(&dirs, qname).ok_or_else(|| RootError::MissingClass {
                qname: to_colon(qname),
            })?;
        roots
            .sources
            .push(root_for(path, to_colon(qname), source_name));
    }
    for entry in &args.include_sources {
        collect_include_sources(&dirs, entry, &mut roots.sources);
    }
    // `-compiler.namespaces.namespace=uri,manifest` pairs.
    let mut namespaces: Vec<(String, String)> = Vec::new();
    for pair in &args.namespaces {
        let Some((uri, manifest)) = pair.split_once(',') else {
            continue;
        };
        namespaces.push((uri.trim().to_string(), manifest.trim().to_string()));
    }
    for uri in &args.include_namespaces {
        let Some((_, manifest)) = namespaces.iter().find(|(u, _)| u == uri) else {
            return Err(RootError::UnknownNamespace { uri: uri.clone() });
        };
        let text = std::fs::read_to_string(manifest).unwrap_or_default();
        let components = parse_manifest(&text);
        if components.is_empty() {
            return Err(RootError::UnknownNamespace { uri: uri.clone() });
        }
        for (id, class) in components {
            let (path, source_name) =
                find_class(&dirs, &class).ok_or_else(|| RootError::MissingClassInNamespace {
                    qname: to_colon(&class),
                    uri: uri.clone(),
                })?;
            roots
                .sources
                .push(root_for(path, to_colon(&class), source_name));
            roots.components.push(Component {
                class_name: to_colon(&class),
                id,
                uri: uri.clone(),
            });
        }
    }
    roots.sources.sort_by(|a, b| a.qname.cmp(&b.qname));
    roots.sources.dedup_by(|a, b| a.qname == b.qname);
    Ok(roots)
}

/// `[IconFile("…")]` metadata in a source is checked against the source's
/// own directory (`Swc.addIcons`): a missing payload is a compile error.
pub fn check_icons(roots: &Roots) -> Result<(), RootError> {
    for root in &roots.sources {
        let Ok(text) = std::fs::read_to_string(&root.path) else {
            continue;
        };
        let mut rest = text.as_str();
        while let Some(at) = rest.find("[IconFile(") {
            let tail = &rest[at + "[IconFile(".len()..];
            let Some(end) = tail.find(')') else {
                break;
            };
            let icon = tail[..end].trim().trim_matches('"').to_string();
            let base = root.path.parent().unwrap_or_else(|| Path::new("."));
            if !base.join(&icon).is_file() {
                return Err(RootError::MissingIconFile {
                    icon,
                    source_name: root.source_name.clone(),
                });
            }
            rest = &tail[end..];
        }
    }
    Ok(())
}

/// Bundle-relative path for a bundle name (`ResourceBundlePath.findFile`
/// `p = rbName.replace(':', '.').replace('.', '/')`): `foo.bar` and
/// `foo:bar` both become `foo/bar.properties`.
#[must_use]
pub fn bundle_rel_path(name: &str) -> String {
    to_colon(name).replace(':', ".").replace('.', "/")
}

/// Locate one locale's bundle source (`ResourceBundlePath.findFile`):
/// each `-source-path` element with `{locale}` substituted is a
/// bundle directory and the file sits directly inside it.
#[must_use]
pub fn bundle_source(args: &CompcInvocation, locale: &str, name: &str) -> Option<PathBuf> {
    let rel = format!("{}.properties", bundle_rel_path(name));
    for dir in source_dirs(args) {
        let expanded = PathBuf::from(dir.to_string_lossy().replace("{locale}", locale));
        let candidate = expanded.join(&rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// `-include-resource-bundles` resolution: each bundle must resolve in
/// at least one configured locale; a miss reports the colon QName
/// (`SwcException.NoResourceBundleSource` through `NameFormatter.toColon`).
pub fn check_resource_bundles(args: &CompcInvocation, locales: &[String]) -> Result<(), RootError> {
    if args.include_resource_bundles.is_empty() || locales.is_empty() {
        return Ok(());
    }
    for name in &args.include_resource_bundles {
        let found = locales
            .iter()
            .any(|locale| bundle_source(args, locale, name).is_some());
        if !found {
            return Err(RootError::MissingResourceBundle {
                name: to_colon(name),
            });
        }
    }
    Ok(())
}
