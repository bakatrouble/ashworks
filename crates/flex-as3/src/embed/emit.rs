//! Embed asset-class emitter + source/symbol helpers.

use std::fmt::Write;

/// Hand-rolled `EmbedClass.vm` emitter (no template engine, per
/// `spike-templates.md`): `;`-separated `key="value"` params in map
/// order, `[ExcludeClass]` + `[Embed(…)]` + `public class … extends …`
/// with one `public var` per extra prop.
#[must_use]
pub(crate) fn emit_embed_class(
    package: &str,
    embed_class: &str,
    base_class: &str,
    embed_map: &[(String, String)],
    embed_props: &[(String, String)],
) -> String {
    let mut out = String::new();
    // EmbedClass.vm starts with a CRLF + license comment block, which
    // renders as two leading blank lines before `package`.
    out.push_str("\n\n");
    if package.is_empty() {
        // `EmbedClass.vm` omits the `package` keyword for the default
        // package, relying on ASC's generated-source grammar; our parser
        // only accepts the explicit form (the generated text is internal,
        // never fingerprinted, so the spelling is free to differ).
        out.push_str("package\n{\n\n");
    } else {
        let _ = writeln!(out, "package {package}\n{{\n");
    }
    let _ = writeln!(out, "import {base_class};\n");
    let params = embed_map
        .iter()
        .map(|(k, v)| format!("{k}=\"{v}\""))
        .collect::<Vec<_>>()
        .join(", ");
    out.push_str("[ExcludeClass]\n");
    let _ = writeln!(out, "[Embed({params})]\n");
    let _ = write!(out, "public class {embed_class} extends {base_class}\n{{\n");
    let _ = write!(
        out,
        "    public function {embed_class}()\n    {{\n        super();\n    }}\n\n"
    );
    for (k, v) in embed_props {
        let _ = writeln!(out, "    public var {k}:{v};");
    }
    out.push_str("}\n\n}\n");
    out
}

/// `PBJTranscoder.generateSource`: the `Shader` subclass source (the
/// `ByteArray` subclass rides as a second generated unit).
#[must_use]
pub(crate) fn emit_pbj_shader_class(
    package: &str,
    embed_class: &str,
    byte_array_class: &str,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "package {package}\n{{");
    out.push_str("import flash.display.Shader;\n");
    out.push_str("import flash.utils.ByteArray;\n");
    out.push_str("import mx.core.IFlexAsset;\n");
    if !package.is_empty() {
        let _ = writeln!(out, "import {byte_array_class};");
    }
    out.push('\n');
    let _ = writeln!(
        out,
        "public class {embed_class} extends Shader implements IFlexAsset\n{{"
    );
    let _ = writeln!(out, "\tpublic function {embed_class}()\n    {{");
    out.push_str("        super();\n");
    let _ = writeln!(out, "        byteCode = new {byte_array_class}();");
    out.push_str("    }\n}\n}\n");
    out
}

/// `NameFormatter.toColon`: only the last dot becomes a colon.
pub(crate) fn to_colon(dotted: &str) -> String {
    match dotted.rfind('.') {
        Some(i) => format!("{}:{}", &dotted[..i], &dotted[i + 1..]),
        None => dotted.to_string(),
    }
}
/// Splits `source#symbol` like `EmbedEvaluator.getMetaDataValues`.
pub(crate) fn split_symbol(source: &str) -> (String, Option<String>) {
    match source.split_once('#') {
        Some((s, sym)) => (s.to_string(), Some(sym.to_string())),
        None => (source.to_string(), None),
    }
}

/// `PBJTranscoder` generated units: the `Shader` subclass plus its
/// `ByteArray` subclass (`<Class>ByteArray`) carrier.
#[must_use]
pub(crate) fn pbj_generated_sources(
    package: &str,
    qualified: &str,
    asset_short: &str,
    base: &str,
    ordered: &[(String, String)],
) -> Vec<(String, String)> {
    let byte_short = format!("{asset_short}ByteArray");
    let byte_qualified = if package.is_empty() {
        byte_short.clone()
    } else {
        format!("{package}.{byte_short}")
    };
    vec![
        (
            qualified.to_string(),
            emit_pbj_shader_class(package, asset_short, &byte_qualified),
        ),
        (
            byte_qualified,
            emit_embed_class(package, &byte_short, base, ordered, &[]),
        ),
    ]
}

/// Source-less `[Embed]` initializer handling (see the parse2 call site
/// for the Java rationale). The `Class` initializer names the carrier
/// qualified (`pkg.Carrier`): Java resolves the generated class
/// reference in the containing class's package, and a bare short name
/// lowers to the public namespace when the carrier is a separate unit.
pub(crate) fn apply_source_less_initializer(
    var: &mut crate::ast::VarDef,
    embed_map: &[(String, String)],
    asset_short: &str,
    qualified: &str,
) -> bool {
    let source_less = embed_map
        .iter()
        .any(|(k, _)| matches!(k.as_str(), "skinClass" | "systemFont" | "fontFamily"));
    if !source_less {
        return false;
    }
    if var.ty == "Class" {
        var.initializer = Some(qualified.to_string());
    } else if var.ty == "String" {
        var.initializer = Some(format!("\"{asset_short}\""));
    }
    true
}

/// Recorded `systemFont` embed: generic FontAsset carrier plus the
/// asset entry (empty `source` marker; the driver resolves the
/// installed face and rewrites `source=`).
#[must_use]
pub(crate) fn system_font_asset(
    package: &str,
    qualified: &str,
    asset_short: &str,
    embed_map: &[(String, String)],
) -> (String, super::EmbedAsset) {
    let kind = super::DefineKind::Font;
    let base = kind.generated_base();
    let code = emit_embed_class(package, asset_short, base, embed_map, &[]);
    let asset = super::EmbedAsset {
        asset_class: qualified.to_string(),
        package: package.to_string(),
        source: String::new(),
        symbol: None,
        kind,
        embed_map: embed_map.to_vec(),
        css_embed: false,
        font_embed: false,
    };
    (code, asset)
}
