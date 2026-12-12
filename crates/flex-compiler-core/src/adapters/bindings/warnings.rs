//! Binding warning assembly: square-bracket accesses and unwatchable
//! `<fx:Binding>` chains (`DataBindingFirstPassEvaluator` parity),
//! rendered into `unit.diagnostics`.

use asc_frontend::ast::{PackageItem, Stmt};

use super::report;
use super::scrape::Binding;
use super::text;

/// Binding warnings in file order: one square-bracket warning per
/// `[...]` access whose chain root is not XML/XMLList-typed, plus one
/// `UnableToDetectChanges` per `<fx:Binding>` watched chain (source,
/// and destination when two-way) whose final property carries no
/// change events on a strongly-typed owner.
pub(crate) fn binding_warnings(
    path: &str,
    lines: &[&str],
    text: &str,
    bindings: &[Binding],
    script_programs: &[asc_frontend::ast::Program],
    symbols: &crate::SymbolTable,
) -> Vec<String> {
    let mut out = Vec::new();
    let warn = |out: &mut Vec<String>, line: u32, message: String| {
        out.push(report::generic(
            path,
            i32::try_from(line).unwrap_or(i32::MAX),
            true,
            &message,
            lines,
        ));
    };
    let mut xml_roots = text::scrape_xml_ids(text);
    for program in script_programs {
        collect_xml_vars(program, &mut xml_roots);
    }
    for binding in bindings {
        for root in text::bracket_roots(&binding.expr) {
            if !xml_roots.contains(&root) {
                warn(
                    &mut out,
                    binding.line,
                    "Data binding will not be able to detect changes when using square \
                     bracket operator.  For Array, please use ArrayCollection.getItemAt() \
                     instead."
                        .to_string(),
                );
            }
        }
    }
    let fx_bindings = text::scrape_fx_bindings(text);
    if !fx_bindings.is_empty() {
        let cache = crate::resolve::AbcCache::new();
        let tables = crate::resolve::AbcMemberTables::new(symbols, &cache);
        let classes = text::id_classes(text);
        for fx in &fx_bindings {
            if let Some(name) = unwatchable_chain(&fx.source, &classes, &tables, &cache) {
                warn(
                    &mut out,
                    fx.line,
                    format!("Data binding will not be able to detect assignments to \"{name}\"."),
                );
            }
            if fx.two_way {
                if let Some(name) = unwatchable_chain(&fx.destination, &classes, &tables, &cache) {
                    warn(
                        &mut out,
                        fx.line,
                        format!(
                            "Data binding will not be able to detect assignments to \"{name}\"."
                        ),
                    );
                }
            }
        }
    }
    out
}

/// Record names of `XML`/`XMLList`-typed script variables (their
/// bracket accesses are XML-context, warning-exempt).
fn collect_xml_vars(program: &asc_frontend::ast::Program, out: &mut Vec<String>) {
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_xml_stmt(stmt, out);
            }
        }
    }
    for stmt in &program.statements {
        collect_xml_stmt(stmt, out);
    }
}

fn collect_xml_stmt(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::Var(var) => {
            for binding in &var.bindings {
                let xml_typed = binding
                    .ty
                    .as_ref()
                    .is_some_and(|ty| ty.base == "XML" || ty.base == "XMLList");
                if xml_typed && !out.contains(&binding.name) {
                    out.push(binding.name.clone());
                }
            }
        }
        Stmt::Class(class) => {
            for member in &class.members {
                collect_xml_stmt(member, out);
            }
        }
        _ => {}
    }
}

/// Final property name of `chain` when the reference would fail to
/// watch it (no `[Bindable]` on the property or its owner class, and
/// the owner is strongly typed); `None` when watchable or unknown.
fn unwatchable_chain(
    chain: &str,
    id_classes: &std::collections::HashMap<String, String>,
    tables: &crate::resolve::AbcMemberTables<'_>,
    cache: &crate::resolve::AbcCache,
) -> Option<String> {
    let parts: Vec<&str> = chain.trim().split('.').collect();
    if parts.len() < 2 {
        return None;
    }
    let mut class = id_classes.get(parts[0])?.clone();
    for part in &parts[1..parts.len() - 1] {
        let info = crate::resolve::component_info(tables, cache, &class)?;
        class = info.properties.get(*part)?.type_name.clone()?;
    }
    let info = crate::resolve::component_info(tables, cache, &class)?;
    if class == "Object" || class == "*" {
        return None;
    }
    let last = parts[parts.len() - 1];
    let prop = info.properties.get(last)?;
    if prop.bindable || info.class_bindable {
        None
    } else {
        Some(last.to_string())
    }
}
