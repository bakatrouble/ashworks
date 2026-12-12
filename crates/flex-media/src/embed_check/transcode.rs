//! Transcoder routing and on-disk source resolution.

use std::path::{Path, PathBuf};

/// Transcoder identity: Java class name (for `UnsupportedAttribute`) plus
/// the supported attribute set.
pub(crate) struct Transcoder {
    pub(crate) class: &'static str,
    pub(crate) attrs: &'static [&'static str],
}

/// Route an explicit mime type to its transcoder.
pub(crate) fn transcoder_for(mime: &str) -> Option<Transcoder> {
    let lower = mime.to_ascii_lowercase();
    let t = match lower.as_str() {
        "image/png" | "image/gif" => Transcoder {
            class: "flex2.compiler.media.LosslessImageTranscoder",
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
            class: "flex2.compiler.media.JPEGTranscoder",
            attrs: &[
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
                "smoothing",
            ],
        },
        "audio/mpeg" => Transcoder {
            class: "flex2.compiler.media.SoundTranscoder",
            attrs: &[],
        },
        "application/x-font-truetype"
        | "application/x-font-opentype"
        | "application/x-font"
        | "application/x-font-ttc"
        | "application/x-dfont" => Transcoder {
            class: "flex2.compiler.media.FontTranscoder",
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
            class: "flex2.compiler.media.SVGTranscoder",
            attrs: &[
                "scaleGridTop",
                "scaleGridLeft",
                "scaleGridBottom",
                "scaleGridRight",
            ],
        },
        "application/x-shockwave-flash" => Transcoder {
            class: "flex2.compiler.media.MovieTranscoder",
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
            class: "flex2.compiler.media.PBJTranscoder",
            attrs: &[],
        },
        "text/xml" => Transcoder {
            class: "flex2.compiler.media.XMLTranscoder",
            attrs: &["encoding"],
        },
        "application/octet-stream" => Transcoder {
            class: "flex2.compiler.media.DataTranscoder",
            attrs: &[],
        },
        "skin" => Transcoder {
            class: "flex2.compiler.media.SkinTranscoder",
            attrs: &["skinClass"],
        },
        _ => return None,
    };
    Some(t)
}

/// File extension to MIME type (`MimeMappings.findMimeType`).
pub(crate) fn mime_for_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "gif" => Some("image/gif"),
        "mp3" => Some("audio/mpeg"),
        "svg" => Some("image/svg"),
        "swf" => Some("application/x-shockwave-flash"),
        "xml" => Some("text/xml"),
        "ttf" => Some("application/x-font-truetype"),
        "ttc" => Some("application/x-font-ttc"),
        "otf" => Some("application/x-font-opentype"),
        "dfont" => Some("application/x-dfont"),
        "pbj" => Some("application/x-pbj"),
        _ => None,
    }
}

/// Resolve `source` against `base_dir` for reading. SWC archive sources
/// (`<archive>.swc$<entry>`, the compiler's resolved embed form) resolve
/// to the archive file itself.
pub(crate) fn resolve_source(base_dir: &Path, source: &str) -> Option<PathBuf> {
    if let Some((archive, _)) = split_archive_entry(source) {
        let path = Path::new(archive);
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            base_dir.join(path)
        };
        return joined.is_file().then_some(joined);
    }
    let path = Path::new(source);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base_dir.join(path)
    };
    joined.is_file().then_some(joined)
}

/// Split a compiler-resolved SWC embed source (`archive.swc$entry`) into
/// `(archive, entry)`.
pub(crate) fn split_archive_entry(source: &str) -> Option<(&str, &str)> {
    let idx = source.find(".swc$")?;
    Some((&source[..idx + 4], &source[idx + 5..]))
}

/// Read `source` bytes against `base_dir`, reading the zip entry for
/// SWC archive (`$`) sources.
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

/// Absolutize a path for reference messages (the harness masks the
/// workdir, so absolute paths canonicalize).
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
