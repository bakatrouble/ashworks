//! `[Embed]` validation with Java-exact diagnostics.
//!
//! Java map: `EmbedUtil.transcode` + the `flex2.compiler.media.*Transcoder`
//! `doTranscode` checks (`modules/compiler/src/java/flex2/compiler/...`).
//! Each failure logs the transcoder error at `(line): col: 1` with the
//! `[Embed]` line as excerpt, followed by `Unable to transcode <source>.`
//! with an empty excerpt; exit code is the `Error:` count. Only the failure
//! shapes the reference produces are modeled; anything else passes through
//! silently so valid embeds keep their empty stderr.

use std::path::Path;

mod font;
mod font_loop;
mod media;
mod svg_check;
mod transcode;

pub use font::{
    FONT_FACE_BOLD, FONT_FACE_ITALIC, FONT_FACE_PLAIN, font_face_is_bold, font_face_is_italic,
    font_face_style, is_bold, is_bold_font_face_rule, is_italic, is_italic_font_face_rule,
};

use font_loop::check_font;
use media::{check_fxg, check_image, check_movie, check_sound, check_svg};
use transcode::transcoder_for;

pub use transcode::EmbedResolveContext;

/// One scraped `[Embed]` block: 1-based position plus ordered params.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbedMeta {
    /// 1-based line of the `[`.
    pub line: u32,
    /// 1-based column of the `[`.
    pub col: u32,
    /// Named `key="value"` params in source order.
    pub args: Vec<(String, String)>,
    /// Bare positional params in source order.
    pub positional: Vec<String>,
}

/// One reference-shaped diagnostic from embed validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmbedDiag {
    /// 1-based source line.
    pub line: u32,
    /// Column when the reference prints one (`col: N`); `None` renders
    /// the `path(line): Error:` shape without column or caret.
    pub col: Option<u32>,
    /// Exact localized message.
    pub message: String,
    /// True for the trailing `Unable to transcode` block (empty excerpt,
    /// caret only); false renders the source line as excerpt.
    pub excerpt_empty: bool,
    /// Raw JVM stderr lines Java prints before the block (stack traces
    /// from `Trace.error`/`printStackTrace` paths), joined to the block
    /// with a single newline.
    pub prefix: Option<String>,
}

/// Validation context: accumulates reference-shaped diagnostics.
pub(crate) struct Checker<'a> {
    pub(crate) diags: Vec<EmbedDiag>,
    pub(crate) line: u32,
    pub(crate) col: u32,
    pub(crate) meta: &'a EmbedMeta,
    /// Pending raw JVM stderr prefix for the next pushed diagnostic.
    pub(crate) prefix: Option<String>,
}

impl Checker<'_> {
    pub(crate) fn fail(&mut self, message: String, excerpt_empty: bool, col: Option<u32>) {
        self.diags.push(EmbedDiag {
            line: self.line,
            col,
            message,
            excerpt_empty,
            prefix: self.prefix.take(),
        });
    }

    pub(crate) fn arg(&self, key: &str) -> Option<&str> {
        self.meta
            .args
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn unable(&mut self, source: &str) {
        let col = self.col;
        self.fail(format!("Unable to transcode {source}."), true, Some(col));
    }
}

/// Validate one `[Embed]` block. `known_classes` answers skin-class
/// resolution (dot or colon form). `base_dir` anchors relative sources.
pub fn check_embed(
    base_dir: &Path,
    meta: &EmbedMeta,
    known_classes: &dyn Fn(&str) -> bool,
) -> Vec<EmbedDiag> {
    let ctx = EmbedResolveContext::new(base_dir);
    check_embed_with_context(&ctx, meta, known_classes)
}

/// Validate one `[Embed]` block under an explicit resolve context
/// (path root / source-path dirs / resolved-paths cache, mirroring the
/// `AtEmbed.resolveSource` chain inputs).
pub fn check_embed_with_context(
    ctx: &EmbedResolveContext<'_>,
    meta: &EmbedMeta,
    known_classes: &dyn Fn(&str) -> bool,
) -> Vec<EmbedDiag> {
    let mut checker = Checker {
        diags: Vec::new(),
        line: meta.line,
        col: meta.col,
        meta,
        prefix: None,
    };

    // Source / symbol split (`getMetaDataValues` `#` handling).
    let mut source: Option<String> = checker.arg("source").map(str::to_string);
    let mut symbol: Option<String> = checker.arg("symbol").map(str::to_string);
    if source.is_none()
        && let Some(first) = meta.positional.first()
    {
        source = Some(first.clone());
    }
    if let Some(src) = source.clone()
        && let Some(hash) = src.find('#')
    {
        source = Some(src[..hash].to_string());
        if symbol.is_none() {
            symbol = Some(src[hash + 1..].to_string());
        }
    }

    // MIME inference (`EmbedUtil.java:202-222`): explicit `mimeType`,
    // else the source extension (`MimeMappings.findMimeType`).
    let explicit_mime = checker.arg("mimeType").filter(|m| !m.is_empty());
    let mime = explicit_mime.map(str::to_string).or_else(|| {
        source
            .as_deref()
            .and_then(crate::transcoder::mime_for_source)
            .map(str::to_string)
    });

    // Sourceless paths: skin class lookup (`SkinTranscoder.java:66-72`,
    // `findSourceByQName` via `known_classes`) and font
    // systemFont/sourceList locations (`FontTranscoder.java:113-129`).
    if source.is_none() {
        if let Some(skin) = checker.arg("skinClass").map(str::to_string) {
            let colon = skin.replace('.', ":");
            if !known_classes(&skin) && !known_classes(&colon) {
                let col = checker.col;
                checker.fail(
                    format!("class for skin '{skin}' not found"),
                    false,
                    Some(col),
                );
            }
            return checker.diags;
        }
        let is_font_mime = mime.as_deref().is_some_and(|m| {
            crate::transcoder::TranscoderKind::for_mime(m)
                == Some(crate::transcoder::TranscoderKind::Font)
        });
        if checker.arg("systemFont").is_some()
            || checker.arg("sourceList").is_some()
            || is_font_mime
        {
            check_font(ctx, "", &mut checker);
        }
        return checker.diags;
    }
    let source = source.unwrap_or_default();
    // `UnrecognizedExtension` (`EmbedUtil.java:212-216`): no explicit
    // mimeType and no recognized source extension.
    let Some(mime) = mime else {
        let col = checker.col;
        checker.fail(
            format!(
                "'{source}' does not have a recognized extension, and a mimeType was not provided"
            ),
            false,
            Some(col),
        );
        checker.unable(&source);
        return checker.diags;
    };
    // `NoMatchingTranscoder` (`EmbedUtil.java:224-229`).
    let Some(transcoder) = transcoder_for(&mime) else {
        let col = checker.col;
        checker.fail(
            format!("no transcoder registered for mimeType '{mime}'"),
            false,
            Some(col),
        );
        checker.unable(&source);
        return checker.diags;
    };

    if !attribute_gate(meta, &transcoder, &source, &mut checker) {
        return checker.diags;
    }

    // Transcoder-specific checks (`doTranscode` order).
    let kind = transcoder.class;
    if kind.ends_with("FontTranscoder") {
        check_font(ctx, &source, &mut checker);
    } else if kind.ends_with("MovieTranscoder") {
        check_movie(ctx, &source, symbol.as_deref(), &mut checker);
    } else if kind.ends_with("SoundTranscoder") {
        check_sound(ctx, &source, &mut checker);
    } else if kind.ends_with("LosslessImageTranscoder") || kind.ends_with("JPEGTranscoder") {
        check_image(ctx, &source, &mut checker);
    } else if kind.ends_with("SVGTranscoder") {
        check_svg(ctx, &source, &mut checker);
    } else if kind.ends_with("FlexFXG2SWFTranscoder") {
        check_fxg(ctx, &source, &mut checker);
    }
    checker.diags
}

/// Attribute gate in Java `HashMap` iteration order
/// (`AbstractTranscoder.java:101-112`); false when a diagnostic was
/// pushed and the caller stops.
fn attribute_gate(
    meta: &EmbedMeta,
    transcoder: &transcode::Transcoder,
    source: &str,
    checker: &mut Checker<'_>,
) -> bool {
    let mut names: Vec<String> = meta.args.iter().map(|(k, _)| k.clone()).collect();
    names.sort();
    names.dedup();
    let order = crate::java_hash::hashmap_iteration_order(&names);
    for index in order {
        let attr = &names[index];
        // `AbstractTranscoder.transcode` skips (`:104-108`): `_` keys,
        // source/mimeType/exportSymbol (case-insensitive), original.
        if attr.starts_with('_')
            || attr.eq_ignore_ascii_case("source")
            || attr.eq_ignore_ascii_case("mimeType")
            || attr.eq_ignore_ascii_case("exportSymbol")
            || attr == "original"
        {
            continue;
        }
        if !transcoder.attrs.contains(&attr.as_str()) {
            let col = checker.col;
            checker.fail(
                format!(
                    "transcoding parameter '{attr}' is not supported by '{}'",
                    transcoder.class
                ),
                false,
                Some(col),
            );
            checker.unable(source);
            return false;
        }
    }
    true
}
