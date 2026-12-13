//! MXML data-binding validation: undefined names inside `{expr}` /
//! `@{expr}` bindings.
//!
//! Java map: the `DataBindingExtension` / ASC analysis of generated
//! binding functions with `MxmlLogAdapter` remapping (`modules/compiler/
//! src/java/flex2/compiler/...`). Each binding is checked in reference
//! order; every `Access of undefined property` diagnostic becomes one
//! `path(line):  Error:` block with the binding line as excerpt, and the
//! exit code is the `Error:` count. Only undefined-property diagnostics
//! are reported (method-call, import and builder-rule diagnostics belong
//! to sibling passes); syntax-broken bindings report the ASC parser's
//! own diagnostics (`({expr});` probe): the first at the binding line,
//! the cascade at the document end (the generated program's EOF
//! fragment), matching the reference's fragment remapping.

mod scrape;
mod text;
mod warnings;

use asc_frontend::ast::{PackageItem, Stmt};
use scrape::{Binding, scrape_bindings, scrape_ids, script_bodies};

use super::embed::display_path;
use super::report;
use crate::{CompileError, Source};

/// Validate every binding expression against the document scope (Script
/// bodies, MXML `id`s, framework catalog). Reports one block per
/// undefined name in file order.
pub fn validate_mxml_bindings(
    source: &Source,
    text: &str,
    symbols: &crate::SymbolTable,
    unit: &mut crate::CompilationUnit,
) -> Result<(), CompileError> {
    let (scripts, externals) = script_bodies(text);
    let bindings = scrape_bindings(text);
    // No early return on empty bindings: `<fx:Binding>`-only documents
    // still produce binding warnings below.
    // Syntax diagnostics are scope-independent: compute them before
    // any bail-out below (a Script fragment that will not parse even
    // as a class-body fragment must not silence them, matching the
    // reference's generated-code ASC pass).
    let last_line = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
    let syntax: Vec<Vec<(u32, String)>> = bindings
        .iter()
        .map(|binding| {
            binding_syntax(
                &normalized_expr(&binding.expr),
                binding.line,
                last_line,
                binding.two_way,
            )
        })
        .collect();
    let path = display_path(source);
    let lines: Vec<&str> = text.lines().collect();
    // Script programs parse once; a broken Script disables binding
    // validation (its own diagnostics come from the ASC pipeline), as
    // does an unresolvable external script (its names are unknowable).
    let mut script_texts = scripts;
    let Some(loaded) = load_external_scripts(source, &externals) else {
        return bail_with_warnings(
            source, &path, &lines, text, &bindings, &syntax, symbols, unit,
        );
    };
    script_texts.extend(loaded);
    let mut script_programs = Vec::new();
    for body in &script_texts {
        // Script bodies land in the generated component class, so they
        // parse as class-body fragments (`public var` at top level);
        // the bare-program parse rejects exactly those members and
        // would silence binding validation for typical documents.
        let Ok(program) = asc_frontend::parser::parse_script_body(body) else {
            return bail_with_warnings(
                source, &path, &lines, text, &bindings, &syntax, symbols, unit,
            );
        };
        script_programs.push(program);
    }
    let declared = script_declared_names(&script_programs);
    let ids = scrape_ids(text);
    let mut id_decls = String::new();
    for id in &ids {
        if !declared.iter().any(|d| d == id) {
            use std::fmt::Write as _;
            // No `public`: the fragment parses standalone only without
            // it (top-level `public` needs a package in current ASC).
            let _ = writeln!(id_decls, "var {id}:*;");
        }
    }
    let id_program = if id_decls.is_empty() {
        None
    } else {
        asc_frontend::parser::parse(&id_decls).ok()
    };
    // Script statements shared by every binding scope (document scope is
    // one file scope: scripts, id declarations and the wrapper merge into
    // a single program per binding, so names resolve across them).
    let mut scope_statements = Vec::new();
    for program in &script_programs {
        scope_statements.extend(program.statements.clone());
    }
    if let Some(program) = &id_program {
        scope_statements.extend(program.statements.clone());
    }
    let mut resolver = asc_frontend::semantics::Resolver::new();
    let wrapper_for = collect_wrappers(&bindings, &scope_statements, &syntax, &mut resolver);
    let catalog = crate::resolve::SymbolCatalog::new(symbols);
    let resolution = resolver.finish_with_catalog(Some(&catalog), None);
    // Binding warnings ride `unit.diagnostics` (printed by the CLI,
    // exit unaffected): square-bracket accesses and unwatchable
    // `<fx:Binding>` chains (`DataBindingFirstPassEvaluator`).
    unit.diagnostics.extend(warnings::binding_warnings(
        &path,
        &lines,
        text,
        &bindings,
        &script_programs,
        symbols,
    ));
    let mut blocks: Vec<String> = Vec::new();
    // Resolver diagnostics arrive in wrapper-position order; regroup by
    // binding (file order) so the blocks match the reference sequence.
    let mut per_binding: Vec<Vec<&str>> = vec![Vec::new(); bindings.len()];
    for diag in resolution.errors() {
        if !diag.message.starts_with("Access of undefined property ") {
            continue;
        }
        if let Some(index) = wrapper_index(&diag.path)
            && wrapper_for.get(index).is_some_and(Option::is_some)
        {
            per_binding[index].push(diag.message.as_str());
        }
    }
    for (index, binding) in bindings.iter().enumerate() {
        if !syntax[index].is_empty() {
            for (line, message) in &syntax[index] {
                let line = i32::try_from(*line).unwrap_or(i32::MAX);
                blocks.push(report::error_line(&path, line, message, &lines));
            }
            continue;
        }
        for message in &per_binding[index] {
            let line = i32::try_from(binding.line).unwrap_or(i32::MAX);
            blocks.push(report::error_line(&path, line, message, &lines));
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    let errors = blocks.len();
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: report::join_blocks(&blocks),
        errors,
    })
}

/// Build one resolver wrapper per syntactically clean binding, plus
/// the ASC syntax diagnostics for the broken ones.
fn collect_wrappers(
    bindings: &[Binding],
    scope_statements: &[Stmt],
    syntax: &[Vec<(u32, String)>],
    resolver: &mut asc_frontend::semantics::Resolver,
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
        match asc_frontend::parser::parse(&wrapper) {
            Ok(mut program) => {
                // An inline `*ItemRenderer` component inherits `data`
                // from the renderer base class (the wrapper class has
                // no base, so declare it in the binding scope).
                if binding.in_item_renderer
                    && let Ok(decl) = asc_frontend::parser::parse("var data:*;")
                {
                    program.statements.extend(decl.statements);
                }
                program.statements.extend(scope_statements.iter().cloned());
                resolver.add_source(&wrapper_path(index), &program);
                wrapper_for.push(Some(index));
            }
            Err(_) => wrapper_for.push(None),
        }
    }
    wrapper_for
}

/// Bail-out with textual warnings: bracket-access and fx:Binding
/// warnings fire even when script scope is unknowable (minus the
/// script-typed XML roots), then only syntax blocks are emitted.
#[allow(
    clippy::too_many_arguments,
    reason = "threaded bail context (source, rendered path/lines, text, bindings, syntax, symbols, unit)"
)]
fn bail_with_warnings(
    source: &Source,
    path: &str,
    lines: &[&str],
    text: &str,
    bindings: &[Binding],
    syntax: &[Vec<(u32, String)>],
    symbols: &crate::SymbolTable,
    unit: &mut crate::CompilationUnit,
) -> Result<(), CompileError> {
    unit.diagnostics.extend(warnings::binding_warnings(
        path,
        lines,
        text,
        bindings,
        &[],
        symbols,
    ));
    syntax_bail(source, path, lines, syntax)
}

/// Emit only the syntax blocks (the bail-out shape when script scope
/// is unknowable): clean bindings contribute nothing.
fn syntax_bail(
    source: &Source,
    path: &str,
    lines: &[&str],
    syntax: &[Vec<(u32, String)>],
) -> Result<(), CompileError> {
    let mut blocks = Vec::new();
    for diags in syntax {
        for (line, message) in diags {
            let line = i32::try_from(*line).unwrap_or(i32::MAX);
            blocks.push(report::error_line(path, line, message, lines));
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    let errors = blocks.len();
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body: report::join_blocks(&blocks),
        errors,
    })
}

/// Load external `<Script source="...">` bodies relative to the MXML
/// file's directory. Returns `None` when any external is unresolvable
/// (in-memory sources have no directory; a missing/unreadable file):
/// its names are unknowable, so validation stays silent instead of
/// guessing.
fn load_external_scripts(source: &Source, externals: &[String]) -> Option<Vec<String>> {
    if externals.is_empty() {
        return Some(Vec::new());
    }
    let file_path = source.file_path.as_deref()?;
    let base_dir: &std::path::Path = file_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| std::path::Path::new("."), |p| p);
    let mut out = Vec::new();
    for relative in externals {
        let Ok(body) = std::fs::read_to_string(base_dir.join(relative)) else {
            return None;
        };
        out.push(body);
    }
    Some(out)
}

/// Wrapper source path for binding `index` (round-trips through
/// [`wrapper_index`]).
fn wrapper_path(index: usize) -> String {
    format!("__binding{index}")
}

/// Binding index for a wrapper source path, if any.
fn wrapper_index(path: &str) -> Option<usize> {
    path.strip_prefix("__binding")?.parse().ok()
}

/// Strip a leading `@` used as an E4X attribute marker inside braces
/// (`{@a}` validates as `a`); two-way `@{...}` never reaches here (the
/// extractor strips the outer `@` first).
fn normalized_expr(expr: &str) -> String {
    let trimmed = expr.trim();
    if let Some(rest) = trimmed.strip_prefix('@')
        && rest
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
    {
        return rest.to_string();
    }
    trimmed.to_string()
}

/// Top-level `var` / `function` / `class` / `interface` names declared by
/// the Script programs (used to skip redundant `id` declarations).
fn script_declared_names(programs: &[asc_frontend::ast::Program]) -> Vec<String> {
    let mut out = Vec::new();
    for program in programs {
        for pkg in &program.packages {
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    push_stmt(stmt, &mut out);
                }
            }
        }
        for stmt in &program.statements {
            push_stmt(stmt, &mut out);
        }
    }
    out
}

/// Record the declared name(s) of one Script statement, if any.
fn push_stmt(stmt: &Stmt, out: &mut Vec<String>) {
    match stmt {
        Stmt::Var(var) => {
            for binding in &var.bindings {
                out.push(binding.name.clone());
            }
        }
        Stmt::Function(func) => {
            if let Some(name) = &func.name {
                out.push(name.clone());
            }
        }
        Stmt::Class(class) => out.push(class.name.clone()),
        Stmt::Interface(iface) => out.push(iface.name.clone()),
        _ => {}
    }
}

/// ASC syntax diagnostics for one binding expression, remapped the way
/// the reference's fragment log adapter does: the first diagnostic at
/// the binding's MXML line, the recovery cascade at the document end
/// (the generated program's EOF fragment). Empty when clean.
fn binding_syntax(
    expr: &str,
    binding_line: u32,
    last_line: u32,
    two_way: bool,
) -> Vec<(u32, String)> {
    // Two-way `@{expr}` generates the expression twice as a
    // statement-position assignment target (the reverse setter and the
    // watcher expression in `_bindingsSetup`). Java ASC treats a leading
    // identifier at directive position as a namespace attribute, so two
    // adjacent identifiers `x y` report `expected a definition keyword
    // (such as function) after attribute x, not y.` in both fragments —
    // one diagnostic remapped to the binding line, one to the generated
    // program's EOF line. The one-way `{expr}` probe wraps in parentheses
    // and keeps the ordinary expression-parser wording.
    if two_way
        && let Some((attr, found)) = adjacent_ident_pair(expr)
    {
        let message = format!(
            "Syntax error: expected a definition keyword (such as function) after attribute {attr}, not {found}."
        );
        // The generated setter fragment is analyzed before the watcher
        // fragment, so the EOF-line diagnostic comes first (the harness
        // only block-sorts when every block is a bare header; these carry
        // excerpts, so source order is observable).
        return vec![(last_line, message.clone()), (binding_line, message)];
    }
    let probe = format!("({expr});");
    match asc_frontend::parser::parse_all(&probe) {
        Ok(_) => Vec::new(),
        Err(diags) => diags
            .iter()
            .enumerate()
            .map(|(order, diag)| {
                let line = if order == 0 { binding_line } else { last_line };
                (line, diag.message.clone())
            })
            .collect(),
    }
}

/// First two whitespace-separated identifier tokens of `expr`, when the
/// expression starts with adjacent identifiers (`x y`, `x y z`). Java ASC's
/// directive parser reads the first as a namespace attribute and the
/// second as the unexpected token after it; any other shape falls back to
/// the ordinary parenthesized-expression probe.
fn adjacent_ident_pair(expr: &str) -> Option<(&str, &str)> {
    let trimmed = expr.trim_start();
    let first = trimmed.split_whitespace().next()?;
    if !is_ident(first) {
        return None;
    }
    let rest = trimmed[first.len()..].trim_start();
    let second = rest.split_whitespace().next()?;
    is_ident(second).then_some((first, second))
}

fn is_ident(token: &str) -> bool {
    let mut chars = token.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}
