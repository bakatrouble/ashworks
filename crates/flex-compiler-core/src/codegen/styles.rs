//! The `_<Main>_Styles` source (`StylesContainer.generateStyleSource` port).

use std::fmt::Write as _;
/// One `@Embed` asset carried by a `_Styles` unit.
#[derive(Debug, Clone, Default)]
pub struct EmbedAsset {
    /// Mangled property name (`_embed_css_…`).
    pub prop: String,
    /// Embed map attributes (`symbol`, `source`, …).
    pub attrs: Vec<(String, String)>,
    /// Whether this asset declares a font (`fontName` present).
    pub is_font: bool,
}

/// Inputs to [`emit_styles`].
#[derive(Debug, Clone, Default)]
pub struct StylesData {
    pub class_name: String,
    pub embeds: Vec<EmbedAsset>,
    /// Inheriting style names registered in `init` (empty in the driver
    /// today — discovery is a documented gap).
    pub inheriting_styles: Vec<String>,
}

/// The `_<Main>_Styles` source: embed carriers plus the static `init`
/// hook (mirrors `StylesContainer.generateStyleSource` structurally;
/// the filtered per-selector declaration body is a documented gap).
#[must_use]
pub fn emit_styles(data: &StylesData) -> String {
    let mut out = String::new();
    // StyleDef.vm renders two leading blank lines before `package`.
    out.push_str("\n\npackage \n{\n\n");
    out.push_str("import mx.core.IFlexModuleFactory;\n");
    out.push_str("import mx.core.mx_internal;\n");
    out.push_str("import mx.styles.CSSCondition;\n");
    out.push_str("import mx.styles.CSSSelector;\n");
    out.push_str("import mx.styles.CSSStyleDeclaration;\n");
    out.push_str("import mx.styles.IStyleManager2;\n");
    out.push_str("\n[ExcludeClass]\n\n");
    let _ = writeln!(out, "public class {}", data.class_name);
    out.push_str("{\n");
    for embed in &data.embeds {
        let params = embed
            .attrs
            .iter()
            .map(|(key, value)| format!("{key}='{value}'"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "    [Embed({params})]");
        let _ = writeln!(out, "    private static var {}:Class;", embed.prop);
    }
    out.push_str("    public static function init(fbs:IFlexModuleFactory):void\n");
    out.push_str("    {\n");
    out.push_str("        var styleManager:IStyleManager2 = fbs.getImplementation(\"mx.styles::IStyleManager2\") as IStyleManager2;\n");
    out.push_str("        var style:CSSStyleDeclaration;\n");
    for embed in &data.embeds {
        if embed.is_font {
            let _ = writeln!(out, "        Font.registerFont({});", embed.prop);
        }
    }
    if !data.inheriting_styles.is_empty() {
        out.push_str("        var styleNames:Array = [");
        out.push_str(
            &data
                .inheriting_styles
                .iter()
                .map(|name| format!("\"{name}\""))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push_str("];\n");
        out.push_str("        for (var i:int = 0; i < styleNames.length; i++)\n");
        out.push_str("        {\n");
        out.push_str("           styleManager.registerInheritingStyle(styleNames[i]);\n");
        out.push_str("        }\n");
    }
    out.push_str("        if (styleManager == null) {\n");
    out.push_str("            style = null;\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n\n}\n");
    out
}
