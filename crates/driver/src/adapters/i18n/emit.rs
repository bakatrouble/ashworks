//! Generated bundle source emission (`I18nCompiler.transform`),
//! built as `ash-ast` trees and printed through `ash-print`.

use ash_ast::as3::Span;
use ash_ast::as3::ast::{
    Attrs, ClassDef, Expr, ExprKind, FunctionDef, FunctionSig, Import, ImportPath, MetaData,
    ObjectKey, Package, PackageItem, Param, Program, Stmt, StmtKind, TypeRef, VarBinding, VarDef,
};
use ash_ids::Symbol;
use ash_print::as3::{PrintOptions, print_program};

use super::bundle_class_name;
use super::props::{PropEntry, PropValue};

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
/// The bundle emitters below build string literals as AST `Str`
/// nodes, whose printer spells the same named escapes and
/// `\uXXXX` controls (including `\u2028`/`\u2029` and DEL, which
/// this helper leaves raw): decoded values are identical, verified
/// by the escaping round-trip tests. This helper remains the
/// public, pinned spelling for callers that need the literal text.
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

/// Print options matching the reference templates' broad shape
/// (brace on its own line, unindented package contents, no space
/// after the type colon — `var x:Object`).
fn print_options() -> PrintOptions {
    PrintOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..PrintOptions::default()
    }
}

/// The flex2-compatible content object, kept as one raw-text leaf:
/// the reference writes key/value text raw between quotes in this
/// arm, including where that spelling decodes differently (or not
/// at all) — the generated text must stay byte-equivalent there,
/// so keys and text values ride verbatim while class references
/// stay bare names.
fn flex2_object(entries: &[PropEntry]) -> Expr {
    use std::fmt::Write as _;
    let mut out = String::from("{");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "\"{}\": ", entry.key);
        match &entry.value {
            PropValue::Text(value) | PropValue::Embed(value) => {
                let _ = write!(out, "\"{value}\"");
            }
            PropValue::ClassRef(Some(name)) => out.push_str(name),
            PropValue::ClassRef(None) => out.push_str("null"),
        }
    }
    out.push('}');
    Expr::spanless(ExprKind::Placeholder(out))
}

/// One bundle class (`[ExcludeClass] class … extends ResourceBundle`)
/// with constructor + `getContent()` object initializer.
fn bundle_class(locale: &str, short: &str, resource_hack: bool, content_init: Expr) -> Stmt {
    let class_name = bundle_class_name(locale, short);
    let super_args = if resource_hack {
        Vec::new()
    } else {
        vec![Expr::string(locale), Expr::string(short)]
    };
    let ctor = FunctionDef::new(
        Some(Symbol::intern(&class_name)),
        FunctionSig::new(Vec::new(), None),
    )
    .with_attrs(Attrs::from_strs(&["public"]))
    .with_statements(vec![Stmt::new(StmtKind::SuperCall {
        args: super_args,
        span: Span::ZERO,
    })]);
    let content = VarDef::new(
        false,
        vec![
            VarBinding::new(Symbol::intern("content"))
                .with_type(Some(TypeRef::simple_spanless("Object")))
                .with_init(Some(content_init)),
        ],
    );
    let get_content = FunctionDef::new(
        Some(Symbol::intern("getContent")),
        FunctionSig::new(
            Vec::<Param>::new(),
            Some(TypeRef::simple_spanless("Object")),
        ),
    )
    .with_attrs(Attrs::from_strs(&["override", "protected"]))
    .with_statements(vec![
        Stmt::new(StmtKind::Var(content)),
        Stmt::new(StmtKind::Return {
            expr: Some(Expr::ident("content")),
            span: Span::ZERO,
        }),
    ]);
    Stmt::new(StmtKind::Class(
        ClassDef::new(
            Symbol::intern(&class_name),
            vec![
                Stmt::new(StmtKind::Function(ctor)),
                Stmt::new(StmtKind::Function(get_content)),
            ],
        )
        .with_attrs(Attrs::from_strs(&["public"]))
        .with_base(Some(TypeRef::simple_spanless("ResourceBundle")))
        .with_metadata(vec![MetaData::new("ExcludeClass", Vec::new())]),
    ))
}

/// Assemble one package with one bundle class per locale.
fn bundle_package(package: &str, imports: &[String], classes: Vec<Stmt>) -> String {
    let name = if package.is_empty() {
        None
    } else {
        Some(Symbol::intern(package))
    };
    let mut items: Vec<PackageItem> = imports
        .iter()
        .map(|path| PackageItem::Import(Import::new(ImportPath::parse(path))))
        .collect();
    items.extend(
        classes
            .into_iter()
            .map(|stmt| PackageItem::Stmt(Box::new(stmt))),
    );
    let program = Program::new(vec![Package::new(name, items)], Vec::new());
    print_program(&program, &print_options())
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
    let mut imports = vec!["mx.resources.ResourceBundle".to_string()];
    if let Some((_, entries)) = per_locale.first() {
        let mut seen: Vec<&str> = Vec::new();
        for entry in entries {
            if let PropValue::ClassRef(Some(name)) = &entry.value
                && !seen.contains(&name.as_str())
            {
                seen.push(name.as_str());
                imports.push(name.clone());
            }
        }
    }
    let classes: Vec<Stmt> = per_locale
        .iter()
        .map(|(locale, entries)| {
            // File (entry) order: bundle content is an object literal
            // keyed by name, so key order is not behavioral; this
            // replaces the reference `Properties`/`ConcurrentHashMap`
            // bucket walk.
            let content_init = if flex2_compatible {
                flex2_object(entries)
            } else {
                let fields: Vec<(ObjectKey, Expr)> = entries
                    .iter()
                    .map(|entry| {
                        let value = match &entry.value {
                            PropValue::Text(value) | PropValue::Embed(value) => {
                                Expr::string(value.as_str())
                            }
                            PropValue::ClassRef(Some(name)) => Expr::dotted(name),
                            PropValue::ClassRef(None) => Expr::null(),
                        };
                        (ObjectKey::Str(entry.key.clone()), value)
                    })
                    .collect();
                Expr::spanless(ExprKind::Object(fields))
            };
            bundle_class(locale, short, resource_hack, content_init)
        })
        .collect();
    bundle_package(package, &imports, classes)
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
    let classes: Vec<Stmt> = per_locale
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
            let fields: Vec<(ObjectKey, Expr)> = deduped
                .iter()
                .map(|(key, value)| (ObjectKey::Str(key.clone()), Expr::string(value.as_str())))
                .collect();
            bundle_class(
                locale,
                short,
                false,
                Expr::spanless(ExprKind::Object(fields)),
            )
        })
        .collect();
    bundle_package(
        package,
        &["mx.resources.ResourceBundle".to_string()],
        classes,
    )
}
