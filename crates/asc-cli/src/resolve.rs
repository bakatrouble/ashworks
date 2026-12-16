//! Resolution phase for one filespec: open-world `Resolver` over
//! imports + includes + main, diagnostic conversion, and the
//! asc-alone checks (strict Vector, AS3 dialect namespace,
//! `-use` namespaces, undefined annotation types, implicit
//! `Object` bases).

use std::collections::HashMap;

use asc_frontend::ast::Program;
use asc_frontend::diag::AscCode;
use asc_frontend::lexer::Span;
use asc_frontend::semantics::{Resolver, Severity};

use crate::compile::{Imported, Included, first_line, source_line};
use crate::flags::Flags;
use crate::names;
use crate::report::{DiagRow, asc_code_number, is_lint_warning, message_code};

/// Converted error rows plus lint rows for the coach report.
pub struct ResolveOutcome {
    pub error_rows: Vec<DiagRow>,
    pub lint_rows: Vec<(AscCode, DiagRow)>,
}

/// Resolve imports + includes + main and classify diagnostics
/// into renderable errors and (lint-mode) coach warnings.
#[must_use]
#[allow(
    clippy::too_many_arguments,
    reason = "one filespec's sources and texts travel together"
)]
pub fn resolve_all(
    display: &str,
    text: &str,
    flags: &Flags,
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
) -> ResolveOutcome {
    // Resolve over imports + includes + main (open world, asc-alone).
    let mut texts: HashMap<String, String> = HashMap::new();
    texts.insert(display.to_string(), text.to_string());
    for imp in imported {
        texts.insert(imp.display.clone(), imp.text.clone());
    }
    for (spec, inc_text, _) in included {
        texts.insert(spec.clone(), inc_text.clone());
    }
    // Circular type references (#1113) abort the reference
    // compile: `sortClasses` reports every class the topological
    // sort leaves behind and later phases are gated on a zero
    // error count (`FlowAnalyzer.java:2860-2882`,
    // `Compiler.java:213-320`), so no other diagnostics follow.
    // Detection is per program, matching the reference's
    // per-`ProgramNode` class lists (imported programs are
    // evaluated separately, `Compiler.java:91-129,181-201`).
    let circular = circular_rows(display, text, imported, included, main_program);
    if !circular.is_empty() {
        return ResolveOutcome {
            error_rows: circular,
            lint_rows: Vec::new(),
        };
    }
    let mut resolver = Resolver::new();
    resolver.set_strict(flags.use_static_semantics);
    resolver.set_config_defines(&flags.defines());
    for imp in imported {
        if let Some(program) = &imp.program {
            resolver.add_source(&imp.display, program);
        }
    }
    for (spec, _, program) in included {
        if let Some(program) = program {
            resolver.add_source(spec, program);
        }
    }
    resolver.add_source(display, main_program);
    let resolution = resolver.finish();

    let mut error_rows = asc_alone_rows(display, text, flags, imported, included, main_program);
    let (classify_errors, lint_rows) = classify(&resolution.diagnostics, flags, &texts);
    error_rows.extend(classify_errors);
    ResolveOutcome {
        error_rows,
        lint_rows,
    }
}

/// #1113 rows for every circular definition site, in program
/// order (imports, includes, main) — the order the reference
/// evaluates imported programs before the main program.
fn circular_rows(
    display: &str,
    text: &str,
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
) -> Vec<DiagRow> {
    let mut rows = Vec::new();
    let mut check = |program: &Program, file: &str, file_text: &str| {
        for site in crate::cycle::circular_sites(program) {
            rows.push(DiagRow::new(
                Some(1113),
                format!("Circular type reference was detected in {}.", site.name),
                file,
                site.span,
                &source_line(file_text, site.span.line),
            ));
        }
    };
    for imp in imported {
        if let Some(program) = &imp.program {
            check(program, &imp.display, &imp.text);
        }
    }
    for (spec, inc_text, program) in included {
        if let Some(program) = program {
            check(program, spec, inc_text);
        }
    }
    check(main_program, display, text);
    rows
}

fn diag_text<'a>(texts: &'a HashMap<String, String>, path: &str) -> &'a str {
    texts.get(path).map_or("", String::as_str)
}

fn strip_backtick(message: &str, prefix: &str) -> Option<String> {
    let rest = message.strip_prefix(prefix)?;
    let name = rest.strip_suffix('`')?;
    Some(name.to_string())
}

/// Drop the flex-driver ` [at L:C]` trailer the resolver appends
/// to some messages (the asc handler prints position lines
/// separately; Java messages carry no trailer).
fn strip_trailer(message: &str) -> String {
    if let Some(at) = message.rfind(" [at ")
        && message.ends_with(']')
    {
        return message[..at].to_string();
    }
    message.to_string()
}

fn convert_error(
    diag: &asc_frontend::semantics::Diagnostic,
    texts: &HashMap<String, String>,
) -> DiagRow {
    if let Some(name) = strip_backtick(&diag.message, "unresolved base/interface `") {
        return DiagRow::new(
            Some(1017),
            format!("The definition of base class {name} was not found."),
            &diag.path,
            diag.span,
            &source_line(diag_text(texts, &diag.path), diag.span.line),
        );
    }
    let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
    DiagRow::new(
        code,
        strip_trailer(&diag.message),
        &diag.path,
        diag.span,
        &source_line(diag_text(texts, &diag.path), diag.span.line),
    )
}

/// Split resolver diagnostics into renderable errors and coach
/// lint warnings (non-strict undefined-name errors are dynamic
/// and dropped; open-world type warnings stay silent here).
fn classify(
    diagnostics: &[asc_frontend::semantics::Diagnostic],
    flags: &Flags,
    texts: &HashMap<String, String>,
) -> (Vec<DiagRow>, Vec<(AscCode, DiagRow)>) {
    let mut error_rows: Vec<DiagRow> = Vec::new();
    let mut lint_rows: Vec<(AscCode, DiagRow)> = Vec::new();
    for diag in diagnostics {
        if diag.severity == Severity::Error {
            if !flags.use_static_semantics
                && matches!(
                    diag.code,
                    AscCode::UnfoundProperty
                        | AscCode::UndefinedMethod
                        | AscCode::StrictUndefinedProperty
                        | AscCode::InaccessibleMethodReference
                )
            {
                continue; // dynamic in the reference's non-strict mode
            }
            error_rows.push(convert_error(diag, texts));
        } else if flags.lint_mode && is_lint_warning(diag.code, diag.severity) {
            let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
            lint_rows.push((
                diag.code,
                DiagRow::new(
                    code,
                    strip_trailer(&diag.message),
                    &diag.path,
                    diag.span,
                    &source_line(diag_text(texts, &diag.path), diag.span.line),
                ),
            ));
        }
        // Open-world unresolved-type warnings stay silent here;
        // annotation types are checked against the asc-alone
        // definition set below (casts/`new` stay dynamic).
    }

    (error_rows, lint_rows)
}

/// Asc-alone checks: AS3-dialect namespace, strict Vector,
/// undefined annotation types, `-use` namespaces, implicit
/// `Object` bases.
#[allow(
    clippy::too_many_lines,
    reason = "asc-alone checks run in reference phase order"
)]
fn asc_alone_rows(
    display: &str,
    text: &str,
    flags: &Flags,
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
) -> Vec<DiagRow> {
    let mut error_rows: Vec<DiagRow> = Vec::new();
    // AS3 dialect (`-AS3`/`-10`): the `__AS3__` namespace must be
    // declared by some source, else the reference fails #1004.
    let all_programs: Vec<&Program> = imported
        .iter()
        .filter_map(|i| i.program.as_ref())
        .chain(included.iter().filter_map(|(_, _, p)| p.as_ref()))
        .chain(std::iter::once(main_program))
        .collect();
    if flags.dialect == 10 && !names::namespace_declared(&all_programs, "__AS3__") {
        error_rows.insert(
            0,
            DiagRow::new(
                Some(1004),
                "Namespace was not found or is not a compile-time constant.".to_string(),
                display,
                Span {
                    offset: 0,
                    len: 0,
                    line: 1,
                    column: 1,
                },
                &first_line(text),
            ),
        );
    }
    // `-use` namespaces must be declared somewhere in the compile.
    // Strict mode first reports the auto-imported Vector definition
    // (`__AS3__.vec.Vector`, absent without playerglobal).
    if flags.use_static_semantics {
        error_rows.insert(
            0,
            DiagRow::new(
                Some(1172),
                "Definition __AS3__.vec:Vector could not be found.".to_string(),
                display,
                Span {
                    offset: 0,
                    len: 0,
                    line: 1,
                    column: 1,
                },
                &first_line(text),
            ),
        );
    }
    // Undefined annotation types (`#1046`, asc-alone type table).
    {
        let defined = names::defined_type_names(&all_programs);
        let mut check_types = |prog: &Program, file: &str, file_text: &str| {
            for (name, span) in names::undefined_annotation_types(prog, &defined) {
                error_rows.push(DiagRow::new(
                    Some(1046),
                    format!("Type was not found or was not a compile-time constant: {name}."),
                    file,
                    span,
                    &source_line(file_text, span.line),
                ));
            }
        };
        for imp in imported {
            if let Some(program) = &imp.program {
                check_types(program, &imp.display, &imp.text);
            }
        }
        for (spec, inc_text, program) in included {
            if let Some(program) = program {
                check_types(program, spec, inc_text);
            }
        }
        check_types(main_program, display, text);
    }
    for ns in &flags.use_namespaces {
        if !names::namespace_declared(&all_programs, ns) {
            error_rows.push(DiagRow::new(
                Some(1004),
                "Namespace was not found or is not a compile-time constant.".to_string(),
                display,
                Span {
                    offset: 0,
                    len: 0,
                    line: 1,
                    column: 1,
                },
                &first_line(text),
            ));
        }
    }
    // Implicit Object bases (asc-alone: no playerglobal Object).
    let defined = names::defined_type_names(&all_programs);
    if !defined.contains("Object") {
        let mut check = |prog: &Program, file: &str, file_text: &str| {
            for _ in 0..names::implicit_base_count(prog) {
                error_rows.push(DiagRow::new(
                    Some(1017),
                    "The definition of base class Object was not found.".to_string(),
                    file,
                    Span {
                        offset: 0,
                        len: 0,
                        line: 1,
                        column: 1,
                    },
                    &first_line(file_text),
                ));
            }
        };
        for imp in imported {
            if let Some(program) = &imp.program {
                check(program, &imp.display, &imp.text);
            }
        }
        for (spec, inc_text, program) in included {
            if let Some(program) = program {
                check(program, spec, inc_text);
            }
        }
        check(main_program, display, text);
    }

    error_rows
}
