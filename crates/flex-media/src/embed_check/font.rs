//! Font-asset validation (`FontTranscoder` order).

use super::Checker;
use super::transcode::{EmbedResolveContext, absolutize, read_resolved_bytes, resolve_embed};

/// `java.io.EOFException` stack trace Batik prints for a truncated sfnt
/// table directory (`Font.read` ← `TableDirectory.<init>`), verbatim.
const BATIK_FONT_EOF_TRACE: &str = "\
java.io.EOFException
\tat java.base/java.io.RandomAccessFile.readFully(RandomAccessFile.java:503)
\tat java.base/java.io.RandomAccessFile.readInt(RandomAccessFile.java:923)
\tat org.apache.flex.forks.batik.svggen.font.table.DirectoryEntry.<init>(DirectoryEntry.java:39)
\tat org.apache.flex.forks.batik.svggen.font.table.TableDirectory.<init>(TableDirectory.java:45)
\tat org.apache.flex.forks.batik.svggen.font.Font.read(Font.java:156)
\tat org.apache.flex.forks.batik.svggen.font.Font.create(Font.java:197)
\tat flash.fonts.BatikFontManager.createFontFromLocation(BatikFontManager.java:174)
\tat flash.fonts.BatikFontManager.getEntryFromLocation(BatikFontManager.java:136)
\tat flash.fonts.CachedFontManager.createDefineFont(CachedFontManager.java:103)
\tat flex2.compiler.media.FontTranscoder.getDefineFont(FontTranscoder.java:270)
\tat flex2.compiler.media.FontTranscoder.doTranscode(FontTranscoder.java:173)
\tat flex2.compiler.media.AbstractTranscoder.transcode(AbstractTranscoder.java:126)
\tat flex2.compiler.as3.EmbedUtil.transcode(EmbedUtil.java:239)
\tat flex2.compiler.as3.EmbedUtil.transcode(EmbedUtil.java:121)
\tat flex2.compiler.as3.EmbedEvaluator.generateSources(EmbedEvaluator.java:377)
\tat flex2.compiler.as3.EmbedEvaluator.generateSources(EmbedEvaluator.java:355)
\tat flex2.compiler.as3.EmbedEvaluator.evaluate(EmbedEvaluator.java:104)
\tat macromedia.asc.parser.ClassDefinitionNode.evaluate(ClassDefinitionNode.java:104)
\tat flash.swf.tools.as3.EvaluatorAdapter.evaluate(EvaluatorAdapter.java:357)
\tat macromedia.asc.parser.StatementListNode.evaluate(StatementListNode.java:58)
\tat flash.swf.tools.as3.EvaluatorAdapter.evaluate(EvaluatorAdapter.java:942)
\tat flex2.compiler.as3.EmbedEvaluator.evaluate(EmbedEvaluator.java:337)
\tat macromedia.asc.parser.ProgramNode.evaluate(ProgramNode.java:78)
\tat flex2.compiler.as3.EmbedExtension.parse2(EmbedExtension.java:76)
\tat flex2.compiler.as3.As3Compiler.parse2(As3Compiler.java:468)
\tat flex2.compiler.CompilerAPI.parse2(CompilerAPI.java:2953)
\tat flex2.compiler.CompilerAPI.parse2(CompilerAPI.java:2910)
\tat flex2.compiler.CompilerAPI.batch2(CompilerAPI.java:476)
\tat flex2.compiler.CompilerAPI.batch(CompilerAPI.java:1296)
\tat flex2.compiler.CompilerAPI.compile(CompilerAPI.java:1527)
\tat flex2.compiler.CompilerAPI.compile(CompilerAPI.java:1397)
\tat flex2.tools.Mxmlc.mxmlc(Mxmlc.java:304)
\tat flex2.tools.Mxmlc.main(Mxmlc.java:80)";

/// True when `bytes` end inside the sfnt table directory (12-byte header
/// present, but fewer than `16 * numTables` directory bytes follow).
fn is_truncated_sfnt_directory(bytes: &[u8]) -> bool {
    if bytes.len() < 12 {
        return false;
    }
    let num_tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    bytes.len() < 12 + num_tables * 16
}

/// Java `flash.fonts.FontFace` style bits (`FontFace.java:34-36`).
pub const FONT_FACE_PLAIN: i32 = 0;
/// Java `FontFace.BOLD` bit (`FontFace.java:35`).
pub const FONT_FACE_BOLD: i32 = 1;
/// Java `FontFace.ITALIC` bit (`FontFace.java:36`).
pub const FONT_FACE_ITALIC: i32 = 2;

/// Java `value.trim().toLowerCase()` (`FontTranscoder.java:431,459`).
fn normalized(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

/// Bold core shared by both Java statics: `startsWith("bold")`, else
/// `Integer.parseInt` >= 700 (`FontTranscoder.java:432-447`,
/// `FontFaceRule.java:358-373`). Rust's `i32` parse matches Java's
/// `parseInt` here: optional sign, digits only, overflow fails.
fn bold_normalized(value: &str) -> bool {
    value.starts_with("bold") || value.parse::<i32>().is_ok_and(|w| w >= 700)
}

/// Italic core shared by both Java statics: equals `italic` or
/// `oblique` (`FontTranscoder.java:460`, `FontFaceRule.java:330`) —
/// a prefix such as `italic2` does not count.
fn italic_normalized(value: &str) -> bool {
    value == "italic" || value == "oblique"
}

/// Java `FontTranscoder.isBold` (`FontTranscoder.java:425-451`): the
/// caller behind `MovieTranscoder.extractDefineFont`
/// (`MovieTranscoder.java:93`) and `FontTranscoder.getFontStyle`
/// (`FontTranscoder.java:416`). No quote stripping.
#[must_use]
pub fn is_bold(value: Option<&str>) -> bool {
    value.is_some_and(|v| bold_normalized(&normalized(v)))
}

/// Java `FontTranscoder.isItalic` (`FontTranscoder.java:453-465`).
/// No quote stripping.
#[must_use]
pub fn is_italic(value: Option<&str>) -> bool {
    value.is_some_and(|v| italic_normalized(&normalized(v)))
}

/// Java `FontFaceRule` quote handling: after trim/lowercase, strip one
/// leading `"`, then one trailing `"` when present
/// (`FontFaceRule.java:323-329, 350-356`).
fn font_face_normalized(value: &str) -> String {
    let mut text = normalized(value);
    if text.starts_with('"') {
        text = text[1..].to_string();
        if text.ends_with('"') {
            text.pop();
        }
    }
    text
}

/// Java `FontFaceRule.isBold(String)` static (`FontFaceRule.java:344-377`).
#[must_use]
pub fn is_bold_font_face_rule(value: Option<&str>) -> bool {
    value.is_some_and(|v| bold_normalized(&font_face_normalized(v)))
}

/// Java `FontFaceRule.isItalic(String)` static (`FontFaceRule.java:317-335`).
#[must_use]
pub fn is_italic_font_face_rule(value: Option<&str>) -> bool {
    value.is_some_and(|v| italic_normalized(&font_face_normalized(v)))
}

/// First comma token, Java `StringTokenizer` first element
/// (`FontFaceRule.java:270-273, 281-284`).
fn first_token(value: &str) -> &str {
    value.split(',').next().unwrap_or(value)
}

/// Java `FontFaceRule.getFontStyle` bitfield (`FontFaceRule.java:248-292`):
/// starts at `FontFace.PLAIN`; the first comma token of the style
/// descriptor adds `ITALIC`, of the weight descriptor adds `BOLD`,
/// each judged by the `FontFaceRule` statics above.
#[must_use]
pub fn font_face_style(weight: Option<&str>, style: Option<&str>) -> i32 {
    let mut bits = FONT_FACE_PLAIN;
    if let Some(style) = style
        && is_italic_font_face_rule(Some(first_token(style)))
    {
        bits += FONT_FACE_ITALIC;
    }
    if let Some(weight) = weight
        && is_bold_font_face_rule(Some(first_token(weight)))
    {
        bits += FONT_FACE_BOLD;
    }
    bits
}

/// Java `FontFaceRule.isBold()` instance overload (`FontFaceRule.java:294-300`).
#[must_use]
pub fn font_face_is_bold(style: i32) -> bool {
    style == FONT_FACE_BOLD || style == FONT_FACE_BOLD + FONT_FACE_ITALIC
}

/// Java `FontFaceRule.isItalic()` instance overload (`FontFaceRule.java:302-308`).
#[must_use]
pub fn font_face_is_italic(style: i32) -> bool {
    style == FONT_FACE_ITALIC || style == FONT_FACE_BOLD + FONT_FACE_ITALIC
}

/// Validate a unicode range spec the way `FontManager.getUnicodeRanges`
/// does, returning the offending uppercased element on failure.
pub(crate) fn check_unicode_range(spec: &str) -> Option<String> {
    let cleaned: String = spec
        .chars()
        .map(|c| match c {
            ';' | '\n' | '\r' | '\u{000C}' => ' ',
            c => c,
        })
        .collect();
    for element in cleaned.split(',') {
        let element = element.trim().to_ascii_uppercase();
        if element.is_empty() {
            continue;
        }
        let Some(range) = element.strip_prefix("U+") else {
            return Some(element);
        };
        let range = range.trim();
        let (low, high) = if range.find('?').is_some_and(|at| at > 0) {
            if range.contains('-') {
                return Some(element);
            }
            (range.replace('?', "0"), range.replace('?', "F"))
        } else if let Some(dash) = range.find('-') {
            if dash == 0 {
                return Some(element);
            }
            let low = range[..dash].trim().to_string();
            let mut high = range[dash + 1..].trim().to_string();
            if let Some(stripped) = high.strip_prefix("U+") {
                high = stripped.trim().to_string();
            }
            (low, high)
        } else if range.len() <= 8 {
            (range.to_string(), range.to_string())
        } else {
            return Some(element);
        };
        let parse_hex = |s: &str| u32::from_str_radix(s.trim(), 16).ok();
        if parse_hex(&low).is_none() {
            return Some(element);
        }
        if parse_hex(&high).is_none() {
            return Some(element);
        }
    }
    None
}

/// `FontTranscoder.doTranscode` order: params → resolve → alias → ranges →
/// font bytes.
pub(crate) fn check_font(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let base_dir = ctx.base_dir;
    if checker.arg("source").is_some()
        && (checker.arg("systemFont").is_some() || checker.arg("sourceList").is_some())
    {
        let col = checker.col;
        checker.fail(
            "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    }
    let Some(resolved) = resolve_embed(ctx, source, checker.arg("_resolvedSource")) else {
        let col = checker.col;
        checker.fail(
            format!("unable to resolve '{source}' for transcoding"),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    let alias = checker
        .arg("fontName")
        .or_else(|| checker.arg("fontFamily"))
        .map(str::to_string);
    let Some(alias) = alias else {
        let col = checker.col;
        checker.fail(
            "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'".to_string(),
            false,
            Some(col),
        );
        checker.unable(source);
        return;
    };
    if let Some(ranges) = checker.arg("unicodeRange").map(str::to_string)
        && let Some(bad) = check_unicode_range(&ranges)
    {
        let col = checker.col;
        checker.fail(format!("invalid Unicode range '{bad}'"), false, Some(col));
        checker.unable(source);
        return;
    }
    let bytes = read_resolved_bytes(base_dir, source, &resolved).unwrap_or_default();
    if ttf_parser::Face::parse(&bytes, 0).is_err() {
        // Batik's `Font.read` dies with EOFException while reading the
        // table directory of a truncated sfnt; `Trace.error` prints the
        // raw stack trace before the transcoding error block.
        if is_truncated_sfnt_directory(&bytes) {
            checker.prefix = Some(BATIK_FONT_EOF_TRACE.to_string());
        }
        checker.fail(
            format!(
                "exception during transcoding: Unexpected exception encountered while reading font file '{}'",
                absolutize(base_dir, &resolved)
            ),
            false,
            None,
        );
        let col = checker.col;
        checker.fail(format!("unable to build font '{alias}'"), false, Some(col));
        checker.unable(source);
    }
}
