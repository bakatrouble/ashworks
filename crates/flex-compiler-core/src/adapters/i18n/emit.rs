//! Generated bundle source emission (`I18nCompiler.transform`),
//! built as genco-as3 tokens (FLEX-231).

use genco::quote;
use genco_as3::helpers::{
    ClassItem, ExpressionStatementItem, FunctionItem, ImportDirectiveItem, MetadataItem,
    PackageItem, ReturnItem, SuperCallItem, VariableItem,
};

use super::bundle_class_name;
use super::props::{PropEntry, PropValue};
use crate::codegen::genco_render::{Tokens, braced, quoted, raw, render, seq};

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
///
/// The bundle emitters below now render string literals through
/// genco-as3 `quoted` tokens, whose writer spells the same named
/// escapes and `\uXXXX` controls (including `\u2028`/`\u2029` and
/// DEL, which this helper leaves raw): decoded values are
/// identical, verified by the escaping round-trip tests and the
/// FLEX-231 token-compare probe. This helper remains the public,
/// pinned spelling for callers that need the literal text.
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

/// A verbatim double-quoted literal token (`"value"` with the value
/// inserted unescaped): the flex2-compatible emission arm, where
/// the reference writes key/value text raw between quotes.
fn verbatim_quoted(value: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(raw("\""));
    tokens.append(raw(value));
    tokens.append(raw("\""));
    tokens
}

/// One bundle class (`[ExcludeClass] class … extends ResourceBundle`)
/// with constructor + `getContent()` object fields.
fn bundle_class(
    locale: &str,
    short: &str,
    resource_hack: bool,
    fields: &[(Tokens, Tokens)],
) -> Tokens {
    let class_name = bundle_class_name(locale, short);
    let super_call = if resource_hack {
        ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[]))
    } else {
        ExpressionStatementItem::tokens(&SuperCallItem::tokens(&[quoted(locale), quoted(short)]))
    };
    let ctor = FunctionItem::tokens("public", &class_name, &[], None, &super_call);
    let field_tokens: Vec<Tokens> = fields
        .iter()
        .enumerate()
        .map(|(index, (key, value))| {
            let mut field = key.clone();
            field.append(": ");
            field.append(value);
            if index + 1 < fields.len() {
                field.append(",");
            }
            field
        })
        .collect();
    let get_content = FunctionItem::tokens(
        "override protected",
        "getContent",
        &[],
        Some("Object"),
        &seq(&[
            VariableItem::tokens(
                "",
                false,
                "content",
                Some("Object"),
                Some(&braced(&field_tokens)),
            ),
            ReturnItem::tokens(Some(&quote!(content))),
        ]),
    );
    let class = ClassItem::tokens(
        "public",
        &class_name,
        Some("ResourceBundle"),
        &[],
        &seq(&[ctor, get_content]),
    );
    MetadataItem::tokens("ExcludeClass", &[], &class)
}

/// Assemble one package with one bundle class per locale.
fn bundle_package(package: &str, imports: &[ImportDirectiveItem], classes: &[Tokens]) -> String {
    render(&PackageItem::tokens_with_directives(
        package,
        imports,
        &seq(classes),
    ))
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
    let mut imports = vec![ImportDirectiveItem::new("mx.resources.ResourceBundle")];
    if let Some((_, entries)) = per_locale.first() {
        let mut seen: Vec<&str> = Vec::new();
        for entry in entries {
            if let PropValue::ClassRef(Some(name)) = &entry.value
                && !seen.contains(&name.as_str())
            {
                seen.push(name.as_str());
                imports.push(ImportDirectiveItem::new(name));
            }
        }
    }
    let classes: Vec<Tokens> = per_locale
        .iter()
        .map(|(locale, entries)| {
            // File (entry) order: bundle content is an object literal
            // keyed by name, so key order is not behavioral; this
            // replaces the reference `Properties`/`ConcurrentHashMap`
            // bucket walk.
            let fields: Vec<(Tokens, Tokens)> = entries
                .iter()
                .map(|entry| {
                    let key = if flex2_compatible {
                        verbatim_quoted(&entry.key)
                    } else {
                        quoted(&entry.key)
                    };
                    let value = match &entry.value {
                        PropValue::Text(value) | PropValue::Embed(value) => {
                            if flex2_compatible {
                                verbatim_quoted(value)
                            } else {
                                quoted(value)
                            }
                        }
                        PropValue::ClassRef(Some(name)) => raw(name),
                        PropValue::ClassRef(None) => quote!(null),
                    };
                    (key, value)
                })
                .collect();
            bundle_class(locale, short, resource_hack, &fields)
        })
        .collect();
    bundle_package(package, &imports, &classes)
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
    let classes: Vec<Tokens> = per_locale
        .iter()
        .map(|(locale, entries)| {
            // First-seen key order (later duplicates overwrite in
            // place): bundle content is an object literal keyed by
            // name, so key order is not behavioral; this replaces the
            // reference `Properties`/`ConcurrentHashMap` bucket walk.
            let mut deduped: Vec<(String, String)> = Vec::new();
            for (key, value) in entries {
                if let Some(slot) = deduped.iter_mut().find(|(known, _)| known == key) {
                    slot.1.clone_from(value);
                } else {
                    deduped.push((key.clone(), value.clone()));
                }
            }
            let fields: Vec<(Tokens, Tokens)> = deduped
                .iter()
                .map(|(key, value)| (quoted(key), quoted(value)))
                .collect();
            bundle_class(locale, short, false, &fields)
        })
        .collect();
    bundle_package(
        package,
        &[ImportDirectiveItem::new("mx.resources.ResourceBundle")],
        &classes,
    )
}
