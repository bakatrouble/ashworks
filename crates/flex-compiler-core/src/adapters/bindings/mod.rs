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

mod binding_blocks;
mod chain;
mod event_blank;
mod inner;
mod regions;
mod scrape;
mod syntax;
mod text;
mod warnings;

use asc_frontend::ast::{PackageItem, Stmt};
use scrape::{Binding, scrape_bindings, scrape_ids, script_bodies};

/// Script bodies of an MXML document (inline bodies plus external
/// `source=` paths), shared with the `[Embed]` script scrape.
pub(crate) use scrape::script_bodies as mxml_script_bodies;
use syntax::binding_syntax;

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
    // Inline `include "…"` directives splice sibling files into the
    // script bodies (the ASC scanner behavior over the generated
    // class, `Parser.java:4780-4828`): expand before member collection
    // so included declarations enter the binding scope, and report a
    // missing sibling with the reference open error at its MXML line
    // instead of the undefined-property cascade.
    expand_script_includes(source, text, &path, &lines, &mut script_texts)?;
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
    let scope_statements = host_scope_statements(text, &script_programs);
    let inner_scopes = inner::inner_scopes(text, &scope_statements);
    let mut resolver = asc_frontend::semantics::Resolver::new();
    let wrapper_for = inner::collect_wrappers(
        &bindings,
        &scope_statements,
        &inner_scopes,
        &syntax,
        &mut resolver,
    );
    let catalog = crate::resolve::SymbolCatalog::new(symbols);
    let resolution = resolver.finish_with_catalog(Some(&catalog), None);
    // Binding warnings are stashed on the unit context and appended
    // by `generate` after the generated-Script lint pass: the
    // reference prints ASC lint warnings before data-binding
    // warnings (`DataBindingFirstPassEvaluator` runs after the
    // `ImplementationCompiler.analyze*` ASC pass,
    // `ImplementationCompiler.java:296-348`).
    binding_blocks::stash_binding_warnings(
        unit,
        &warnings::binding_warnings(&path, &lines, text, &bindings, &script_programs, symbols),
    );
    // Chain typing over the generated binding code (ASC
    // `FlowAnalyzer` 1119 through-a-reference diagnostics): root
    // static types come from Script var declarations and component
    // `id` classes; `<fx:Binding>` source/destination chains report
    // before attribute bindings, like the warning pass.
    let (vars, imports) = chain::script_vars(&script_programs);
    let id_classes = text::id_classes(text);
    let cache = crate::resolve::AbcCache::new();
    let tables = crate::resolve::AbcMemberTables::new(symbols, &cache);
    let typing_error = |expr: &str| -> Option<String> {
        let parsed = chain::parse_chain(expr)?;
        let root_type = chain::root_type_of(&parsed.root, &vars, &imports, &id_classes);
        chain::chain_typing_error(&parsed, root_type.as_deref(), &tables, &cache)
    };
    let mut blocks: Vec<String> = Vec::new();
    blocks.extend(binding_blocks::fx_typing_blocks(
        &path,
        &lines,
        text,
        &vars,
        &imports,
        &id_classes,
        &tables,
        &cache,
    ));
    blocks.extend(binding_blocks::attribute_binding_blocks(
        &path,
        &lines,
        &bindings,
        &syntax,
        &resolution,
        &wrapper_for,
        &typing_error,
    ));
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

/// Script statements shared by every binding scope (document scope is
/// one file scope: scripts, id declarations and the wrapper merge into
/// a single program per binding, so names resolve across them).
fn host_scope_statements(text: &str, script_programs: &[asc_frontend::ast::Program]) -> Vec<Stmt> {
    let declared = script_declared_names(script_programs);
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
    let mut scope_statements = Vec::new();
    for program in script_programs {
        scope_statements.extend(program.statements.clone());
    }
    if let Some(program) = &id_program {
        scope_statements.extend(program.statements.clone());
    }
    scope_statements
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
    binding_blocks::stash_binding_warnings(
        unit,
        &warnings::binding_warnings(path, lines, text, bindings, &[], symbols),
    );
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

/// Splice `include "…"` targets into each inline Script body against
/// the MXML file's directory. A missing target fails with the
/// reference `Unable to open included file` diagnostic at its MXML
/// line (body-relative line plus the body's start line in `text`,
/// located by verbatim search with a forward cursor so identical
/// bodies keep their own occurrences).
fn expand_script_includes(
    source: &Source,
    text: &str,
    path: &str,
    lines: &[&str],
    bodies: &mut [String],
) -> Result<(), CompileError> {
    let on_disk = source.file_path.is_some() || std::path::Path::new(&source.name).exists();
    let mut cursor = 0usize;
    for body in bodies.iter_mut() {
        let start_line = u32::try_from(text[cursor.min(text.len())..].find(body.as_str()).map_or(
            0,
            |rel| {
                cursor += rel + body.len();
                text[..cursor - body.len()].matches('\n').count()
            },
        ))
        .unwrap_or(u32::MAX)
            + 1;
        if on_disk {
            let missing: Vec<(u32, String)> = super::source_text::include_diagnostics(source, body)
                .into_iter()
                .filter(|(_, _, message)| message.starts_with("Unable to open included file"))
                .map(|(line, _, message)| (line, message))
                .collect();
            if !missing.is_empty() {
                let blocks: Vec<String> = missing
                    .iter()
                    .map(|(line, message)| {
                        report::error_line(
                            path,
                            i32::try_from(start_line + line - 1).unwrap_or(i32::MAX),
                            message,
                            lines,
                        )
                    })
                    .collect();
                return Err(CompileError::ReportedDiagnostics {
                    source: source.name.clone(),
                    body: report::join_blocks(&blocks),
                    errors: blocks.len(),
                });
            }
        }
        *body = super::asc::expand_includes_mapped(source, body).0;
    }
    Ok(())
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
