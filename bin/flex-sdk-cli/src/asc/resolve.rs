//! Resolution phase for one filespec: registration/sort rows
//! (`registration`), the open-world `Resolver` over imports +
//! includes + main, main-phase base-family rows and
//! constant-evaluator rows (`alone`), with the reference's
//! phase gating (`Compiler.java:213-320`,
//! `FlowAnalyzer.java:4462-4467,2793-2888`).

use std::collections::{HashMap, HashSet};

use asc_frontend::ast::Program;
use asc_frontend::diag::AscCode;
use asc_frontend::semantics::Resolver;

use crate::asc::alone::{self, Group, SiteRef};
use crate::asc::classify::classify;
use crate::asc::compile::{Imported, Included};
use crate::asc::flags::Flags;
use crate::asc::names;
use crate::asc::registration::{self, DefSite};
use crate::asc::report::DiagRow;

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
            // `.abc` imports contribute harvested type sites only.
            let start = pool.len();
            let sites: Vec<DefSite> = imp
                .abc
                .as_ref()
                .map_or_else(Vec::new, |abc| abc.sites.clone());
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
            groups.push(Group {
                start,
                refs,
                see_pool: false,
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
        groups.push(Group {
            start,
            refs,
            see_pool: false,
        });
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
    groups.push(Group {
        start,
        refs,
        see_pool: true,
    });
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

    let mut classified = classify(&resolution.diagnostics, flags, &texts);
    drop_abc_name_rows(&mut classified, imported);

    // Main phase: base-family rows in topological order. The
    // resolver's own unresolved-base rows are consumed here
    // (the asc-alone synthesizer owns their shape/anchoring).
    let mut error_rows = alone::base_family_rows(&pool, &groups);
    if error_rows.is_empty() {
        error_rows.extend(ce_segment_rows(
            display,
            text,
            flags,
            imported,
            included,
            main_program,
            &classified.namespaces,
            classified.calls,
        ));
    }
    error_rows.extend(classified.errors);
    ResolveOutcome {
        error_rows,
        lint_rows: classified.lint,
    }
}

/// Imported `.abc` names register (`AbcParser` programs): the
/// resolver never saw those sources, so drop undefined
/// name/call rows naming a harvested script trait.
fn drop_abc_name_rows(classified: &mut crate::asc::classify::Classified, imported: &[Imported]) {
    let abc_names: HashSet<&str> = imported
        .iter()
        .flat_map(|imp| {
            imp.abc.as_ref().map_or_else(Vec::new, |abc| {
                abc.names.iter().map(String::as_str).collect()
            })
        })
        .collect();
    if abc_names.is_empty() {
        return;
    }
    let keep = |row: &DiagRow| {
        !(matches!(row.code, Some(1120 | 1180)) && abc_names.contains(row.arg1.as_str()))
    };
    classified.errors.retain(keep);
    classified.calls.retain(keep);
}

/// Constant-evaluator phase rows per program segment
/// (imports, includes, main), gated on a clean main phase.
/// Within a segment the reference evaluates signature types,
/// function bodies, binding types, the strict auto-import,
/// then top-level calls (`ConstantEvaluator` program order);
/// the `-AS3`/`-use` namespace rows anchor at the first
/// segment. Undefined calls merge the resolver's own `#1180`
/// rows with synthesized rows for resolver-builtin names.
#[allow(
    clippy::too_many_arguments,
    reason = "one filespec's sources and texts travel together"
)]
fn ce_segment_rows(
    display: &str,
    text: &str,
    flags: &Flags,
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
    namespaces: &[DiagRow],
    resolver_calls: Vec<DiagRow>,
) -> Vec<DiagRow> {
    let mut segments: Vec<(&Program, &str, &str)> = Vec::new();
    for imp in imported {
        if let Some(program) = &imp.program {
            segments.push((program, imp.display.as_str(), imp.text.as_str()));
        }
    }
    for (spec, inc_text, program) in included {
        if let Some(program) = program {
            segments.push((program, spec.as_str(), inc_text.as_str()));
        }
    }
    segments.push((main_program, display, text));

    let all_programs: Vec<&Program> = segments.iter().map(|(p, _, _)| *p).collect();
    let mut defined = names::defined_type_names(&all_programs);
    for imp in imported {
        if let Some(abc) = &imp.abc {
            defined.extend(abc.types.iter().cloned());
        }
    }
    let mut rows: Vec<DiagRow> = Vec::new();
    if let Some((_, first_file, first_text)) = segments.first() {
        rows.extend(alone::namespace_rows(
            first_file,
            first_text,
            flags,
            &all_programs,
        ));
    }

    // Merge resolver + synthesized undefined calls, tagged by
    // in-function provenance (from the synthesized scan).
    let synth: Vec<(DiagRow, bool)> = if flags.use_static_semantics {
        crate::asc::strict_calls::undefined_calls(imported, included, main_program, display, text)
    } else {
        Vec::new()
    };
    let key_of = |row: &DiagRow| (row.file.clone(), row.line, row.col, row.arg1.clone());
    let synth_tags: HashMap<(String, i32, i32, String), bool> =
        synth.iter().map(|(row, tag)| (key_of(row), *tag)).collect();
    let mut calls: Vec<(DiagRow, bool)> = resolver_calls
        .into_iter()
        .map(|row| {
            let tag = synth_tags.get(&key_of(&row)).copied().unwrap_or(false);
            (row, tag)
        })
        .collect();
    for (row, tag) in synth {
        if !calls
            .iter()
            .any(|(existing, _)| key_of(existing) == key_of(&row))
        {
            calls.push((row, tag));
        }
    }

    for (program, file, file_text) in &segments {
        for row in namespaces.iter().filter(|row| row.file == *file) {
            rows.push(row.clone());
        }
        let (sig_rows, binding_rows) = alone::type_rows_for(program, file, file_text, &defined);
        rows.extend(sig_rows);
        let mut fn_calls: Vec<DiagRow> = calls
            .iter()
            .filter(|(row, in_fn)| *in_fn && row.file == *file)
            .map(|(row, _)| row.clone())
            .collect();
        fn_calls.sort_by_key(|row| (row.line, row.col));
        rows.extend(fn_calls);
        rows.extend(binding_rows);
        if let Some(row) = alone::strict_vector_row(file, file_text, flags) {
            rows.push(row);
        }
        let mut top_calls: Vec<DiagRow> = calls
            .iter()
            .filter(|(row, in_fn)| !*in_fn && row.file == *file)
            .map(|(row, _)| row.clone())
            .collect();
        top_calls.sort_by_key(|row| (row.line, row.col));
        rows.extend(top_calls);
    }
    rows
}
