//! Resolution phase for one filespec: registration/sort rows
//! (`registration`), the open-world `Resolver` over imports +
//! includes + main, main-phase base-family rows and
//! constant-evaluator rows (`alone`), with the reference's
//! phase gating (`Compiler.java:213-320`,
//! `FlowAnalyzer.java:4462-4467,2793-2888`).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::Program;
use asc_frontend::diag::AscCode;
use asc_frontend::semantics::{Resolver, Severity};

use crate::alone::{self, Group, SiteRef};
use crate::compile::{Imported, Included};
use crate::flags::Flags;
use crate::names;
use crate::registration::{self, DefSite};
use crate::report::{DiagRow, asc_code_number, is_lint_warning, message_code};

/// Converted error rows plus lint rows for the coach report.
pub struct ResolveOutcome {
    pub error_rows: Vec<DiagRow>,
    pub lint_rows: Vec<(AscCode, DiagRow)>,
}

/// Build the site pool and per-group references: one group per
/// imported program (in `-import` order), then the merged
/// main+includes group (includes spliced first, per
/// `Compiler.java:165-183`). Returns `(pool, groups)` and the
/// per-group import-name sets (kept alive by the caller).
fn build_pool<'a>(
    display: &'a str,
    text: &'a str,
    imported: &'a [Imported],
    included: &'a [Included],
    main_program: &'a Program,
    import_sets: &'a [HashSet<String>],
    merged_import_sets: &'a [HashSet<String>],
) -> (Vec<DefSite>, Vec<Group<'a>>) {
    let mut pool: Vec<DefSite> = Vec::new();
    let mut groups: Vec<Group<'a>> = Vec::new();
    for (i, imp) in imported.iter().enumerate() {
        let Some(program) = &imp.program else {
            groups.push(Group {
                start: pool.len(),
                refs: Vec::new(),
            });
            continue;
        };
        let start = pool.len();
        let sites = registration::sites_of(program);
        let refs: Vec<SiteRef<'a>> = sites
            .iter()
            .enumerate()
            .map(|(j, _)| SiteRef {
                pool_idx: start + j,
                file: &imp.display,
                text: &imp.text,
                imports: &import_sets[i],
            })
            .collect();
        pool.extend(sites);
        groups.push(Group { start, refs });
    }
    let start = pool.len();
    let mut refs: Vec<SiteRef<'a>> = Vec::new();
    for (i, (spec, inc_text, program)) in included.iter().enumerate() {
        let Some(program) = program else { continue };
        let sites = registration::sites_of(program);
        let base = pool.len();
        refs.extend(sites.iter().enumerate().map(|(j, _)| SiteRef {
            pool_idx: base + j,
            file: spec.as_str(),
            text: inc_text.as_str(),
            imports: &merged_import_sets[i],
        }));
        pool.extend(sites);
    }
    let main_sites = registration::sites_of(main_program);
    let base = pool.len();
    refs.extend(main_sites.iter().enumerate().map(|(j, _)| SiteRef {
        pool_idx: base + j,
        file: display,
        text,
        imports: &merged_import_sets[included.len()],
    }));
    pool.extend(main_sites);
    groups.push(Group { start, refs });
    (pool, groups)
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
    let mut texts: HashMap<String, String> = HashMap::new();
    texts.insert(display.to_string(), text.to_string());
    for imp in imported {
        texts.insert(imp.display.clone(), imp.text.clone());
    }
    for (spec, inc_text, _) in included {
        texts.insert(spec.clone(), inc_text.clone());
    }

    let import_sets: Vec<HashSet<String>> = imported
        .iter()
        .map(|imp| {
            imp.program
                .as_ref()
                .map_or_else(HashSet::new, alone::import_names)
        })
        .collect();
    let mut merged_import_sets: Vec<HashSet<String>> = included
        .iter()
        .map(|(_, _, program)| {
            program
                .as_ref()
                .map_or_else(HashSet::new, alone::import_names)
        })
        .collect();
    merged_import_sets.push(alone::import_names(main_program));

    let (pool, groups) = build_pool(
        display,
        text,
        imported,
        included,
        main_program,
        &import_sets,
        &merged_import_sets,
    );

    // Registration + sort phases (`#1018`/`#1129`/`#1113`): any
    // row aborts the compile before the main phase (a duplicate
    // class skips the sort; a sort leftover skips class
    // evaluation), matching `found_circular_or_duplicate_*`.
    let mut rs_rows: Vec<DiagRow> = Vec::new();
    for (i, imp) in imported.iter().enumerate() {
        if imp.program.is_none() {
            continue;
        }
        let group = &groups[i];
        let slice = &pool[group.start..group.start + group.refs.len()];
        rs_rows.extend(registration::registration_rows(
            slice,
            &imp.display,
            &imp.text,
        ));
    }
    if let Some(merged) = groups.last() {
        let merged_slice = &pool[merged.start..merged.start + merged.refs.len()];
        rs_rows.extend(registration::registration_rows(merged_slice, display, text));
    }
    if !rs_rows.is_empty() {
        return ResolveOutcome {
            error_rows: rs_rows,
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

    let classified = classify(&resolution.diagnostics, flags, &texts);

    // Main phase: base-family rows in topological order. The
    // resolver's own unresolved-base rows are consumed here
    // (the asc-alone synthesizer owns their shape/anchoring).
    let mut error_rows = alone::base_family_rows(&pool, &groups);
    if error_rows.is_empty() {
        error_rows.extend(ce_rows(
            display,
            text,
            flags,
            imported,
            included,
            main_program,
            classified.namespaces,
        ));
    }
    error_rows.extend(classified.errors);
    ResolveOutcome {
        error_rows,
        lint_rows: classified.lint,
    }
}

/// Constant-evaluator phase rows, gated on a clean main phase:
/// namespace rows, unknown types, strict Vector.
#[allow(
    clippy::too_many_arguments,
    reason = "one filespec's sources and texts travel together"
)]
fn ce_rows(
    display: &str,
    text: &str,
    flags: &Flags,
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
    namespaces: Vec<DiagRow>,
) -> Vec<DiagRow> {
    let all_programs: Vec<&Program> = imported
        .iter()
        .filter_map(|i| i.program.as_ref())
        .chain(included.iter().filter_map(|(_, _, p)| p.as_ref()))
        .chain(std::iter::once(main_program))
        .collect();
    let mut rows = alone::namespace_rows(display, text, flags, &all_programs);
    rows.extend(namespaces);
    let defined = names::defined_type_names(&all_programs);
    rows.extend(alone::type_rows(
        display,
        text,
        imported,
        included,
        main_program,
        &defined,
    ));
    if let Some(row) = alone::strict_vector_row(display, text, flags) {
        rows.push(row);
    }
    rows
}

/// Resolver diagnostics split by emitting phase.
struct Classified {
    /// Non-base, non-namespace errors (main-phase body rows).
    errors: Vec<DiagRow>,
    /// `use namespace` unknown-namespace rows (CE phase, `#1004`).
    namespaces: Vec<DiagRow>,
    lint: Vec<(AscCode, DiagRow)>,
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

/// Sanity `arg1` for name-carrying resolver codes: the reference
/// passes the offending name (`Context.error` arg1) for these.
fn name_arg(code: AscCode, message: &str) -> String {
    let clean = strip_trailer(message);
    let extract = |prefix: &str| -> String {
        clean
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix('.'))
            .unwrap_or_default()
            .to_string()
    };
    match code {
        AscCode::UndefinedMethod => extract("Call to a possibly undefined method "),
        AscCode::UnfoundProperty | AscCode::StrictUndefinedProperty => {
            extract("Access of undefined property ")
        }
        AscCode::DuplicateClassDefinition => extract("Duplicate class definition: "),
        AscCode::DuplicateInterfaceDefinition => extract("Duplicate interface definition: "),
        _ => String::new(),
    }
}

fn convert_error(
    diag: &asc_frontend::semantics::Diagnostic,
    texts: &HashMap<String, String>,
) -> DiagRow {
    let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
    let source = crate::compile::source_line(diag_text(texts, &diag.path), diag.span.line);
    DiagRow::new(
        code,
        strip_trailer(&diag.message),
        &diag.path,
        diag.span,
        &source,
    )
    .with_arg1(&name_arg(diag.code, &diag.message))
}

/// Split resolver diagnostics into renderable errors and coach
/// lint warnings. Unresolved-base rows are dropped (synthesized
/// by `alone::base_family_rows`); unknown-namespace rows go to
/// the CE namespace bucket; non-strict undefined-name errors are
/// dynamic and dropped.
fn classify(
    diagnostics: &[asc_frontend::semantics::Diagnostic],
    flags: &Flags,
    texts: &HashMap<String, String>,
) -> Classified {
    let mut error_rows: Vec<DiagRow> = Vec::new();
    let mut namespace_rows: Vec<DiagRow> = Vec::new();
    let mut lint_rows: Vec<(AscCode, DiagRow)> = Vec::new();
    for diag in diagnostics {
        if strip_backtick(&diag.message, "unresolved base/interface `").is_some() {
            continue;
        }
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
            let row = convert_error(diag, texts);
            if row.code == Some(1004) {
                namespace_rows.push(row);
            } else {
                error_rows.push(row);
            }
        } else if flags.lint_mode && is_lint_warning(diag.code, diag.severity) {
            let code = asc_code_number(diag.code).or_else(|| message_code(&diag.message));
            lint_rows.push((
                diag.code,
                DiagRow::new(
                    code,
                    strip_trailer(&diag.message),
                    &diag.path,
                    diag.span,
                    &crate::compile::source_line(diag_text(texts, &diag.path), diag.span.line),
                ),
            ));
        }
        // Open-world unresolved-type warnings stay silent here;
        // annotation types are checked against the asc-alone
        // definition set in the CE phase (casts/`new` dynamic).
    }

    Classified {
        errors: error_rows,
        namespaces: namespace_rows,
        lint: lint_rows,
    }
}
