//! Cross-unit class census: what the driver knows about classes defined
//! in *other* units of the same compilation (the reference joint compile
//! resolves every file against every other file's declarations). The
//! driver fills [`ClassCensus`] rows at parse time and hands the emitter
//! an [`ExternalClasses`] table so dynamic-receiver checks (`d.extra` on
//! a `dynamic` class from another file) resolve exactly like same-file
//! ones.

use super::namespaces::qualify_pkg;
use asc_parser::ast as A;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One class/interface defined by a unit: dotted name, `dynamic` flag,
/// printed direct base (raw text, mirroring the same-file base index),
/// and declared member names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassCensus {
    pub dotted: String,
    pub dynamic: bool,
    pub base: Option<String>,
    pub members: HashSet<String>,
    /// Whether the row names an interface (member accesses on
    /// interface-typed receivers resolve in the declaring interface's
    /// namespace).
    pub interface: bool,
    /// Printed direct base interfaces (interfaces only; raw text,
    /// resolved against the same-compilation index at query time).
    pub iface_bases: Vec<String>,
}

/// Census every package-level class/interface of a program (mirrors
/// [`super::refs::defined_classes`] coverage).
#[must_use]
pub fn class_census(prog: &A::Program) -> Vec<ClassCensus> {
    let mut out = Vec::new();
    for pkg in &prog.packages {
        let uri = pkg.name.unwrap_or_default();
        for item in &pkg.items {
            if let A::PackageItem::Stmt(s) = item {
                match &s.kind {
                    A::StmtKind::Class(c) => out.push(ClassCensus {
                        dotted: qualify_pkg(&uri, &c.name),
                        dynamic: c.attrs.has_modifier(A::Modifiers::DYNAMIC),
                        base: c.base.as_ref().map(A::TypeRef::head),
                        members: member_names(&c.members),
                        interface: false,
                        iface_bases: Vec::new(),
                    }),
                    A::StmtKind::Interface(i) => out.push(ClassCensus {
                        dotted: qualify_pkg(&uri, &i.name),
                        dynamic: false,
                        base: None,
                        members: i
                            .members
                            .iter()
                            .filter_map(|m| match m {
                                A::InterfaceMember::Method { name, .. } => {
                                    name.map(|n| n.to_string())
                                }
                                A::InterfaceMember::Init(_) => None,
                            })
                            .collect(),
                        interface: true,
                        iface_bases: i.bases.iter().map(A::TypeRef::head).collect(),
                    }),
                    _ => {}
                }
            }
        }
    }
    out
}

fn member_names(members: &[A::Stmt]) -> HashSet<String> {
    let mut out = HashSet::new();
    for m in members {
        match &m.kind {
            A::StmtKind::Function(f) => {
                if let Some(name) = &f.name {
                    out.insert(name.to_string());
                }
            }
            A::StmtKind::Var(v) => {
                for b in &v.bindings {
                    out.insert(b.name.to_string());
                }
            }
            A::StmtKind::Class(k) => {
                out.insert(k.name.to_string());
            }
            A::StmtKind::Interface(k) => {
                out.insert(k.name.to_string());
            }
            _ => {}
        }
    }
    out
}

/// Driver-supplied view of same-compilation classes from other units,
/// consulted when a member access's receiver type names a class this
/// unit does not define.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalClasses {
    /// Dotted names of `dynamic` classes.
    pub dynamic: HashSet<String>,
    /// Dotted name → declared member names.
    pub members: HashMap<String, HashSet<String>>,
    /// Dotted name → printed direct base (`None` = implicit `Object`).
    pub bases: HashMap<String, Option<String>>,
    /// Dotted names of interfaces defined by other units.
    pub interfaces: HashSet<String>,
    /// Interface dotted name → printed direct base interfaces (raw
    /// text, resolved against the same-compilation index at query
    /// time).
    pub iface_bases: HashMap<String, Vec<String>>,
}

impl ExternalClasses {
    /// Merge census rows from every unit of the compilation.
    #[must_use]
    pub fn from_censuses(rows: impl IntoIterator<Item = ClassCensus>) -> Self {
        let mut out = Self::default();
        for row in rows {
            if row.dynamic {
                out.dynamic.insert(row.dotted.clone());
            }
            out.members
                .entry(row.dotted.clone())
                .or_default()
                .extend(row.members);
            if row.interface {
                out.interfaces.insert(row.dotted.clone());
                out.iface_bases
                    .entry(row.dotted.clone())
                    .or_default()
                    .extend(row.iface_bases);
            }
            out.bases.entry(row.dotted).or_insert(row.base);
        }
        out
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dynamic.is_empty()
            && self.members.is_empty()
            && self.bases.is_empty()
            && self.interfaces.is_empty()
            && self.iface_bases.is_empty()
    }
}

impl super::Emitter<'_> {
    /// Supply the cross-unit class table (see [`ExternalClasses`]): the
    /// driver fills it from every unit's parse-time census before
    /// `generate`, mirroring the reference joint compile.
    pub fn set_external_classes(&mut self, ext: std::sync::Arc<ExternalClasses>) {
        self.ext_classes = ext;
    }
}
