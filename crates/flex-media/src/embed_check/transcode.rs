//! Transcoder routing and on-disk source resolution.

use std::path::{Path, PathBuf};

/// Transcoder identity: Rust kind name plus supported attributes.
pub(crate) struct Transcoder {
    pub(crate) kind: &'static str,
    pub(crate) attrs: &'static [&'static str],
}

/// Route an explicit mime type to its transcoder.
pub(crate) fn transcoder_for(mime: &str) -> Option<Transcoder> {
    let lower = mime.to_ascii_lowercase();
    let t = match lower.as_str() {
        "image/png" | "image/gif" => Transcoder {
            kind: "LosslessImage",
            attrs: &[
                "compression",
                "quality",
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
                "smoothing",
            ],
        },
        "image/jpg" | "image/jpeg" => Transcoder {
            kind: "Jpeg",
            attrs: &[
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
                "smoothing",
            ],
        },
        "audio/mpeg" => Transcoder {
            kind: "Mp3Sound",
            attrs: &[],
        },
        "application/x-font-truetype"
        | "application/x-font-opentype"
        | "application/x-font"
        | "application/x-font-truetype-collection"
        | "application/x-font-ttc"
        | "application/x-dfont" => Transcoder {
            kind: "Font",
            attrs: &[
                "fontName",
                "fontStyle",
                "fontWeight",
                "fontFamily",
                "unicodeRange",
                "flashType",
                "advancedAntiAliasing",
                "systemFont",
                "sourceList",
                "embedAsCFF",
            ],
        },
        "image/svg" | "image/svg-xml" => Transcoder {
            kind: "Svg",
            attrs: &[
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
            ],
        },
        "application/x-shockwave-flash" => Transcoder {
            kind: "Movie",
            attrs: &[
                "symbol",
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
                "fontName",
                "fontFamily",
                "fontWeight",
                "fontStyle",
            ],
        },
        "application/x-pbj" => Transcoder {
            kind: "Pbj",
            attrs: &[],
        },
        "text/xml" => Transcoder {
            kind: "Xml",
            attrs: &["encoding"],
        },
        "application/octet-stream" => Transcoder {
            kind: "Data",
            attrs: &[],
        },
        "text/fxg" => Transcoder {
            kind: "Fxg",
            attrs: &[
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
            ],
        },
        "skin" => Transcoder {
            kind: "Skin",
            attrs: &["skinClass"],
        },
        _ => return None,
    };
    Some(t)
}

/// Resolve `source` against `base_dir` (archives → archive file).
/// Default-context face of [`resolve_transcoder_source`].
pub(crate) fn resolve_source(base_dir: &Path, source: &str) -> Option<PathBuf> {
    let resolved_paths = std::collections::HashMap::new();
    let ctx = EmbedResolveContext {
        base_dir,
        path_root: None,
        source_path_dirs: &[],
        resolved_paths: &resolved_paths,
    };
    resolve_transcoder_source(&ctx, Some(source), None).ok()
}

/// Java transcoder resolution failures (`AbstractTranscoder.java:156-197`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ResolveError {
    /// No `source` argument (`MissingSource`, `:188-191`).
    MissingSource,
    /// Chain found nothing (`UnableToResolve`, `:163-166`); original path.
    UnableToResolve(String),
    /// Network file (`NetworkTranscodingSource`, `:167-170`); original path.
    NetworkFile(String),
}

/// Java chain inputs at resolve time: owner directory, path root,
/// `SourcePath` dirs, and the resolved-paths cache.
#[derive(Clone, Copy, Debug)]
pub struct EmbedResolveContext<'a> {
    /// Parent directory of the owning file (the `file` resolver base).
    pub base_dir: &'a Path,
    /// `Source.getPathRoot()` for leading-slash sources.
    pub path_root: Option<&'a Path>,
    /// `SourcePath.resolve` dirs (owner as `SinglePathResolver`).
    pub source_path_dirs: &'a [PathBuf],
    /// Resolved-source cache (`_resolvedSource` → file).
    pub resolved_paths: &'a std::collections::HashMap<String, PathBuf>,
}

impl<'a> EmbedResolveContext<'a> {
    /// Default context over `base_dir` alone (no path root/dirs).
    #[must_use]
    pub fn new(base_dir: &'a Path) -> Self {
        EmbedResolveContext {
            base_dir,
            path_root: None,
            source_path_dirs: &[],
            resolved_paths: empty_resolved(),
        }
    }

    /// Chain inputs populated (`EmbedUtil.java:60-72`): path root +
    /// `SourcePath` directories (owner resolver).
    #[must_use]
    pub fn with_roots(
        base_dir: &'a Path,
        path_root: Option<&'a Path>,
        source_path_dirs: &'a [PathBuf],
    ) -> Self {
        EmbedResolveContext {
            base_dir,
            path_root,
            source_path_dirs,
            resolved_paths: empty_resolved(),
        }
    }
}

/// `Source.getPathRoot()` equivalent: first source-path entry (in
/// order) containing `file`; paths absolutized lexically (no symlink
/// canonicalization, matching the harness virtual-workdir model).
#[must_use]
pub fn path_root_for(file: &Path, dirs: &[PathBuf]) -> Option<PathBuf> {
    let abs_file = absolutize_path(file);
    dirs.iter()
        .map(|dir| absolutize_path(dir))
        .find(|dir| abs_file.starts_with(dir))
}

fn absolutize_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    }
}

fn empty_resolved() -> &'static std::collections::HashMap<String, PathBuf> {
    static EMPTY: std::sync::OnceLock<std::collections::HashMap<String, PathBuf>> =
        std::sync::OnceLock::new();
    EMPTY.get_or_init(std::collections::HashMap::new)
}

/// One `SinglePathResolver` base of the embed chain.
#[derive(Clone, Debug)]
enum Base {
    /// `LocalFile` (`LocalFile.java:137-160`): dir joins, file = parent.
    FileLike(PathBuf),
    /// `SourcePath.resolve` (`SourcePath.java:246-264`): leading-slash only.
    SourceDirs(Vec<PathBuf>),
    /// `LocalFilePathResolver` (`LocalFilePathResolver.java:65-75`): absolute
    /// paths only; stands in for the toolkit chain (no URL/SWC members here).
    AbsoluteOnly,
}

fn base_resolve(base: &Base, path: &str) -> Option<PathBuf> {
    match base {
        Base::FileLike(root) => {
            let candidate = if root.is_dir() {
                root.join(path)
            } else if root.is_file() {
                root.parent()
                    .map_or_else(|| PathBuf::from(path), |p| p.join(path))
            } else {
                return None;
            };
            candidate.exists().then_some(candidate)
        }
        Base::SourceDirs(dirs) => {
            let relative = path.strip_prefix('/')?;
            dirs.iter()
                .map(|dir| dir.join(relative))
                .find(|candidate| candidate.exists())
        }
        Base::AbsoluteOnly => {
            let candidate = Path::new(path);
            (candidate.is_absolute() && candidate.exists()).then(|| candidate.to_path_buf())
        }
    }
}

/// `PathResolver.checkSinglePathResolvers` (`PathResolver.java:129-145`).
fn chain_resolve(bases: &[Base], path: &str) -> Option<PathBuf> {
    bases.iter().find_map(|base| base_resolve(base, path))
}

/// `Source.Resolver` fallback (`Source.java:444-483`): relative paths
/// against the owner file; leading-slash retries under the path root
/// (`>= 4.5` branch; port default compatibility is 4.16).
fn source_fallback(ctx: &EmbedResolveContext<'_>, source_path: &str) -> Option<PathBuf> {
    if !source_path.starts_with('/')
        && let Some(found) = base_resolve(&Base::FileLike(ctx.base_dir.to_path_buf()), source_path)
    {
        return Some(found);
    }
    if source_path.starts_with('/')
        && let Some(root) = ctx.path_root
        && let Some(found) = base_resolve(
            &Base::FileLike(root.to_path_buf()),
            source_path.strip_prefix('/').unwrap_or(source_path),
        )
    {
        return Some(found);
    }
    None
}

/// `AtEmbed.resolveSource` (`AtEmbed.java:430-465`): leading-slash tries
/// path root → owner `SourcePath` → global; others owner file → global;
/// `Source.resolve` fallback either way.
fn atembed_resolve_source(ctx: &EmbedResolveContext<'_>, source_path: &str) -> Option<PathBuf> {
    let mut bases: Vec<Base> = Vec::new();
    if source_path.starts_with('/') {
        if let Some(root) = ctx.path_root {
            bases.push(Base::FileLike(root.to_path_buf()));
        }
        if !ctx.source_path_dirs.is_empty() {
            bases.push(Base::SourceDirs(ctx.source_path_dirs.to_vec()));
        }
    } else if !ctx.base_dir.as_os_str().is_empty() {
        bases.push(Base::FileLike(ctx.base_dir.to_path_buf()));
    }
    bases.push(Base::AbsoluteOnly);
    chain_resolve(&bases, source_path).or_else(|| source_fallback(ctx, source_path))
}

/// SWC archive form (`<archive>.swc$<entry>`): archive under owner dir.
fn archive_resolve(base_dir: &Path, source: &str) -> Option<PathBuf> {
    let (archive, _) = split_archive_entry(source)?;
    let path = Path::new(archive);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    };
    joined.is_file().then_some(joined)
}

/// `AbstractTranscoder.resolveSource` (`:174-197`) over the `AtEmbed`
/// chain: cache hit / existing absolute resolved name wins; else the
/// `source` resolves via `resolve` (`:156-172`, `file:` strip, no network).
pub(crate) fn resolve_transcoder_source(
    ctx: &EmbedResolveContext<'_>,
    source: Option<&str>,
    resolved_source: Option<&str>,
) -> Result<PathBuf, ResolveError> {
    if let Some(resolved) = resolved_source {
        if let Some(cached) = ctx.resolved_paths.get(resolved) {
            return Ok(cached.clone());
        }
        if let Some(found) = archive_resolve(ctx.base_dir, resolved) {
            return Ok(found);
        }
        let stripped = resolved.strip_prefix("file:").unwrap_or(resolved);
        if let Some(found) = base_resolve(&Base::AbsoluteOnly, stripped) {
            return Ok(found);
        }
    }
    let source = source.ok_or(ResolveError::MissingSource)?;
    if let Some(found) = archive_resolve(ctx.base_dir, source) {
        return Ok(found);
    }
    let stripped = source.strip_prefix("file:").unwrap_or(source);
    if stripped.is_empty() {
        return Err(ResolveError::UnableToResolve(source.to_string()));
    }
    if stripped.starts_with("http://") || stripped.starts_with("https://") {
        return Err(ResolveError::NetworkFile(source.to_string()));
    }
    atembed_resolve_source(ctx, stripped)
        .ok_or_else(|| ResolveError::UnableToResolve(source.to_string()))
}

/// `Option` shape for checkers: every `ResolveError` reads as the
/// unable-to-resolve diagnostic.
#[must_use]
pub fn resolve_embed(
    ctx: &EmbedResolveContext<'_>,
    source: &str,
    resolved_source: Option<&str>,
) -> Option<PathBuf> {
    resolve_transcoder_source(ctx, Some(source), resolved_source).ok()
}

/// Read embed bytes for a resolved file (archives keep entry reader).
pub(crate) fn read_resolved_bytes(
    base_dir: &Path,
    source: &str,
    resolved: &Path,
) -> Option<Vec<u8>> {
    if split_archive_entry(source).is_some() {
        return read_source_bytes(base_dir, source);
    }
    std::fs::read(resolved).ok()
}

/// Split a resolved SWC embed source (`archive.swc$entry`).
pub(crate) fn split_archive_entry(source: &str) -> Option<(&str, &str)> {
    let idx = source.find(".swc$")?;
    Some((&source[..idx + 4], &source[idx + 5..]))
}

/// Read `source` bytes against `base_dir` (zip entry for `$` sources).
pub(crate) fn read_source_bytes(base_dir: &Path, source: &str) -> Option<Vec<u8>> {
    use std::io::Read as _;
    if let Some((archive, entry)) = split_archive_entry(source) {
        let path = Path::new(archive);
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            base_dir.join(path)
        };
        let file = std::fs::File::open(joined).ok()?;
        let mut zip = zip::ZipArchive::new(file).ok()?;
        let mut entry_file = zip.by_name(entry).ok()?;
        let mut bytes = Vec::new();
        entry_file.read_to_end(&mut bytes).ok()?;
        return Some(bytes);
    }
    let resolved = resolve_source(base_dir, source)?;
    std::fs::read(resolved).ok()
}

/// Absolutize a path for reference messages (harness masks workdir).
pub(crate) fn absolutize(base_dir: &Path, path: &Path) -> String {
    if path.is_absolute() {
        return path.to_string_lossy().into_owned();
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let abs_base = if base_dir.is_absolute() {
        base_dir.to_path_buf()
    } else {
        cwd.join(base_dir)
    };
    abs_base.join(path).to_string_lossy().into_owned()
}
