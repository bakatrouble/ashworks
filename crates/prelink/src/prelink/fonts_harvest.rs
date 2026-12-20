//! `@font-face` / `[Embed]` font harvests for the loader fonts list.

use flex_resolve::CompilationUnit;

/// `@font-face` declarations scraped from unit contexts
/// (`mxml.fonts`: `family\\tbold\\titalic` records joined by `;`).
/// `@font-face` declarations scraped from unit contexts
/// (`mxml.fonts`: `family\\tbold\\titalic` records joined by `;`).
pub(super) fn collected_fonts(units: &[CompilationUnit]) -> Vec<flex_mxml::r#gen::FontFaceInfo> {
    let mut out = Vec::new();
    for unit in units {
        // `[Embed(... fontName=...)]` vars (Java collects every unit's
        // DefineFonts, url/system/[Embed] alike).
        for embed in &unit.assets.embeds {
            let arg = |key: &str| {
                embed
                    .args
                    .iter()
                    .find(|(k, _)| k.as_str() == key)
                    .map(|(_, v)| v.as_str())
            };
            if let Some(family) = arg("fontName").or_else(|| arg("fontFamily")) {
                out.push(flex_mxml::r#gen::FontFaceInfo {
                    family: family.to_string(),
                    // `FontTranscoder` statics (`FontTranscoder.java:425-465`).
                    bold: flex_media::is_bold(arg("fontWeight")),
                    italic: flex_media::is_italic(arg("fontStyle")),
                });
            }
        }
        let Some(text) = unit.context.get("mxml.fonts") else {
            continue;
        };
        for part in text.split(';') {
            let mut fields = part.split('\t');
            let (Some(family), Some(bold), Some(italic)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            out.push(flex_mxml::r#gen::FontFaceInfo {
                family: family.to_string(),
                bold: bold == "true",
                italic: italic == "true",
            });
        }
    }
    out
}
