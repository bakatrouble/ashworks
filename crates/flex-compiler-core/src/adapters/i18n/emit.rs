//! Generated bundle source emission (`I18nCompiler.transform`).

use super::props::{PropEntry, PropValue};
use super::{bundle_class_name, order};

/// Escape a value for an AS3 double-quoted string literal.
///
/// This follows `I18nCompiler.escape` (`I18nCompiler.java:480-485`) /
/// `StringUtils.formatString` (`flash/util/StringUtils.java:437-490`)
/// for the named escapes, but intentionally **preserves observable
/// string values** where that Java helper does not (user decision,
/// 2026-12-14):
///
/// * A literal backslash is always doubled, including before `u`.
///   Java leaves it single there, so the ASC scanner would decode
///   `\u0041` in the generated source as `A`. The property value is
///   the six-character `\u0041` and must stay that way.
/// * Control characters without a named escape are emitted as
///   `\uXXXX`, not Java's `\x<N>X` (which ASC reads as literal text,
///   e.g. `x1X`). The named `\b`/`\f`/`\v` escapes are kept because
///   the ASC scanner resolves them (`InputBuffer.java:618-631`).
#[must_use]
pub fn escape_as_string(value: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\u{0008}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\u{000C}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Emit typed bundle source (`I18nCompiler.transform` +
/// `codegenContent`/`codegenImports`/`codegenSuper`,
/// `I18nCompiler.java:310-474`): `ClassReference` values render as the
/// bare class name (or `null`) with an added import, plain text is
/// quoted/escaped unless flex2-compatible, resolvable `Embed`
/// directives stay verbatim quoted text (the documented gap above).
#[must_use]
pub fn emit_bundle_source_typed(
    package: &str,
    short: &str,
    per_locale: &[(String, Vec<PropEntry>)],
    resource_hack: bool,
    flex2_compatible: bool,
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "package {package}");
    out.push_str("{\n\n");
    out.push_str("import mx.resources.ResourceBundle;\n");
    if let Some((_, entries)) = per_locale.first() {
        let mut seen: Vec<&str> = Vec::new();
        for entry in entries {
            if let PropValue::ClassRef(Some(name)) = &entry.value
                && !seen.contains(&name.as_str())
            {
                seen.push(name.as_str());
                let _ = writeln!(out, "import {name};");
            }
        }
    }
    out.push('\n');
    for (locale, entries) in per_locale {
        let class_name = bundle_class_name(locale, short);
        out.push_str("[ExcludeClass]\n\n");
        let _ = writeln!(out, "public class {class_name} extends ResourceBundle");
        out.push_str("{\n");
        let _ = writeln!(out, "    public function {class_name}()");
        out.push_str("    {\n");
        if resource_hack {
            out.push_str("        super();\n");
        } else {
            let _ = writeln!(out, "        super(\"{locale}\", \"{short}\");");
        }
        out.push_str("    }\n\n");
        out.push_str("    override protected function getContent():Object\n");
        out.push_str("    {\n");
        out.push_str("        var content:Object =\n");
        out.push_str("        {\n");
        let keys: Vec<String> = entries.iter().map(|e| e.key.clone()).collect();
        let ordered: Vec<&PropEntry> = order::chm_iteration_order(&keys)
            .into_iter()
            .map(|index| &entries[index])
            .collect();
        for (index, entry) in ordered.iter().enumerate() {
            let comma = if index + 1 < ordered.len() { "," } else { "" };
            let key = if flex2_compatible {
                entry.key.clone()
            } else {
                escape_as_string(&entry.key)
            };
            let rendered = match &entry.value {
                PropValue::Text(value) | PropValue::Embed(value) => {
                    if flex2_compatible {
                        format!("\"{value}\"")
                    } else {
                        format!("\"{}\"", escape_as_string(value))
                    }
                }
                PropValue::ClassRef(Some(name)) => name.clone(),
                PropValue::ClassRef(None) => "null".to_string(),
            };
            let _ = writeln!(out, "            \"{key}\": {rendered}{comma}");
        }
        out.push_str("        };\n");
        out.push_str("        return content;\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }
    out.push_str("}\n");
    out
}

/// Emit the generated AS3 for one bundle short name across locales: a
/// single `package` block with one `ResourceBundle` subclass per locale
/// (port of `I18nCompiler.transform(Source, TranslationInfo[])`).
#[must_use]
pub fn emit_bundle_source(
    package: &str,
    short: &str,
    per_locale: &[(String, Vec<(String, String)>)],
) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "package {package}");
    out.push_str("{\n\n");
    out.push_str("import mx.resources.ResourceBundle;\n\n");
    for (locale, entries) in per_locale {
        let class_name = bundle_class_name(locale, short);
        out.push_str("[ExcludeClass]\n\n");
        let _ = writeln!(out, "public class {class_name} extends ResourceBundle");
        out.push_str("{\n");
        let _ = writeln!(out, "    public function {class_name}()");
        out.push_str("    {\n");
        let _ = writeln!(out, "        super(\"{locale}\", \"{short}\");");
        out.push_str("    }\n\n");
        out.push_str("    override protected function getContent():Object\n");
        out.push_str("    {\n");
        out.push_str("        var content:Object =\n");
        out.push_str("        {\n");
        // Java iterates the `Properties` entry set (modern JDKs back
        // it with a `ConcurrentHashMap`): bucket order over first-seen
        // keys (later duplicates overwrite in place).
        let mut deduped: Vec<(String, String)> = Vec::new();
        for (key, value) in entries {
            if let Some(slot) = deduped.iter_mut().find(|(known, _)| known == key) {
                slot.1.clone_from(value);
            } else {
                deduped.push((key.clone(), value.clone()));
            }
        }
        let keys: Vec<String> = deduped.iter().map(|(key, _)| key.clone()).collect();
        let ordered: Vec<&(String, String)> = order::chm_iteration_order(&keys)
            .into_iter()
            .map(|index| &deduped[index])
            .collect();
        for (index, (key, value)) in ordered.iter().enumerate() {
            let comma = if index + 1 < ordered.len() { "," } else { "" };
            let _ = writeln!(
                out,
                "            \"{}\": \"{}\"{comma}",
                escape_as_string(key),
                escape_as_string(value)
            );
        }
        out.push_str("        };\n");
        out.push_str("        return content;\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }
    out.push_str("}\n");
    out
}
