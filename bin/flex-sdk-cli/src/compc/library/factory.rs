//! Generated root-class source of `CompcPreLink.codegenRootClass`
//! (`CompcPreLink.java:360-405`) and the font-face harvest that
//! feeds its factory branch.

use std::path::Path;

/// Embedded font faces scraped from a source's `[Embed]` metadata:
/// `(family, bold, italic)`. Java's root factory receives a
/// `List<DefineTag>` (`PreLink.java:1843`) whose font names and
/// weight/style flags feed `codegenFontList`
/// (`PreLink.java:1572-1627`). Only font embeds count — the same
/// `fontName`/`fontFamily`/font-`mimeType` test as the root-name
/// gate. When only a font mimeType is given, the family falls back
/// to the embedded file's stem.
#[must_use]
pub fn font_faces(text: &str) -> Vec<(String, bool, bool)> {
    flex_as3::metadata::scrape(text)
        .iter()
        .filter(|scraped| scraped.meta.id == "Embed")
        .filter_map(|scraped| {
            let args = &scraped.meta.args;
            if !args.iter().any(|(k, v)| {
                k == "fontName" || k == "fontFamily" || (k == "mimeType" && v.contains("font"))
            }) {
                return None;
            }
            let family = args
                .iter()
                .find(|(k, _)| k == "fontFamily" || k == "fontName")
                .map(|(_, v)| v.clone())
                .or_else(|| {
                    args.iter()
                        .find(|(k, _)| k == "source")
                        .and_then(|(_, source)| Path::new(source).file_stem())
                        .and_then(|stem| stem.to_str())
                        .map(str::to_string)
                })?;
            // `FontTranscoder.getFontStyle` statics
            // (`FontTranscoder.java:425-465`): `bold` prefix or int
            // weight >= 700; equals `italic`/`oblique`.
            let bold = args
                .iter()
                .any(|(k, v)| k == "fontWeight" && flex_media::is_bold(Some(v.as_str())));
            let italic = args
                .iter()
                .any(|(k, v)| k == "fontStyle" && flex_media::is_italic(Some(v.as_str())));
            Some((family, bold, italic))
        })
        .collect()
}

/// Root-class source of `CompcPreLink.codegenRootClass`
/// (`CompcPreLink.java:360-405`). An empty font list takes the RSL
/// Sprite branch (`CompcPreLink.java:367-371`, `codegenRSLRootClass`
/// at `:445-472`); a non-empty list takes the factory branch
/// (`CompcPreLink.java:376-393`) and emits the full
/// `PreLink.codegenModuleFactory` body (`PreLink.java:1834-1933`).
#[must_use]
pub fn root_source(root_class: &str, fonts: &[(String, bool, bool)]) -> String {
    if fonts.is_empty() {
        return rsl_root_source(root_class);
    }
    flex_compiler_core::codegen::emit_library_root_factory(
        root_class,
        fonts,
        // getPreloaderClass falls back to the default progress bar
        // for compatibility >= 4.0 when root attributes are null
        // (`PreLink.java:2110-2129`; `CompcPreLink.java:378-384`).
        Some("mx.preloaders.SparkDownloadProgressBar"),
        // No compatibility-version override in the CompcPreLink
        // call (`PreLink.java:1810-1825,390`).
        None,
        // Default qualified type selectors (`MxmlConfiguration.java:293`).
        true,
    )
}

fn rsl_root_source(root_class: &str) -> String {
    // Byte-exact `CompcPreLink.codegenRSLRootClass` pieces
    // (`CompcPreLink.java:445-472` + `PreLink.codegenRSLSecurityWrapper`
    // `:2525-2550`): the go-to-definition `pos` metadata in the root
    // ABC is a byte offset into this text, so indentation matters.
    format!(
        "package\n{{\n\nimport flash.display.Sprite;\nimport flash.system.Security;\n\n/**\n *  @private\n */\n[ExcludeClass]\npublic class {root_class}\n    extends flash.display.Sprite\n{{\n    public function {root_class}()\n    {{\n        super();\n    }}\n\n   /*\n    *  Calls Security.allowDomain() for the SWF associated with this RSL\n    *  @param a list of domains to trust. This parameter is passed to Security.allowDomain().\n    */\n   public function allowDomainInRSL(... domains):void\n   {{\n       Security.allowDomain.apply(null, domains);\n   }}\n\n   /*\n    *  Calls Security.allowInsecureDomain() for the SWF associated with this RSL\n    *  @param a list of domains to trust. This parameter is passed to Security.allowInsecureDomain().\n    */\n   public function allowInsecureDomainInRSL(... domains):void\n   {{\n       Security.allowInsecureDomain.apply(null, domains);\n   }}\n}}\n\n}}\n"
    )
}
