//! Font-asset validation (`FontTranscoder` order).

use std::path::Path;

use super::Checker;
use super::transcode::{absolutize, resolve_source};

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

/// Java `FontTranscoder.isBold` / `isItalic` (trimmed, lowercase prefix).
pub(crate) fn is_bold(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().to_ascii_lowercase().starts_with("bold"))
}

pub(crate) fn is_italic(value: Option<&str>) -> bool {
    value.is_some_and(|v| v.trim().to_ascii_lowercase().starts_with("italic"))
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
pub(crate) fn check_font(base_dir: &Path, source: &str, checker: &mut Checker<'_>) {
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
    let Some(resolved) = resolve_source(base_dir, source) else {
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
    let bytes = super::transcode::read_source_bytes(base_dir, source).unwrap_or_default();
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
