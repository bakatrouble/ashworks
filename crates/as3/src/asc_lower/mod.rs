//! ASC lowering onto the `flex-as3` mini AST (extracted from
//! the driver crate's `adapters::asc_lower` in; the
//! shared `generate` tail stays in the driver).

mod collect;
pub mod external_chains;
pub mod tail;

pub use tail::{emit_prepared, finish_generate_with, prepare_finish};
pub mod host_scope;
pub use host_scope::host_scope_program;

use crate::asc_lower::external_chains::augmented_types;
use ash_resolve::Stage;

/// Map a driver [`Stage`] onto the `flex-as3` extension phase.
/// Driver-only stages (`Preprocess`, `Postprocess`, resolve steps) need no
/// extension call and map to `None`.
#[must_use]
pub fn as3_phase(stage: Stage) -> Option<crate::passes::Phase> {
    use crate::passes::Phase as P;
    match stage {
        Stage::Parse1 => Some(P::Parse1),
        Stage::Parse2 => Some(P::Parse2),
        Stage::Analyze1 => Some(P::Analyze1),
        Stage::Analyze2 => Some(P::Analyze2),
        Stage::Analyze3 => Some(P::Analyze3),
        Stage::Analyze4 => Some(P::Analyze4),
        Stage::Generate => Some(P::Generate),
        _ => None,
    }
}

/// Lower an `asc-frontend` program onto the `flex-as3` mini AST so the real
/// extension passes can run over real declarations.
///
/// Covers packages, top-level classes/interfaces, superclasses, implemented
/// interfaces, package imports, and class-level metadata names. Member bodies
/// stay opaque — [`lower_full`] is the real lowering (members, types,
/// metadata, initializers) the `generate` tail runs on.
#[must_use]
pub fn lower_asc_program(program: &ash_asc_parser::ast::Program) -> crate::ast::Program {
    use ash_asc_parser::ast::PackageItem;
    let mut out = crate::ast::Program {
        classes: Vec::new(),
    };
    for pkg in &program.packages {
        let package = pkg.name.unwrap_or_default();
        let imports: Vec<String> = pkg
            .items
            .iter()
            .filter_map(|item| match item {
                PackageItem::Import(import) => Some(import.path.to_string()),
                PackageItem::Stmt(_) => None,
            })
            .collect();
        for item in &pkg.items {
            let PackageItem::Stmt(stmt) = item else {
                continue;
            };
            lower_stmt(stmt, &package, &imports, &mut out);
        }
    }
    for stmt in &program.statements {
        lower_stmt(stmt, "", &[], &mut out);
    }
    out
}

fn lower_stmt(
    stmt: &ash_asc_parser::ast::Stmt,
    package: &str,
    imports: &[String],
    out: &mut crate::ast::Program,
) {
    use ash_asc_parser::ast::StmtKind;
    match &stmt.kind {
        StmtKind::Class(class) => {
            let mut def = crate::ast::ClassDef::new(&class.name);
            def.package = package.to_string();
            def.super_class = class
                .base
                .as_ref()
                .map(ash_asc_parser::ast::TypeRef::qualified);
            def.interfaces = class
                .interfaces
                .iter()
                .map(ash_asc_parser::ast::TypeRef::qualified)
                .collect();
            def.imports = imports.to_vec();
            def.metadata = class
                .attrs
                .words()
                .map(|attr| crate::ast::Metadata::plain(attr.as_str()))
                .collect();
            out.classes.push(def);
        }
        StmtKind::Interface(iface) => {
            let mut def = crate::ast::ClassDef::new(&iface.name);
            def.package = package.to_string();
            def.interfaces = iface
                .bases
                .iter()
                .map(ash_asc_parser::ast::TypeRef::qualified)
                .collect();
            def.imports = imports.to_vec();
            out.classes.push(def);
        }
        _ => {}
    }
}

/// Real lowering for the `generate` tail: every member with its type,
/// modifiers, re-collected metadata and initializer (the parser drops
/// `[...]` blocks, so the source text goes along for the rescrape).
/// See `flex-as3::lowering::lower_typed`.
#[must_use]
pub fn lower_full(
    program: &ash_asc_parser::ast::Program,
    source_text: &str,
) -> crate::ast::Program {
    crate::lowering::lower_typed(program, source_text)
}

/// Mirror mini-program rewrites onto a cloned real tree so generated
/// method bodies reach the ABC emitter. `program` is the parsed unit,
/// `mini` the post-pass lowered program, `plans` the finished extension
/// state. Pure tree surgery: untouched members keep their exact nodes.
pub fn rewrite_program(
    program: &mut ash_asc_parser::ast::Program,
    mini: &crate::ast::Program,
    plans: &crate::rewrite::Plans<'_>,
) -> Result<(), String> {
    crate::rewrite::apply(program, mini, plans).map_err(|e| e.to_string())
}

/// Run the eight real `flex-as3` extension passes for one phase over a
/// lowered program. `Level::Error` diagnostics become the returned `Err`.
pub fn run_as3_extensions(
    phase: crate::passes::Phase,
    program: &mut crate::ast::Program,
) -> Result<(), String> {
    use crate::passes::Extension;
    let mut signature = crate::signature::SignatureExtension::default();
    let mut embed = crate::embed::EmbedExtension::new();
    let mut style = crate::style::StyleExtension::new();
    let mut host = crate::host_component::HostComponentExtension::default();
    let mut skin_part = crate::skin_part::SkinPartExtension::new();
    let mut bindable = crate::binding::BindableExtension::new();
    let mut databinding = crate::databinding::DataBindingExtension::new();
    let mut managed = crate::managed::ManagedExtension::new();
    let mut refs: [&mut dyn Extension; 8] = [
        &mut signature,
        &mut embed,
        &mut style,
        &mut host,
        &mut skin_part,
        &mut bindable,
        &mut databinding,
        &mut managed,
    ];
    let types = augmented_types(program);
    let diags = crate::passes::run_phase(&mut refs, phase, program, &types);
    let errors: Vec<String> = diags
        .iter()
        .filter(|diag| diag.level == crate::passes::Level::Error)
        .map(|diag| diag.msg.clone())
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
