//! Class/interface index facts for the lowering.
//!
//! The resolver's package tables already index every class and
//! interface it collected (direct base, interface bases, dynamic
//! flag, per-member kind/static/type/attribute detail); the
//! emitter historically rebuilt the same index by scanning the
//! AST (`collect_same_file`). These facts publish the resolver's
//! index so the emitter consumes it instead. Ordering matches
//! the emitter's index walk — outside-`package` definitions
//! first (per file), then packaged definitions in source order —
//! and duplicate definitions keep the emitter's first-wins
//! entries downstream.

use ash_asc_parser::NodeId;
use ash_asc_parser::ast::{PackageItem, StmtKind};
use ash_asc_parser::lexer::Span;
use serde::Serialize;
use std::collections::HashSet;

use crate::semantics::Resolver;
use crate::typed::MemberDetail;
use crate::typed::namespaces::NsDefFact;

/// ABC trait shape of one member, mirroring the emitter's
/// `MemberDecl` kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MemberFactKind {
    Slot,
    Const,
    Method,
    Getter,
    Setter,
    /// Nested class/interface member.
    Class,
}

/// One member declaration in a class/interface fact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MemberFact {
    pub name: String,
    pub kind: MemberFactKind,
    pub is_static: bool,
    /// Declared storage type, qualified printed form (vars only;
    /// `None` when unannotated or not a data member).
    pub ty: Option<String>,
    /// Declared return type, qualified printed form (methods and
    /// accessors only).
    pub ret: Option<String>,
    /// Written attribute words in source order (keywords and any
    /// user-namespace qualifier short name).
    pub attr_words: Vec<String>,
}

/// One class/interface definition in the unit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassFact {
    /// Source path passed to `add_source`.
    pub file: String,
    /// Dotted name (`pkg.Class`; bare name in the default package).
    pub dotted: String,
    /// Short (local) name.
    pub short: String,
    /// Defining package uri (`""` for the default package and for
    /// outside-`package` definitions in multi-package files;
    /// single-package files absorb outside definitions into that
    /// package, matching the emitter's script assembly).
    pub package: String,
    /// Printed direct base head (`None` = implicit `Object` base;
    /// always `None` for interfaces).
    pub base: Option<String>,
    /// Printed direct base-interface heads (interfaces only).
    pub iface_bases: Vec<String>,
    pub is_interface: bool,
    /// `dynamic class` flag.
    pub is_dynamic: bool,
    /// Member declarations in source order.
    pub members: Vec<MemberFact>,
    pub span: Span,
    /// Defined outside any `package` block (a program statement);
    /// serialized only when true (additive: the cross-unit census
    /// covers packaged definitions only).
    #[serde(default, skip_serializing_if = "is_false")]
    pub outside_package: bool,
    /// Class-body `namespace` definitions with their resolved
    /// defaults, in member order (additive, the rows of
    /// the emitter's `class_ns_defs` table for this class; empty
    /// for interfaces and namespace-free classes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ns_defs: Vec<NsDefFact>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde skip_serializing_if predicates receive &T"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

fn member_fact(detail: &MemberDetail) -> MemberFact {
    let (kind, ty, ret) = if detail.is_class {
        (MemberFactKind::Class, None, None)
    } else if detail.is_data {
        (
            if detail.is_const {
                MemberFactKind::Const
            } else {
                MemberFactKind::Slot
            },
            detail.value_type.clone(),
            None,
        )
    } else if detail.has_method {
        (MemberFactKind::Method, None, detail.value_type.clone())
    } else if detail.has_get {
        (MemberFactKind::Getter, None, detail.value_type.clone())
    } else {
        (MemberFactKind::Setter, None, detail.value_type.clone())
    };
    MemberFact {
        name: detail.name.clone(),
        kind,
        is_static: detail.is_static,
        ty,
        ret,
        attr_words: detail.attr_words.clone(),
    }
}

impl Resolver {
    /// Class/interface facts for every source added so far, in
    /// per-file emitter-index order (outside-`package` definitions
    /// first). Pure projection of the per-definition collection
    /// records (`ClassNodeRec`).
    #[must_use]
    pub(crate) fn class_facts(&self) -> Vec<ClassFact> {
        // Node identities of top-level definitions, per file: the
        // definition node ids (`ClassDef`/`InterfaceDef` ids, which
        // `ItemInfo.node` carries) of direct package items and of
        // outside-`package` statements. Nested definitions are in
        // neither set and drop out (the emitter index only covers
        // top-level definitions); outside definitions sort first
        // (the emitter indexes them first).
        let mut packaged_nodes: Vec<HashSet<NodeId>> = Vec::new();
        let mut outside_nodes: Vec<HashSet<NodeId>> = Vec::new();
        for prog in &self.programs {
            let mut packaged = HashSet::new();
            let mut outside = HashSet::new();
            let add = |stmt: &ash_asc_parser::ast::Stmt, set: &mut HashSet<NodeId>| match &stmt.kind
            {
                StmtKind::Class(c) => {
                    set.insert(c.id);
                }
                StmtKind::Interface(i) => {
                    set.insert(i.id);
                }
                _ => {}
            };
            for pkg in &prog.packages {
                for item in &pkg.items {
                    if let PackageItem::Stmt(stmt) = item {
                        add(stmt, &mut packaged);
                    }
                }
            }
            for stmt in &prog.statements {
                add(stmt, &mut outside);
            }
            packaged_nodes.push(packaged);
            outside_nodes.push(outside);
        }
        let is_packaged = |file: usize, node: NodeId| {
            packaged_nodes
                .get(file)
                .is_some_and(|nodes| nodes.contains(&node))
        };
        let is_top = |file: usize, node: NodeId| {
            is_packaged(file, node)
                || outside_nodes
                    .get(file)
                    .is_some_and(|nodes| nodes.contains(&node))
        };
        // Class-body namespace defaults per top-level definition
        // (keyed by the same node ids as the records).
        let ns_defs = self.top_level_class_ns_defs();
        // Project the per-definition collection records (which
        // cover outside-`package` definitions and duplicates the
        // package tables skip/overwrite).
        let mut rows: Vec<(usize, bool, ClassFact)> = Vec::new();
        for rec in &self.class_nodes {
            if !is_top(rec.file, rec.node) {
                continue;
            }
            let packaged = is_packaged(rec.file, rec.node);
            let package = if packaged {
                rec.package.clone()
            } else {
                absorbed_unit_package(&self.programs, rec.file)
                    .unwrap_or_else(|| rec.package.clone())
            };
            let dotted = if package.is_empty() {
                rec.name.clone()
            } else {
                format!("{package}.{}", rec.name)
            };
            rows.push((
                rec.file,
                packaged,
                ClassFact {
                    file: self.files[rec.file].clone(),
                    dotted,
                    short: rec.name.clone(),
                    package,
                    base: rec.base.as_ref().map(ash_asc_parser::ast::TypeRef::head),
                    iface_bases: rec
                        .bases
                        .iter()
                        .map(ash_asc_parser::ast::TypeRef::head)
                        .collect(),
                    is_interface: rec.is_interface,
                    is_dynamic: rec.is_dynamic,
                    members: rec.member_details.iter().map(member_fact).collect(),
                    span: rec.span,
                    outside_package: !packaged,
                    ns_defs: ns_defs
                        .get(&(rec.file, rec.node))
                        .cloned()
                        .unwrap_or_default(),
                },
            ));
        }
        rows.sort_by_key(|(file, packaged, fact)| {
            (
                *file,
                *packaged,
                fact.span.offset,
                fact.span.line,
                fact.span.column,
            )
        });
        rows.into_iter().map(|(_, _, fact)| fact).collect()
    }
}

/// Single-package files absorb outside-`package` definitions
/// into that package's script at emission (the reference
/// evaluates every class definition of the program into the
/// single `$init`), so their facts carry the unit package:
/// same-file references then resolve to the emitted trait's
/// namespace instead of the empty package. Multi-package
/// files keep the empty package for outside definitions
/// (they emit into the statements script).
fn absorbed_unit_package(programs: &[ash_asc_parser::ast::Program], file: usize) -> Option<String> {
    let prog = programs.get(file)?;
    (prog.packages.len() == 1).then(|| {
        prog.packages[0]
            .name
            .as_deref()
            .unwrap_or_default()
            .to_string()
    })
}
