//! Subject qualification: type selectors resolved to qualified class names.
//!
//! The reference `StylesContainer` names each `CSSSelector` by the class the
//! type selector resolves to (`mx|Button` → `mx.controls.Button`). The
//! namespace comes from the stylesheet's `@namespace` declarations (prefixed
//! or default); the class comes from the caller's manifest lookup.

use crate::model::{Rule, StyleSheet};

/// Rewrite every type selector's name to the class `resolve(uri, name)`
/// returns (a dotted qualified name). Unresolved names are left as written.
/// Namespace prefixes are dropped from resolved compounds.
pub fn qualify_sheet(sheet: &mut StyleSheet, resolve: &dyn Fn(&str, &str) -> Option<String>) {
    let namespaces = sheet.namespaces.clone();
    for rule in &mut sheet.rules {
        qualify_rule(rule, &namespaces, resolve);
    }
}

fn qualify_rule(
    rule: &mut Rule,
    namespaces: &[crate::model::NamespaceDecl],
    resolve: &dyn Fn(&str, &str) -> Option<String>,
) {
    match rule {
        Rule::Style(style) => {
            for selector in &mut style.selectors {
                for part in &mut selector.ast.parts {
                    qualify_compound(part, namespaces, resolve);
                }
            }
        }
        Rule::Media(media) => {
            for style in &mut media.rules {
                for selector in &mut style.selectors {
                    for part in &mut selector.ast.parts {
                        qualify_compound(part, namespaces, resolve);
                    }
                }
            }
        }
        Rule::FontFace(_) | Rule::Import(_) | Rule::IgnoredAtRule { .. } => {}
    }
}

fn qualify_compound(
    part: &mut crate::selector::CompoundSelector,
    namespaces: &[crate::model::NamespaceDecl],
    resolve: &dyn Fn(&str, &str) -> Option<String>,
) {
    if part.universal {
        return;
    }
    let Some(name) = part.type_name.clone() else {
        return;
    };
    let prefix = part.ns_prefix.as_deref();
    let uri = namespaces
        .iter()
        .find(|decl| decl.prefix.as_deref() == prefix)
        .map(|decl| decl.uri.clone());
    let Some(uri) = uri else {
        return;
    };
    if let Some(qualified) = resolve(&uri, &name) {
        part.type_name = Some(qualified);
        part.ns_prefix = None;
    }
}
