//! Catalog definitions of one compiled unit.
//!
//! Mirrors `As3Compiler.transferDefinitions`
//! (`modules/compiler/src/java/flex2/compiler/as3/As3Compiler.java:1051-1096`),
//! whose output `Swc.buildLibrary` writes as the script's `<def>` set
//! (`Swc.java:206-212`).

use ash_asc_parser::ast as A;

/// `As3Compiler.isNotPrivate` (`As3Compiler.java:996-1008`): a
/// definition transfers unless its attribute list carries `private`.
fn is_not_private(attrs: &A::Attrs) -> bool {
    !attrs.has_modifier(A::Modifiers::PRIVATE)
}

/// Every non-private top-level definition inside a package, in source
/// order: classes and interfaces (`InterfaceDefinitionNode` extends
/// `ClassDefinitionNode`), named functions (getters/setters included),
/// each `var`/`const` binding, and namespaces — except config
/// namespaces (`As3Compiler.java:1070`). Definitions outside a
/// package block never transfer (`As3Compiler.java:409-412`).
pub(super) fn top_level_defs(program: &A::Program) -> Vec<String> {
    fn qualified(prefix: &str, name: &str) -> String {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}:{name}")
        }
    }
    let mut out = Vec::new();
    for pkg in &program.packages {
        let prefix = pkg.name.as_deref().unwrap_or("");
        for item in &pkg.items {
            let A::PackageItem::Stmt(stmt) = item else {
                continue;
            };
            match &stmt.kind {
                A::StmtKind::Class(class) if is_not_private(&class.attrs) => {
                    out.push(qualified(prefix, &class.name));
                }
                A::StmtKind::Interface(iface) if is_not_private(&iface.attrs) => {
                    out.push(qualified(prefix, &iface.name));
                }
                A::StmtKind::Function(func) if is_not_private(&func.attrs) => {
                    if let Some(name) = &func.name {
                        out.push(qualified(prefix, name));
                    }
                }
                A::StmtKind::Var(var) if is_not_private(&var.attrs) => {
                    for binding in &var.bindings {
                        out.push(qualified(prefix, &binding.name));
                    }
                }
                A::StmtKind::NamespaceDef {
                    attrs,
                    name,
                    is_config,
                    ..
                } if !*is_config && is_not_private(attrs) => {
                    out.push(qualified(prefix, name));
                }
                _ => {}
            }
        }
    }
    out
}
