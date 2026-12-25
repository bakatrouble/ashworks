//! MXML data-binding validation: undefined names inside `{expr}` /
//! `@{expr}` bindings.
//!
//! Java map: the `DataBindingExtension` / ASC analysis of generated
//! binding functions with `MxmlLogAdapter` remapping (`modules/compiler/
//! src/java/flex2/compiler/...`). Each binding is checked in reference
//! order; every `Access of undefined property` diagnostic becomes one
//! `path(line): Error:` block with the binding line as excerpt, and the
//! exit code is the `Error:` count. Only undefined-property diagnostics
//! are reported (method-call, import and builder-rule diagnostics belong
//! to sibling passes); syntax-broken bindings report the ASC parser's
//! own diagnostics (`({expr});` probe): the first at the binding line,
//! the cascade at the document end (the EOF fragment), matching the
//! reference's fragment remapping.
mod binding_blocks;
mod chain;
mod event_blank;
mod includes;
mod inner;
mod regions;
mod scrape;
mod super_scope;
mod syntax;
mod text;
mod warnings;

use ash_asc_parser::ast::{PackageItem, Stmt, StmtKind};
use scrape::{Binding, scrape_bindings, scrape_ids, script_bodies};

/// Script bodies of an MXML document (inline bodies plus external
/// `source=` paths), shared with the `[Embed]` script scrape.
pub(crate) use scrape::script_bodies as mxml_script_bodies;
use syntax::binding_syntax;

use super::embed::display_path;
use ash_asc_parser::parser::define_parse::parse_script_body_with_defines;
use ash_prelink::diag::{DiagnosticBlock, join_blocks};
use ash_resolve::{CompileError, Source};
use binding_blocks::binding_code;
use includes::{expand_script_includes, load_external_scripts};
use syntax::BindingSyntax;

/// Validate every binding expression against the document scope (Script
/// bodies, MXML `id`s, framework catalog). Reports one block per
/// undefined name in file order.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "single binding-validation pass (scope build, warnings, chain typing, block assembly)"
)]
pub fn validate_mxml_bindings(
    source: &Source,
    text: &str,
    symbols: &ash_resolve::SymbolTable,
    source_path: Option<&ash_resolve::SourcePath>,
    unit: &mut ash_resolve::CompilationUnit,
    show_binding_warnings: bool,
    strict: bool,
    defines: &[(String, String)],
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
    let syntax: Vec<Vec<BindingSyntax>> = bindings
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
            source,
            &path,
            &lines,
            text,
            &bindings,
            &syntax,
            symbols,
            unit,
            show_binding_warnings,
        );
    };
    script_texts.extend(loaded);
    let mut script_programs = Vec::new();
    for body in &script_texts {
        // Script bodies land in the generated component class, so they
        // parse as class-body fragments (`public var` at top level);
        // the bare-program parse rejects exactly those members and
        // would silence binding validation for typical documents.
        let Ok(program) = parse_script_body_with_defines(body, defines) else {
            return bail_with_warnings(
                source,
                &path,
                &lines,
                text,
                &bindings,
                &syntax,
                symbols,
                unit,
                show_binding_warnings,
            );
        };
        script_programs.push(program);
    }
    let mut scope_statements = host_scope_statements(text, &script_programs);
    // Inherited document-superclass members (instance and static,
    // sibling `.as` or SWC) are in scope for bare binding roots,
    // exactly as in the generated class (`super_scope`); inline
    // regions scope through their root class's chain the same way.
    let cache = ash_resolve::resolve::AbcCache::new();
    let tables = ash_resolve::resolve::AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let inline_component_scopes = inner::inline_component_scopes(
        text,
        &scope_statements,
        defines,
        &bindings,
        source_path,
        &tables,
    );
    scope_statements.extend(super_scope::superclass_scope_statements(
        text,
        &scope_statements,
        &bindings,
        source_path,
        &tables,
    ));
    let mut resolver = ash_asc_semantics::semantics::Resolver::new();
    // Binding undefined-name errors are strict diagnostics
    // (`useStaticSemantics()`): `-strict=false` suppresses them
    // like the plain-AS loads they mirror.
    resolver.set_strict(strict);
    let wrapper_for = inner::collect_wrappers(
        &bindings,
        &scope_statements,
        &inline_component_scopes,
        &syntax,
        &mut resolver,
    );
    let catalog = ash_resolve::resolve::SymbolCatalog::new(symbols);
    let resolution = resolver.finish_with_catalog(Some(&catalog), None);
    // Binding warnings are stashed on the unit context and appended
    // by `generate` after the generated-Script lint pass: the
    // reference prints ASC lint warnings before data-binding
    // warnings (`DataBindingFirstPassEvaluator` runs after the
    // `ImplementationCompiler.analyze*` ASC pass,
    // `ImplementationCompiler.java:296-348`).
    binding_blocks::stash_binding_warnings(
        unit,
        &warnings::binding_warnings(
            &path,
            &lines,
            text,
            &bindings,
            &script_programs,
            symbols,
            show_binding_warnings,
        ),
    );
    // Chain typing over the generated binding code (ASC
    // `FlowAnalyzer` 1119 through-a-reference diagnostics): root
    // static types come from Script var declarations and component
    // `id` classes; `<fx:Binding>` source/destination chains report
    // before attribute bindings, like the warning pass.
    let (vars, imports) = chain::script_vars(&script_programs);
    let id_classes = text::id_classes(text);
    let typing_error = |expr: &str| -> Option<(String, ash_asc_parser::diag::AscCode)> {
        let parsed = chain::parse_chain(expr)?;
        let root_type = chain::root_type_of(&parsed.root, &vars, &imports, &id_classes);
        chain::chain_typing_error(&parsed, root_type.as_deref(), &tables, &cache)
    };
    let mut blocks: Vec<DiagnosticBlock> = Vec::new();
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
    let (body, records) = join_blocks(&blocks);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors,
        records,
    })
}

/// Script statements shared by every binding scope (document scope is
/// one file scope: scripts, id declarations and the wrapper merge into
/// a single program per binding, so names resolve across them).
fn host_scope_statements(
    text: &str,
    script_programs: &[ash_asc_parser::ast::Program],
) -> Vec<Stmt> {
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
        ash_asc_parser::parser::parse(&id_decls).ok()
    };
    let mut scope_statements = Vec::new();
    for program in script_programs {
        scope_statements.extend(inner::declaration_only(&program.statements));
    }
    if let Some(program) = &id_program {
        scope_statements.extend(program.statements.clone());
    }
    // `[HostComponent("…")]` in `<fx:Metadata>` injects the
    // `hostComponent` var into the generated class scope
    // (`HostComponentExtension.parse2`, mirrored for the generated
    // program in `asc_lower::host_scope_program`), so binding roots
    // named `hostComponent` resolve like script-declared members.
    if !declared.iter().any(|d| d == "hostComponent")
        && regions::metadata_declares_host_component(text)
        && let Ok(decl) = ash_asc_parser::parser::parse("var hostComponent:*;")
    {
        scope_statements.extend(decl.statements);
    }
    scope_statements
}

/// Bail-out with textual warnings: bracket-access and fx:Binding
/// warnings fire even when script scope is unknowable (minus the
/// script-typed XML roots), then only syntax blocks are emitted.
#[expect(
    clippy::too_many_arguments,
    reason = "threaded bail context (source, rendered path/lines, text, bindings, syntax, symbols, unit)"
)]
fn bail_with_warnings(
    source: &Source,
    path: &str,
    lines: &[&str],
    text: &str,
    bindings: &[Binding],
    syntax: &[Vec<BindingSyntax>],
    symbols: &ash_resolve::SymbolTable,
    unit: &mut ash_resolve::CompilationUnit,
    show_binding_warnings: bool,
) -> Result<(), CompileError> {
    binding_blocks::stash_binding_warnings(
        unit,
        &warnings::binding_warnings(
            path,
            lines,
            text,
            bindings,
            &[],
            symbols,
            show_binding_warnings,
        ),
    );
    syntax_bail(source, path, lines, syntax)
}

/// Emit only the syntax blocks (the bail-out shape when script scope
/// is unknowable): clean bindings contribute nothing.
fn syntax_bail(
    source: &Source,
    path: &str,
    lines: &[&str],
    syntax: &[Vec<BindingSyntax>],
) -> Result<(), CompileError> {
    let mut blocks = Vec::new();
    for diags in syntax {
        for entry in diags {
            let line = i32::try_from(entry.line).unwrap_or(i32::MAX);
            blocks.push(
                DiagnosticBlock::error_line(path, line, &entry.message, lines)
                    .with_code_id(Some(binding_code(entry.code)))
                    .with_found(entry.found),
            );
        }
    }
    if blocks.is_empty() {
        return Ok(());
    }
    let errors = blocks.len();
    let (body, records) = join_blocks(&blocks);
    Err(CompileError::ReportedDiagnostics {
        source: source.name.clone(),
        body,
        errors,
        records,
    })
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
fn script_declared_names(programs: &[ash_asc_parser::ast::Program]) -> Vec<String> {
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
    match &stmt.kind {
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                out.push(binding.name.to_string());
            }
        }
        StmtKind::Function(func) => {
            if let Some(name) = &func.name {
                out.push(name.to_string());
            }
        }
        StmtKind::Class(class) => out.push(class.name.to_string()),
        StmtKind::Interface(iface) => out.push(iface.name.to_string()),
        _ => {}
    }
}
