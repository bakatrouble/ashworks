//! Decompress → parse → re-encode round-trip harness over Ruffle `swf` 0.4.
//!
//! Parse/write only — no player, no AVM execution. Mirrors the
//! `flash.swf` pipeline (`MovieDecoder`/`MovieEncoder` ⇄ `TagDecoder`/
//! `TagEncoder` ⇄ `SwfDecoder`/`SwfEncoder`): bytes in, tag stream out,
//! bytes back out, then a byte-identity comparison.
//!
//! Anything that changes container bytes without changing the tag stream
//! (e.g. [`RoundTripOptions::recompress`]) is an explicit opt-in lossy gate.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

// Ruffle `swf` 0.4: decompress/parse/write + `Tag`/`Header` types. The names
// below are every `swf` item this module uses (no glob: the explicit list
// keeps `clippy::wildcard_imports` quiet without hiding new names).
use swf::{Compression, Fixed8, Header, Rectangle, Tag, Twips, error, parse_swf, write_swf};

/// Options controlling re-encoding.
///
/// [`RoundTripOptions::default`] preserves the source compression, which is
/// required for a byte-identity comparison.
#[derive(Clone, Copy, Debug, Default)]
pub struct RoundTripOptions {
    /// Override the output compression. `None` preserves the source file's
    /// compression. Setting this to a value different from the source is
    /// LOSSY at the byte level (decompressed tag stream is identical, but
    /// container bytes differ) and must be opted into explicitly.
    pub recompress: Option<Compression>,
}

/// Outcome of a single file round-trip.
#[derive(Clone, Debug)]
pub struct RoundTripOutcome {
    /// File that was round-tripped.
    pub path: PathBuf,
    /// SWF version from the header.
    pub version: u8,
    /// Source compression (`"none"`, `"zlib"`, `"lzma"`).
    pub source_compression: &'static str,
    /// Number of tags parsed (excluding the implicit `End`).
    pub num_tags: usize,
    /// Source file length in bytes.
    pub original_len: u64,
    /// Re-encoded length in bytes.
    pub reencoded_len: usize,
    /// Whether re-encoded bytes equal the source bytes exactly.
    pub byte_identical: bool,
    /// Byte offset of the first difference, if any.
    pub first_diff_offset: Option<usize>,
    /// `true` when `recompress` overrode the source compression (byte
    /// differences are then expected and not a defect).
    pub recompressed: bool,
    /// Variant names of the parsed tags (see [`tag_name`]), in stream order.
    /// Used for corpus histograms without pinning every `Tag` variant.
    pub tag_names: Vec<String>,
}

/// Errors from [`roundtrip_file`].
#[derive(Debug)]
pub enum RoundTripError {
    /// File-system error (open/read).
    Io(io::Error),
    /// `swf` crate parse/write error.
    Swf(error::Error),
}

impl std::fmt::Display for RoundTripError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Swf(e) => write!(f, "SWF error: {e}"),
        }
    }
}

impl std::error::Error for RoundTripError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Swf(e) => Some(e),
        }
    }
}

impl From<io::Error> for RoundTripError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<error::Error> for RoundTripError {
    fn from(e: error::Error) -> Self {
        Self::Swf(e)
    }
}

/// Short name for a compression scheme, for reports.
#[must_use]
pub fn compression_name(compression: Compression) -> &'static str {
    match compression {
        Compression::None => "none",
        Compression::Zlib => "zlib",
        Compression::Lzma => "lzma",
    }
}

/// Variant name of a tag (everything before the first `(`, `{`, or space in
/// its `Debug` form). Used for per-file tag histograms without pinning all
/// ~60 `Tag` variants in a match.
#[must_use]
pub fn tag_name(tag: &Tag<'_>) -> String {
    let debug = format!("{tag:?}");
    debug
        .split(['(', '{', ' '])
        .next()
        .unwrap_or(&debug)
        .to_owned()
}

/// Recursively collect `*.swf` files (case-insensitive) under each root,
/// sorted for deterministic reports.
pub fn collect_swf_files(roots: &[&Path]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = roots.iter().copied().map(Path::to_path_buf).collect();
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map(|rd| rd.filter_map(Result::ok).collect::<Vec<_>>());
        let Ok(mut entries) = entries else {
            continue; // Missing/unreadable root: skip, caller reports totals.
        };
        entries.sort_by_key(std::fs::DirEntry::path);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("swf"))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Encode a header + tag slice to SWF bytes.
pub fn encode(header: &Header, tags: &[Tag<'_>]) -> Result<Vec<u8>, error::Error> {
    let mut buf = Vec::new();
    write_swf(header, tags, &mut buf)?;
    Ok(buf)
}

/// Decompress → parse → re-encode one file and compare bytes.
///
/// With default options the output compression equals the source
/// compression, so `byte_identical` is expected. With `recompress` set to a
/// different scheme, byte differences are expected (`recompressed` is set).
pub fn roundtrip_file(
    path: &Path,
    options: &RoundTripOptions,
) -> Result<RoundTripOutcome, RoundTripError> {
    let original = fs::read(path)?;
    let mem = roundtrip_bytes(&original, options)?;
    let first_diff_offset = first_difference(&original, &mem.reencoded);
    Ok(RoundTripOutcome {
        path: path.to_path_buf(),
        version: mem.version,
        source_compression: compression_name(mem.source_compression),
        num_tags: mem.num_tags,
        original_len: original.len() as u64,
        reencoded_len: mem.reencoded.len(),
        byte_identical: first_diff_offset.is_none(),
        first_diff_offset,
        recompressed: Some(mem.target_compression) != Some(mem.source_compression)
            && options.recompress.is_some(),
        tag_names: mem.tag_names,
    })
}

/// In-memory result of [`roundtrip_bytes`].
#[derive(Clone, Debug)]
pub struct RoundTripMemory {
    /// SWF version from the source header.
    pub version: u8,
    /// Compression of the source file.
    pub source_compression: Compression,
    /// Compression the re-encoded bytes use (source or `recompress` override).
    pub target_compression: Compression,
    /// Number of parsed tags (excluding the implicit `End`).
    pub num_tags: usize,
    /// Variant names of the parsed tags, in stream order.
    pub tag_names: Vec<String>,
    /// Re-encoded SWF bytes.
    pub reencoded: Vec<u8>,
}

impl RoundTripMemory {
    /// True when the source file is compressed (`CWS`/`ZWS`).
    #[must_use]
    pub fn is_compressed(&self) -> bool {
        !matches!(self.source_compression, Compression::None)
    }
}

/// Decompress, parse and re-encode SWF bytes held in memory.
///
/// This is the shared core behind [`roundtrip_file`]; synthetic fixtures
/// round-trip through here without touching the file system.
pub fn roundtrip_bytes(
    original: &[u8],
    options: &RoundTripOptions,
) -> Result<RoundTripMemory, error::Error> {
    let buf = crate::limits::decompress_swf_checked(original)?;
    let movie = parse_swf(&buf)?;

    let source = movie.header.swf_header();
    let target_compression = options.recompress.unwrap_or(source.compression);
    let header = Header {
        compression: target_compression,
        version: source.version,
        stage_size: source.stage_size,
        frame_rate: source.frame_rate,
        num_frames: source.num_frames,
    };
    let reencoded = encode(&header, &movie.tags)?;
    Ok(RoundTripMemory {
        version: source.version,
        source_compression: source.compression,
        target_compression,
        num_tags: movie.tags.len(),
        tag_names: movie.tags.iter().map(tag_name).collect(),
        reencoded,
    })
}

/// Aggregate outcome of round-tripping every SWF under a set of roots.
#[derive(Clone, Debug, Default)]
pub struct CorpusReport {
    /// Roots that were scanned (as given).
    pub roots: Vec<PathBuf>,
    /// SWF files found, sorted.
    pub files: Vec<PathBuf>,
    /// Per-file outcomes for files that parsed.
    pub outcomes: Vec<RoundTripOutcome>,
    /// `(path, error)` for files that failed to read or parse.
    pub errors: Vec<(PathBuf, String)>,
    /// Tag-variant → occurrence count across all parsed files.
    pub tag_histogram: HashMap<String, usize>,
    /// Total parsed tags across all parsed files.
    pub total_tags: usize,
}

impl CorpusReport {
    /// Number of SWF files found.
    #[must_use]
    pub fn total_files(&self) -> usize {
        self.files.len()
    }

    /// Number of files that decompressed and parsed.
    #[must_use]
    pub fn parsed_ok(&self) -> usize {
        self.outcomes.len()
    }

    /// Number of files that failed to read or parse.
    #[must_use]
    pub fn parse_failures(&self) -> usize {
        self.errors.len()
    }

    /// Number of parsed files whose re-encoded bytes equal the source.
    #[must_use]
    pub fn byte_identical(&self) -> usize {
        self.outcomes.iter().filter(|o| o.byte_identical).count()
    }

    /// Number of parsed files whose re-encoded bytes differ.
    #[must_use]
    pub fn byte_different(&self) -> usize {
        self.outcomes.iter().filter(|o| !o.byte_identical).count()
    }

    /// Fraction of parsed files that are byte-identical, or `None` when
    /// nothing parsed (empty corpus).
    #[allow(
        clippy::cast_precision_loss,
        reason = "report ratio over parsed-file counts, far below 2^52 and exactly representable in f64"
    )]
    #[must_use]
    pub fn identical_rate(&self) -> Option<f64> {
        if self.outcomes.is_empty() {
            None
        } else {
            Some(self.byte_identical() as f64 / self.outcomes.len() as f64)
        }
    }

    /// Histogram entries sorted by count (descending), then name.
    #[must_use]
    pub fn sorted_histogram(&self) -> Vec<(&str, usize)> {
        let mut entries: Vec<(&str, usize)> = self
            .tag_histogram
            .iter()
            .map(|(k, &v)| (k.as_str(), v))
            .collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        entries
    }
}

/// Decompress → parse → re-encode every `*.swf` under `roots`.
///
/// Never panics on bad files: per-file failures land in
/// [`CorpusReport::errors`]. Pass `&RoundTripOptions::default()` to
/// preserve each file's compression (required for byte-identity); set
/// `recompress` only to opt into the lossy gate.
#[must_use]
pub fn roundtrip_corpus(roots: &[&Path], options: &RoundTripOptions) -> CorpusReport {
    let files = collect_swf_files(roots);
    let mut report = CorpusReport {
        roots: roots.iter().map(|p| p.to_path_buf()).collect(),
        files,
        ..CorpusReport::default()
    };
    // Clone paths to keep the borrow checker happy while pushing outcomes.
    let paths = report.files.clone();
    for path in &paths {
        // `let` binding keeps the 2021 temporary scope (drop order).
        let result = roundtrip_file(path, options);
        match result {
            Ok(outcome) => {
                for name in &outcome.tag_names {
                    *report.tag_histogram.entry(name.clone()).or_insert(0) += 1;
                }
                report.total_tags += outcome.num_tags;
                report.outcomes.push(outcome);
            }
            Err(e) => report.errors.push((path.clone(), e.to_string())),
        }
    }
    report.outcomes.sort_by(|a, b| a.path.cmp(&b.path));
    report.errors.sort_by(|a, b| a.0.cmp(&b.0));
    report
}

/// Offset of the first differing byte, or `Some(min_len)` on length
/// mismatch; `None` when the buffers are identical.
fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b.iter())
        .position(|(x, y)| x != y)
        .or_else(|| (a.len() != b.len()).then(|| a.len().min(b.len())))
}

/// Minimal `Header` for synthetic fixtures (hot emit-set shaped).
#[must_use]
pub fn test_header(compression: Compression) -> Header {
    Header {
        compression,
        version: 10,
        stage_size: Rectangle {
            x_min: Twips::ZERO,
            x_max: Twips::from_pixels(550.0),
            y_min: Twips::ZERO,
            y_max: Twips::from_pixels(400.0),
        },
        frame_rate: Fixed8::from_f32(24.0),
        num_frames: 1,
    }
}
