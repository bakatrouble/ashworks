//! Compiler sources: `Source` identity plus the `SourceList` / `SourcePath` providers.

use std::path::{Path, PathBuf};

use crate::mime;

/// Creation-site role of a generated unit, mirroring the Java sites
/// that construct its `Source` (`flex2.compiler.Source` ctor overloads:
/// the 7-arg ctor with explicit `isDebuggable`, and the
/// `(file, original, shortName, …)` ctor used for loader classes,
/// which hardcodes debuggable and leaves the owner null so
/// `BytecodeEmitter.DebugFile` keeps the bare TextFile name).
/// Set only where the unit is created (PreLink batch / embed
/// generators); consumers branch on this, never on the source name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeneratedKind {
    /// Hand-written or otherwise unclassified source.
    #[default]
    None,
    /// `_X_FlexInit` mixin (`PreLink.java:1071`, debuggable=false).
    FlexInit,
    /// `_X_Styles` (`StylesContainer.java:696` `createSource`, false).
    Styles,
    /// `_CompiledResourceBundleInfo` (`PreLink.java:2661`, false).
    BundleInfo,
    /// `mx.managers.SystemManager` loader subclass
    /// (`PreLink.java:1243` + `Source.java:64-68`: debuggable, owner
    /// null ⇒ verbatim `DebugFile` name).
    SystemManagerLoader,
    /// `mx.core.FlexModuleFactory` factory subclass (same
    /// `PreLink.java:1243` site, AS/CSS/module flavor).
    ModuleFactoryLoader,
    /// `_XWatcherSetupUtil` (debuggable default preserved).
    WatcherSetup,
    /// Plain `[Embed]`/transcoder asset class
    /// (`EmbedEvaluator.java:432` creates asset sources; the port
    /// keeps the debuggable default for plain assets, preserved).
    EmbedAsset,
    /// CSS embed carrier (`_class_embed_css_…`, non-debuggable).
    CssEmbedAsset,
    /// `@font-face` embed asset (`_embed__font_…` vars; Java
    /// `StyleModule.java:846` naming, non-debuggable via
    /// `EmbedEvaluator.java:432`).
    FontEmbedAsset,
    /// Other PreLink-generated unit (companion renderers, resource
    /// module): defaults preserved.
    OtherGenerated,
    /// Synthetic `_framework_version` stamp unit appended by the
    /// port's `DependencyPreLink::post_run` (linker input; Java
    /// `PreLink.postRun` appends no such unit — the port mints it so
    /// the linker can stamp the framework version). No-source
    /// pseudo-unit: ticket assignment skips it by kind.
    FrameworkVersion,
}

/// One input file being compiled. Mirrors `flex2.compiler.Source`
/// (identity: file + path root + QName; flags: internal/root/debuggable).
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "flags mirror flex2.compiler.Source (internal/root/debuggable/TextFile-verbatim); grouping them would obscure the port"
)]
pub struct Source {
    /// Reporting name, e.g. `Main.mxml` or `models/User.as`.
    pub name: String,
    /// MIME type used for sub-compiler dispatch.
    pub mime: String,
    /// Owning container (`SourceList` / `SourcePath` / SWC) — informational.
    pub owner: String,
    /// Content fingerprint for incremental comparison (mtime/hash in real impl).
    pub fingerprint: u64,
    pub is_internal: bool,
    pub is_root: bool,
    pub is_debuggable: bool,
    /// Creation-site role for generated units (see [`GeneratedKind`]);
    /// [`GeneratedKind::None`] for ordinary sources.
    pub generated_kind: GeneratedKind,
    /// `DebugFile` keeps the bare source name verbatim (generated
    /// loader/factory TextFile sources; root sources reconstruct).
    pub debug_file_verbatim: bool,
    /// SourcePath directory relative to the path root (`com/dir`;
    /// `""` for flat files): Java `Source.getRelativePath()`, read by
    /// `BytecodeEmitter.DebugFile`. `None` for root/list/inline units.
    pub relative_path: Option<String>,
    /// Inline source text for tests / generated units. When `Some`, adapters
    /// compile from memory instead of touching the filesystem.
    pub inline_text: Option<String>,
    /// Backing file for real sources. `Source::file` sets this; otherwise
    /// adapters fall back to reading [`Source::name`] as a path.
    pub file_path: Option<PathBuf>,
}

impl Source {
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        owner: impl Into<String>,
        fingerprint: u64,
    ) -> Self {
        Source {
            name: name.into(),
            mime: mime.into(),
            owner: owner.into(),
            fingerprint,
            is_internal: false,
            is_root: false,
            is_debuggable: true,
            generated_kind: GeneratedKind::None,
            debug_file_verbatim: false,
            relative_path: None,
            inline_text: None,
            file_path: None,
        }
    }

    pub fn root(name: impl Into<String>, mime: impl Into<String>) -> Self {
        let mut s = Self::new(name, mime, "SourceList", 0);
        s.is_root = true;
        s
    }

    /// A real on-disk source (`file_path` is what adapters read).
    pub fn file(path: impl Into<PathBuf>, mime: impl Into<String>) -> Self {
        let path = path.into();
        let name = path.to_string_lossy().into_owned();
        let mut s = Self::new(name, mime, "SourcePath", 0);
        s.file_path = Some(path);
        s
    }

    /// An in-memory source (tests, generated mixins, version stamps).
    pub fn inline(
        name: impl Into<String>,
        mime: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        let mut s = Self::new(name, mime, "inline", 0);
        s.inline_text = Some(text.into());
        s
    }

    /// Machine-generated text: kinded, or inline (production inline
    /// sources are generated units; hand-written ones are file-backed).
    #[must_use]
    pub fn is_generated(&self) -> bool {
        self.generated_kind != GeneratedKind::None || self.inline_text.is_some()
    }

    /// A PreLink-generated unit (FlexInit / SystemManager / Styles / …).
    /// Owner `PreLink` marks it as generated so main-unit detection skips
    /// it; content is inline ActionScript compiled by the ASC adapter.
    pub fn generated(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self::generated_with_kind(name, text, GeneratedKind::OtherGenerated)
    }

    /// A generated unit with its creation-site [`GeneratedKind`]: the
    /// kind carries Java's debuggability/DebugFile flags, so no
    /// consumer matches on the source name.
    pub fn generated_with_kind(
        name: impl Into<String>,
        text: impl Into<String>,
        kind: GeneratedKind,
    ) -> Self {
        let mut s = Self::new(name, mime::AS, "PreLink", 0);
        s.inline_text = Some(text.into());
        s.generated_kind = kind;
        match kind {
            GeneratedKind::FlexInit
            | GeneratedKind::Styles
            | GeneratedKind::BundleInfo
            | GeneratedKind::CssEmbedAsset
            | GeneratedKind::FontEmbedAsset => s.is_debuggable = false,
            GeneratedKind::SystemManagerLoader | GeneratedKind::ModuleFactoryLoader => {
                s.debug_file_verbatim = true;
            }
            GeneratedKind::None
            | GeneratedKind::WatcherSetup
            | GeneratedKind::EmbedAsset
            | GeneratedKind::OtherGenerated
            | GeneratedKind::FrameworkVersion => {}
        }
        s
    }

    /// Backing size in bytes, mirroring `flex2.compiler.Source.size()`
    /// (`Source.java:380-383`, `return file.size()`). Inline text stands in
    /// for the virtual file; on-disk sources use their metadata; sources
    /// with no backing bytes (synthetic units) report zero.
    #[must_use]
    pub fn size(&self) -> u64 {
        if let Some(text) = &self.inline_text {
            return text.len() as u64;
        }
        for path in self
            .file_path
            .iter()
            .map(PathBuf::as_path)
            .chain(std::iter::once(Path::new(&self.name)))
        {
            if let Ok(meta) = std::fs::metadata(path) {
                return meta.len();
            }
        }
        0
    }

    /// Load compilable text: inline first, then `file_path`, then `name`
    /// as a path (roots created with `Source::new`/`root` carry the path
    /// in `name`). Mirrors `Source.getInputStream`/`getText` resolution.
    pub fn load_text(&self) -> Result<String, String> {
        if let Some(text) = &self.inline_text {
            return Ok(text.clone());
        }
        if let Some(path) = &self.file_path {
            return std::fs::read(path)
                .map(|bytes| decode_source_text(&bytes))
                .map_err(|e| format!("cannot read {}: {e}", path.display()));
        }
        let path = Path::new(&self.name);
        if path.exists() {
            return std::fs::read(path)
                .map(|bytes| decode_source_text(&bytes))
                .map_err(|e| format!("cannot read {}: {e}", self.name));
        }
        Err(format!("no text available for {}", self.name))
    }
}

/// Decode raw source bytes the way ASC's `InputBuffer.createBuffer`
/// does (`macromedia.asc.parser.InputBuffer`): a UTF-16 BOM selects
/// UTF-16 decoding, everything else is UTF-8. Undecodable bytes become
/// `U+FFFD` (lossy). The UTF-16 branch skips the two-byte BOM and
/// decodes by the mark (`FF FE` = LE, `FE FF` = BE), one odd trailing
/// byte becoming `U+FFFD` — deliberately fixing the measured reference
/// bug (skip three, always BE: UTF-16LE `hello` -> `ello` + replacement).
#[must_use]
pub fn decode_source_text(bytes: &[u8]) -> String {
    let little_endian = match bytes.get(..2) {
        Some([0xFF, 0xFE]) => Some(true),
        Some([0xFE, 0xFF]) => Some(false),
        _ => None,
    };
    if let Some(le) = little_endian {
        let rest = bytes.get(2..).unwrap_or_default();
        let (chunks, tail) = rest.as_chunks::<2>();
        let mut units: Vec<u16> = chunks
            .iter()
            .map(|chunk| {
                if le {
                    u16::from_le_bytes([chunk[0], chunk[1]])
                } else {
                    u16::from_be_bytes([chunk[0], chunk[1]])
                }
            })
            .collect();
        if !tail.is_empty() {
            units.push(0xFFFD);
        }
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}
/// Explicit root set (command-line file specs). Mirrors `SourceList`
/// (single-public-definition rule enforced by caller in this spike).
#[derive(Debug, Default)]
pub struct SourceList {
    pub sources: Vec<Source>,
}

/// Search-path resolver for dependencies. Mirrors `flex2.compiler.SourcePath`
/// plus its `SourcePathBase` caches (`SourcePathBase.java:354-360`):
/// resolved `sources`, definition `hits`/`misses`, and the `dirs`
/// directory-existence map keyed by full path with [`SourcePath::NO_DIR`]
/// for known-missing parents. The caches sit behind `Arc<Mutex<…>>` so
/// the `Clone` the adapters make shares one cache set, like the single
/// Java instance.
#[derive(Clone, Debug)]
pub struct SourcePath {
    pub directories: Vec<String>,
    pub allow_overlap: bool,
    /// Extension search driven by MIME type, in order
    /// (`SourcePathBase.findFile` `:444-464`; defaults at `WebTierAPI.java:346-349`).
    pub mime_types: Vec<String>,
    /// Collected `ClasspathOverlap` warnings (`SourcePath.java:351,360`).
    pub warnings: Vec<crate::ClasspathOverlap>,
    /// Canonical application parent skipped at ingest because a
    /// declared entry already covers it (`SourcePath.java:277-288`;
    /// rebase resolution for former `staging/overlap.rs` ef68bbc2):
    /// kept in `directories` for resolution order, excluded from
    /// overlap-warning `seen` sets.
    pub(crate) covered_parent: Option<String>,
    pub(crate) sources: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Source>>>,
    pub(crate) hits: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    pub(crate) misses: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    pub(crate) dirs: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, String>>>,
}

impl Default for SourcePath {
    fn default() -> Self {
        SourcePath {
            directories: Vec::new(),
            allow_overlap: false,
            mime_types: Self::default_mime_types(),
            warnings: Vec::new(),
            covered_parent: None,
            sources: std::sync::Arc::default(),
            hits: std::sync::Arc::default(),
            misses: std::sync::Arc::default(),
            dirs: std::sync::Arc::default(),
        }
    }
}

impl SourcePath {
    /// `SourcePathBase.NO_DIR` (`SourcePath.java:275`): the `dirs` cache
    /// sentinel for a known-missing directory.
    pub const NO_DIR: &str = "";

    /// `WebTierAPI.getSourcePathMimeTypes()` (`WebTierAPI.java:346-349`).
    #[must_use]
    pub fn default_mime_types() -> Vec<String> {
        vec![
            mime::AS.to_string(),
            mime::MXML.to_string(),
            mime::FXG.to_string(),
        ]
    }

    /// `SourcePath(String[] mimeTypes, boolean allowSourcePathOverlap)`
    /// (`SourcePath.java:55-59`) — mime types first, directories added
    /// later via [`SourcePath::add_directories`].
    #[must_use]
    pub fn new(mime_types: Vec<String>, allow_overlap: bool) -> Self {
        SourcePath {
            allow_overlap,
            mime_types,
            ..Self::default()
        }
    }

    /// Directories + overlap flag, default mime types (`SourcePath.java:55-59`
    /// plus `addPathElements`); the constructor CLI/test literals use.
    #[must_use]
    pub fn from_directories(directories: Vec<String>, allow_overlap: bool) -> Self {
        SourcePath {
            allow_overlap,
            ..Self::default()
        }
        .ingest_all(directories)
    }

    /// Declared directories plus the application parent
    /// (`addApplicationParentToSourcePath`, `SourcePath.java:277-288`):
    /// declared entries ingest first; the parent then joins
    /// unchecked unless an existing declared entry already covers
    /// it (either-direction subdirectory match), in which case it
    /// stays in `directories` for resolution but out of warning
    /// computation.
    #[must_use]
    pub fn from_directories_and_parent(
        parent: String,
        directories: Vec<String>,
        allow_overlap: bool,
    ) -> Self {
        let mut path = Self::from_directories(directories, allow_overlap);
        path.ingest_application_parent(parent);
        path
    }

    /// Directories + overlap flag + explicit mime types.
    #[must_use]
    pub fn from_parts(
        directories: Vec<String>,
        allow_overlap: bool,
        mime_types: Vec<String>,
    ) -> Self {
        SourcePath {
            allow_overlap,
            mime_types,
            ..Self::default()
        }
        .ingest_all(directories)
    }

    fn ingest_all(mut self, directories: Vec<String>) -> Self {
        self.ingest_directories(directories);
        self
    }

    /// Append directories (`addPathElements`, `SourcePath.java:290-323`):
    /// overlap warnings collect per call (`resolve/sourcepath_overlap.rs`).
    pub fn add_directories(&mut self, directories: Vec<String>) {
        self.ingest_directories(directories);
    }

    /// `SourcePathBase.clearCache()` (`SourcePath.java:570-575`): clears
    /// `hits`/`misses`/`dirs` (the `sources` map survives, as in Java).
    pub fn clear_cache(&self) {
        if let Ok(mut hits) = self.hits.lock() {
            hits.clear();
        }
        if let Ok(mut misses) = self.misses.lock() {
            misses.clear();
        }
        if let Ok(mut dirs) = self.dirs.lock() {
            dirs.clear();
        }
    }
}

/// Abstract source provider so `SourceList`, `SourcePath`, SWC catalogs,
/// and test fakes share one seam.
pub trait SourceResolver {
    fn resolve(&self, qname: &str) -> Option<Source>;
}

impl SourceResolver for SourceList {
    fn resolve(&self, qname: &str) -> Option<Source> {
        let dotted = qname.replace('/', ".");
        self.sources
            .iter()
            .find(|s| s.name.replace('/', ".").contains(&dotted))
            .cloned()
    }
}
