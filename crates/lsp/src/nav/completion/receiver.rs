//! Receiver resolution for member completion: which type's
//! members a `recv.` position lists (open-document or SWC).

use ash_asc_parser::ast::Program;
use ash_asc_semantics::semantics::{BindingKind, Resolver};

use crate::documents::Document;

use super::Mode;
use super::Receiver;
use super::types::{TypeCand, find_by_name, qualified_package, short_name};

/// Where a receiver's members come from: an open-document type
/// or a configured SWC type (dotted name).
pub(super) enum Target {
    Open(usize),
    Swc(String),
}

/// The receiver's listing target: `(target, mode)`. Open
/// document types win; a type the index knows only from a
/// configured SWC resolves to [`Target::Swc`] (typed receivers
/// via their declared type, class names via imports or their
/// written name, imported names via the import path).
pub(super) fn resolve_receiver(
    receiver: Receiver,
    resolver: &Resolver,
    doc: &Document,
    swc: &crate::swc::SwcIndex,
    types: &[TypeCand<'_>],
    cursor_program: &Program,
    enclosing: Option<usize>,
) -> Option<(Target, Mode)> {
    match receiver {
        Receiver::This => enclosing.map(|index| (Target::Open(index), Mode::Instance)),
        Receiver::Segment(offset) => {
            let hit = resolver.symbol_at(&doc.path, offset)?;
            let cursor_package = cursor_program
                .packages
                .first()
                .and_then(|package| package.name.as_deref());
            match &hit.kind {
                BindingKind::Class | BindingKind::Interface => {
                    let mode = if matches!(hit.kind, BindingKind::Interface) {
                        Mode::Instance
                    } else {
                        Mode::Static
                    };
                    let open = types
                        .iter()
                        .position(|cand| {
                            cand.doc.path == hit.file
                                && cand.name() == hit.name
                                && cand.name_span() == Some(hit.span)
                        })
                        .or_else(|| find_by_name(types, &hit.name, None, cursor_package));
                    match open {
                        Some(index) => Some((Target::Open(index), mode)),
                        None => swc_target(&hit.name, cursor_program, swc)
                            .map(|d| (Target::Swc(d), mode)),
                    }
                }
                BindingKind::Var | BindingKind::Const | BindingKind::Param => {
                    let declared = hit.declared_type.as_deref()?;
                    if declared == "*" || declared == "void" {
                        return None;
                    }
                    match find_by_name(
                        types,
                        short_name(declared),
                        qualified_package(declared),
                        cursor_package,
                    ) {
                        Some(index) => Some((Target::Open(index), Mode::Instance)),
                        None => swc_target(declared, cursor_program, swc)
                            .map(|d| (Target::Swc(d), Mode::Instance)),
                    }
                }
                BindingKind::Import { path, .. } => {
                    let dotted = path.replace(':', ".");
                    swc.has_type(&dotted)
                        .then_some((Target::Swc(dotted), Mode::Static))
                }
                _ => None,
            }
        }
    }
}

/// First SWC-known dotted candidate for a written type name.
fn swc_target(
    written: &str,
    cursor_program: &Program,
    swc: &crate::swc::SwcIndex,
) -> Option<String> {
    crate::swc::type_candidates(written, cursor_program)
        .into_iter()
        .find(|dotted| swc.has_type(dotted))
}
