//! CSS qualified-type diagnostics (`StyleModule.convertTypeSelector`
//! warning shapes) for the `CssAdapter` parse1 pass.

use super::embed;
use crate::{CompilationUnit, Source};
use flex_css::{CheckLevel, CssDiag};

/// Warn for namespace-qualified type selectors the framework does not
/// define (`StyleModule.convertTypeSelector`): `Cannot resolve namespace
/// qualified type`. The check is name-based over the seeded symbol table
/// (an approximation of the manifest lookup, documented in the css-media
/// parity notes).
pub(super) fn check_qualified_types(
    sheet: &flex_css::StyleSheet,
    source: &Source,
    text: &str,
    symbols: &crate::SymbolTable,
    unit: &mut CompilationUnit,
) {
    let path = embed::display_path(source);
    let default_ns = sheet.namespaces.iter().find(|n| n.prefix.is_none());
    let mut rules: Vec<&flex_css::StyleRule> = Vec::new();
    for rule in &sheet.rules {
        match rule {
            flex_css::Rule::Style(style) => rules.push(style),
            flex_css::Rule::Media(media) => rules.extend(media.rules.iter()),
            flex_css::Rule::FontFace(_)
            | flex_css::Rule::Import(_)
            | flex_css::Rule::IgnoredAtRule { .. } => {}
        }
    }
    for rule in rules {
        for selector in &rule.selectors {
            for part in &selector.ast.parts {
                let Some(name) = part.type_name.as_deref() else {
                    continue;
                };
                if name == "global" || name == "*" {
                    continue;
                }
                let qualified = part.ns_prefix.is_some() || default_ns.is_some();
                if !qualified {
                    continue;
                }
                if !class_defined(symbols, name) {
                    let raw = selector.raw.trim();
                    let display = raw
                        .split('|')
                        .next_back()
                        .unwrap_or(raw)
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    let diag = CssDiag {
                        line: i32::try_from(rule.line).unwrap_or(i32::MAX),
                        level: CheckLevel::Warning,
                        sac: false,
                        message: format!(
                            "Cannot resolve namespace qualified type '{name}' in CSS selector '{display}'"
                        ),
                    };
                    let lines: Vec<&str> = text.lines().collect();
                    unit.diagnostics
                        .push(embed::generic_block(&path, &lines, &diag));
                }
            }
        }
    }
}

/// Whether any defined class has this simple name.
fn class_defined(symbols: &crate::SymbolTable, name: &str) -> bool {
    symbols.definitions.keys().any(|def| {
        def.rsplit(['.', ':'])
            .next()
            .is_some_and(|last| last == name)
    })
}
