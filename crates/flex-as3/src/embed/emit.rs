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
