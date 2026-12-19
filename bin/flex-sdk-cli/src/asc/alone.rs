//! Asc-alone name checks the open-world `asc-frontend` resolver
//! deliberately does not make, organized by the reference's
//! evaluation phases (`Compiler.java:213-320`):
//!
//! * Main phase (`FlowAnalyzer` class evaluation): the base
//!   family — implicit/explicit `Object` and unresolved bases
//!   (`#1017`), unresolved interfaces (`#1045`), and kind
//!   mismatches (`#1141`/`#1142`) — emitted per definition in
//!   topological order.
//! * Constant-evaluator phase (runs only when the main phase
//!   produced no errors): unknown `-use`/dialect namespaces
//!   (`#1004`), unknown annotation types (`#1046`), and the
//!   strict-mode auto-imported `Vector` (`#1172`).
//!
//! Resolution pools are per program group (each `-import`ed
//! program alone; the main program with its `-in` includes
//! spliced in), plus explicit `import` names, which reach
//! definitions in imported programs (`FlowAnalyzer` imported
//! names). Short names resolve in the same package, else the
//! global (empty) package.

use std::collections::{BTreeSet, HashSet};

use asc_frontend::ast::Program;
use asc_frontend::lexer::Span;

use crate::asc::compile::{first_line, source_line};
use crate::asc::flags::Flags;
use crate::asc::names;
use crate::asc::registration::{BaseRef, DefSite, RefKind, topo_order};
use crate::asc::report::DiagRow;

/// One definition site plus its origin file/text (for spliced
/// includes the origin is the include file) and its origin
/// program's explicit import paths.
pub struct SiteRef<'a> {
    pub pool_idx: usize,
    pub file: &'a str,
    pub text: &'a str,
    pub imports: &'a HashSet<String>,
}

/// One resolution group: a contiguous slice of the site pool
/// (one imported program, or the merged main+includes program).
pub struct Group<'a> {
    pub start: usize,
    pub refs: Vec<SiteRef<'a>>,
    /// `-import`ed programs' packages are available to the main
    /// program (`Main.java` `-import` help): the merged group
    /// falls back to the union pool when its own slice misses.
    pub see_pool: bool,
}

/// Explicit `import` paths of a program (package-level and
/// script-level import statements).
#[must_use]
pub fn import_names(program: &Program) -> HashSet<String> {
    use asc_frontend::ast::{PackageItem, StmtKind};
    let mut out = HashSet::new();
    for stmt in &program.statements {
        if let StmtKind::Import(imp) = &stmt.kind {
            out.insert(imp.path.to_string());
        }
    }
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Import(imp) = item {
                out.insert(imp.path.to_string());
            }
        }
    }
    out
}

/// Short (last dotted segment) name and its span: base errors
/// anchor at the short name (`FlowAnalyzer` baseref positions).
fn short_name_span(written: &str, span: Span) -> (String, Span) {
    match written.rfind('.') {
        Some(dot) => {
            let shift = u32::try_from(dot + 1).unwrap_or(0);
            (
                written[dot + 1..].to_string(),
                Span {
                    offset: span.offset + usize::try_from(shift).unwrap_or(0),
                    len: written.len() - dot - 1,
                    line: span.line,
                    column: span.column + shift,
                },
            )
        }
        None => (written.to_string(), span),
    }
}

/// Scoped resolution inside one group pool slice: dotted names
/// match the qualified name; short names prefer the same
/// package, then the global package.
fn resolve_scoped(sites: &[DefSite], from_package: &str, written: &str) -> Option<usize> {
    if written.contains('.') {
        return sites.iter().position(|s| s.qualified == written);
    }
    sites
        .iter()
        .position(|s| s.name == written && s.package == from_package)
        .or_else(|| {
            sites
                .iter()
                .position(|s| s.name == written && s.package.is_empty())
        })
}

/// Resolve one base reference for `site_ref`: explicit imports
/// first (into the union pool), then the site's own group pool.
fn resolve_ref(
    pool: &[DefSite],
    group: &Group<'_>,
    site: &DefSite,
    site_ref: &SiteRef<'_>,
    written: &str,
) -> Option<usize> {
    let short = written.rsplit('.').next().unwrap_or(written);
    if !written.contains('.') {
        for path in site_ref.imports {
            let last = path.rsplit('.').next().unwrap_or(path);
            if last == short
                && let Some(i) = pool.iter().position(|s| s.qualified == *path)
            {
                return Some(i);
            }
        }
    }
    let group_sites = &pool[group.start..group.start + group.refs.len()];
    if let Some(i) = resolve_scoped(group_sites, &site.package, written) {
        return Some(group.start + i);
    }
    if group.see_pool {
        return resolve_scoped(pool, &site.package, written);
    }
    None
}

fn base_row(
    reference: &BaseRef,
    site_ref: &SiteRef<'_>,
    code: i32,
    message: String,
    arg1: &str,
) -> DiagRow {
    let (short, span) = short_name_span(&reference.written, reference.span);
    let _ = short;
    DiagRow::new(
        Some(code),
        message,
        site_ref.file,
        span,
        &source_line(site_ref.text, span.line),
    )
    .with_arg1(arg1)
}

/// Main-phase base-family rows for every group, in per-group
/// topological definition order.
#[must_use]
pub fn base_family_rows(pool: &[DefSite], groups: &[Group<'_>]) -> Vec<DiagRow> {
    let mut rows = Vec::new();
    for group in groups {
        let group_sites = &pool[group.start..group.start + group.refs.len()];
        for local in topo_order(group_sites) {
            let site = &pool[group.start + local];
            let site_ref = &group.refs[local];
            rows.extend(site_rows(pool, group, site, site_ref));
        }
    }
    rows
}

fn site_rows(
    pool: &[DefSite],
    group: &Group<'_>,
    site: &DefSite,
    site_ref: &SiteRef<'_>,
) -> Vec<DiagRow> {
    let mut rows = Vec::new();
    // Implicit `Object` base (baseless class or any interface):
    // unresolved unless some definition in scope is `Object`.
    if site.synthetic_object && resolve_ref(pool, group, site, site_ref, "Object").is_none() {
        rows.push(
            DiagRow::new(
                Some(1017),
                "The definition of base class Object was not found.".to_string(),
                site_ref.file,
                Span {
                    offset: 0,
                    len: 0,
                    line: 1,
                    column: 1,
                },
                &first_line(site_ref.text),
            )
            .with_arg1("Object"),
        );
    }
    for reference in &site.refs {
        let (short, _) = short_name_span(&reference.written, reference.span);
        let resolved = resolve_ref(pool, group, site, site_ref, &reference.written);
        match (reference.kind, resolved) {
            (RefKind::Base, None) => rows.push(base_row(
                reference,
                site_ref,
                1017,
                format!("The definition of base class {short} was not found."),
                &short,
            )),
            (RefKind::Base, Some(i)) if pool[i].is_interface => rows.push(base_row(
                reference,
                site_ref,
                1141,
                "A class can only extend another class, not an interface.".to_string(),
                "",
            )),
            (RefKind::InterfaceRef, None) => rows.push(base_row(
                reference,
                site_ref,
                1045,
                format!("Interface {short} was not found."),
                &short,
            )),
            (RefKind::InterfaceRef, Some(i)) if !pool[i].is_interface => rows.push(base_row(
                reference,
                site_ref,
                1142,
                format!("An interface can only extend other interfaces, but {short} is a class."),
                &short,
            )),
            _ => {}
        }
    }
    rows
}

/// Constant-evaluator phase namespace rows: the `-AS3` dialect's
/// `__AS3__` namespace and unknown `-use` namespaces (`#1004` at
/// the program position).
#[must_use]
pub fn namespace_rows(
    display: &str,
    text: &str,
    flags: &Flags,
    all_programs: &[&Program],
) -> Vec<DiagRow> {
    let mut rows = Vec::new();
    let at_start = |rows: &mut Vec<DiagRow>| {
        rows.push(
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
            )
            .with_arg1(""),
        );
    };
    if flags.dialect == 10 && !names::namespace_declared(all_programs, "__AS3__") {
        at_start(&mut rows);
    }
    for ns in &flags.use_namespaces {
        if !names::namespace_declared(all_programs, ns) {
            at_start(&mut rows);
        }
    }
    rows
}

/// Constant-evaluator phase unknown-type rows (`#1046`) for one
/// program segment, split into signature types (parameters and
/// return types, evaluated before function bodies) and binding
/// types (var/const/catch). Casts/`new` stay dynamic.
#[must_use]
pub fn type_rows_for(
    program: &Program,
    file: &str,
    text: &str,
    defined: &BTreeSet<String>,
) -> (Vec<DiagRow>, Vec<DiagRow>) {
    let make = |found: Vec<(String, asc_frontend::lexer::Span)>| -> Vec<DiagRow> {
        found
            .into_iter()
            .map(|(name, span)| {
                DiagRow::new(
                    Some(1046),
                    format!("Type was not found or was not a compile-time constant: {name}."),
                    file,
                    span,
                    &source_line(text, span.line),
                )
                .with_arg1(&name)
            })
            .collect()
    };
    (
        make(names::undefined_sig_types(program, defined)),
        make(names::undefined_binding_types(program, defined)),
    )
}

/// Strict-mode auto-imported `Vector` definition row (`#1172`,
/// `ConstantEvaluator` import processing).
#[must_use]
pub fn strict_vector_row(display: &str, text: &str, flags: &Flags) -> Option<DiagRow> {
    if !flags.use_static_semantics {
        return None;
    }
    Some(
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
        )
        .with_arg1("__AS3__.vec:Vector"),
    )
}
