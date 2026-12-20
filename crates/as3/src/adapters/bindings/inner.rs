//! Inline-component scope construction and resolver wrapper building
//! for binding validation (split from `mod.rs` for the layout cap).

use ash_asc_parser::ast::{Stmt, StmtKind};

use super::regions::inline_component_regions;
use super::scrape::{Binding, blanked_for_bindings, scrape_ids, script_bodies};
use super::{normalized_expr, script_declared_names, wrapper_path};

/// Declaration-only scope statements: binding validation needs the
/// *names* a Script body declares (functions, vars, imports, classes),
/// never its executable logic. In the reference, binding expressions
/// compile into methods of the generated document class
/// (`ImplementationGenerator` binding functions) and resolve against
/// the complete class scope — own members in any order plus the
/// superclass chain — while script bodies are analyzed separately by
/// the generated-Script ASC pass in that same class context. The
/// port simulates the scope with top-level wrapper statements, where
/// function bodies flow-check in file scope: loads of members
/// declared later in the script, or inherited from the superclass,
/// then spuriously report undefined and are attributed to the
/// binding. Stripping bodies/initializers keeps name resolution
/// (the only thing binding checks consume) and drops the leak;
/// script-internal diagnostics still surface from the generated
/// program pass.
pub(super) fn declaration_only(statements: &[Stmt]) -> Vec<Stmt> {
    let mut out = Vec::new();
    for stmt in statements {
        match &stmt.kind {
            StmtKind::Function(func) => {
                let mut func = func.clone();
                func.body = None;
                for param in &mut func.sig.params {
                    param.default = None;
                }
                out.push(Stmt::new(StmtKind::Function(func)));
            }
            StmtKind::Var(var) => {
                let mut var = var.clone();
                for binding in &mut var.bindings {
                    binding.init = None;
                }
                out.push(Stmt::new(StmtKind::Var(var)));
            }
            StmtKind::Class(class) => {
                let mut class = class.clone();
                class.members = declaration_only(&class.members);
                out.push(Stmt::new(StmtKind::Class(class)));
            }
            StmtKind::Import(_) | StmtKind::Interface(_) => out.push(stmt.clone()),
            _ => {}
        }
    }
    out
}

/// Per-region inner scopes for every inline `<fx:Component>` body.
/// Inline bodies are separate units in the reference
/// (`InterfaceCompiler.createInlineComponentUnit`,
/// `InterfaceCompiler.java:1418-1473`): their bindings resolve
/// against the inline document's own scripts/ids (plus the
/// `outerDocument` host var `DocumentInfo.java:80-84` declares),
/// never the host document's members — an unqualified host `id` or
/// script var inside an inline body is `Access of undefined
/// property` there, in either declaration order. Regions whose
/// inner scope is unknowable (broken/external inner script) come
/// back `None` and fall back to the host scope at the call site.
/// Host Script *imports* stay in the inner resolution environment
/// (the catalog-backed external-wildcard fallback that lets
/// renderer-base members such as `treeListData` resolve in item
/// renderers), but host member declarations do not.
pub(super) fn inner_scopes(
    text: &str,
    scope_statements: &[Stmt],
    defines: &[(String, String)],
    bindings: &[Binding],
    source_path: Option<&ash_resolve::SourcePath>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
) -> Vec<Option<Vec<Stmt>>> {
    let regions = inline_component_regions(&blanked_for_bindings(text));
    let host_imports: Vec<Stmt> = scope_statements
        .iter()
        .filter(|stmt| matches!(&stmt.kind, StmtKind::Import(_)))
        .cloned()
        .collect();
    regions
        .iter()
        .enumerate()
        .map(|(index, region)| {
            inline_scope(text, region.start, region.end, defines).map(|mut scope| {
                let mut merged = host_imports.clone();
                merged.append(&mut scope);
                // Inherited members of the inline root class's chain
                // (`data` on a DataRenderer root, `width` on a Group
                // root) scope the region's bindings exactly like
                // document-superclass members scope the host's
                // (`super_scope::inline_region_scope_statements`).
                if let Some(root_element) = &region.root_element {
                    let inherited = super::super_scope::inline_region_scope_statements(
                        text,
                        region.start,
                        root_element,
                        index,
                        bindings,
                        &merged,
                        source_path,
                        tables,
                    );
                    merged.extend(inherited);
                }
                merged
            })
        })
        .collect()
}

/// Scope statements for one inline-component region: its own Script
/// bodies plus its own `id`s. `None` when the inner scope is
/// unknowable (external inner script, or an inner Script body that
/// does not parse), so the caller falls back to the host scope.
pub(super) fn inline_scope(
    text: &str,
    start: usize,
    end: usize,
    defines: &[(String, String)],
) -> Option<Vec<Stmt>> {
    let slice = text.get(start..end)?;
    let (bodies, externals) = script_bodies(slice);
    if !externals.is_empty() {
        return None;
    }
    let mut programs = Vec::new();
    for body in &bodies {
        programs.push(
            ash_asc_parser::parser::define_parse::parse_script_body_with_defines(body, defines)
                .ok()?,
        );
    }
    let declared = script_declared_names(&programs);
    let mut id_decls = String::new();
    for id in scrape_ids(slice) {
        if !declared.iter().any(|d| d == &id) {
            use std::fmt::Write as _;
            let _ = writeln!(id_decls, "var {id}:*;");
        }
    }
    let mut statements = Vec::new();
    for program in &programs {
        statements.extend(declaration_only(&program.statements));
    }
    if !id_decls.is_empty() {
        statements.extend(ash_asc_parser::parser::parse(&id_decls).ok()?.statements);
    }
    // An inner `[HostComponent(…)]` injects `hostComponent` into the
    // inner unit's scope exactly as in the host document (see
    // `host_scope_statements`).
    if !declared.iter().any(|d| d == "hostComponent")
        && super::regions::metadata_declares_host_component(slice)
        && let Ok(decl) = ash_asc_parser::parser::parse("var hostComponent:*;")
    {
        statements.extend(decl.statements);
    }
    Some(statements)
}

/// Build one resolver wrapper per syntactically clean binding, plus
/// the ASC syntax diagnostics for the broken ones.
pub(super) fn collect_wrappers(
    bindings: &[Binding],
    scope_statements: &[Stmt],
    inner_scopes: &[Option<Vec<Stmt>>],
    syntax: &[Vec<(u32, String)>],
    resolver: &mut ash_asc_semantics::semantics::Resolver,
) -> Vec<Option<usize>> {
    let mut wrapper_for: Vec<Option<usize>> = Vec::new();
    for (index, binding) in bindings.iter().enumerate() {
        let expr = normalized_expr(&binding.expr);
        if expr.is_empty() || !syntax[index].is_empty() {
            wrapper_for.push(None);
            continue;
        }
        let wrapper = format!(
            "package __B {{\npublic class __W {{\nfunction __b():void {{\nvar __v:* = ({expr});\n}}\n}}\n}}"
        );
        match ash_asc_parser::parser::parse(&wrapper) {
            Ok(mut program) => {
                let scope: &[Stmt] = binding
                    .inline_region
                    .and_then(|region| inner_scopes.get(region))
                    .and_then(|scope| scope.as_deref())
                    .unwrap_or(scope_statements);
                // An inline `*ItemRenderer` component inherits `data`
                // from the renderer base class (the wrapper class has
                // no base, so declare it in the binding scope) —
                // unless the region scope already declares it through
                // the root-class chain walk (`inline_region_scope_
                // statements`), which would duplicate the declaration.
                let declares_data = scope.iter().any(|stmt| {
                    matches!(&stmt.kind, StmtKind::Var(var) if var.bindings.iter().any(|b| b.name == "data"))
                });
                if binding.in_item_renderer
                    && !declares_data
                    && let Ok(decl) = ash_asc_parser::parser::parse("var data:*;")
                {
                    program.statements.extend(decl.statements);
                }
                // Every inline document declares an `outerDocument`
                // var typed by the host class (`DocumentInfo.java:
                // 80-84`), so explicit `outerDocument.x` binding
                // sources resolve inside inline bodies.
                if binding.inline_region.is_some()
                    && let Ok(decl) = ash_asc_parser::parser::parse("var outerDocument:*;")
                {
                    program.statements.extend(decl.statements);
                }
                program.statements.extend(scope.iter().cloned());
                resolver.add_source(&wrapper_path(index), &program);
                wrapper_for.push(Some(index));
            }
            Err(_) => wrapper_for.push(None),
        }
    }
    wrapper_for
}
