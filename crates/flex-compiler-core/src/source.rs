//! Compiler sources: `Source` identity plus the `SourceList` / `SourcePath` providers.

use std::path::{Path, PathBuf};

use crate::mime;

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

    /// A real on-disk source. `name` doubles as the display path when the
    /// file is later moved; `file_path` is what adapters read.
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

    /// A PreLink-generated unit (FlexInit / SystemManager / Styles / …).
    /// Owner `PreLink` marks it as generated so main-unit detection skips
    /// it; content is inline ActionScript compiled by the ASC adapter.
    pub fn generated(name: impl Into<String>, text: impl Into<String>) -> Self {
        let mut s = Self::new(name, mime::AS, "PreLink", 0);
        s.inline_text = Some(text.into());
        s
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

/// Decode raw source bytes the way ASC's `InputBuffer.createBuffer` does
/// (`macromedia.asc.parser.InputBuffer`): a UTF-16 BOM selects UTF-16
/// decoding, everything else is UTF-8. Two reference quirks are preserved
/// because the fingerprints depend on them:
///
/// * undecodable bytes become `U+FFFD` (lossy) rather than aborting — the
///   reference's lexer then reports its own syntax errors over the
///   replacement text;
/// * the UTF-16 branch skips **three** bytes (the Java code reuses the
///   UTF-8 BOM width for both marks), so UTF-16LE input loses its leading
///   `p` and the odd trailing byte decodes to `U+FFFD`. That is the
///   measured reference behavior for a UTF-16LE `.as` target.
#[must_use]
pub fn decode_source_text(bytes: &[u8]) -> String {
    let utf16_mark = (bytes.len() > 3 && bytes[0] == 0xFF && bytes[1] == 0xFE)
        || (bytes.len() > 1 && bytes[0] == 0xFE && bytes[1] == 0xFF);
    if utf16_mark {
        let rest = bytes.get(3..).unwrap_or_default();
        let (chunks, tail) = rest.as_chunks::<2>();
        let mut units: Vec<u16> = chunks
            .iter()
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]))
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

/// Search-path resolver for dependencies. Mirrors `SourcePath`
/// (directories + overlap warnings + optional application cache).
#[derive(Clone, Debug, Default)]
pub struct SourcePath {
    pub directories: Vec<String>,
    pub allow_overlap: bool,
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
