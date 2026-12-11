//! Nominal type lattice + assignability for the ASC strict check.
//!
//! Mirrors the strict-coupling slice of `macromedia.asc.semantics.FlowAnalyzer`
//! / `ConstantEvaluator`: a use joins the lattice only when the reference
//! would report it, otherwise the open-world rule (unknown = dynamic = silent)
//! applies.
//!
//! [`ClassHierarchy`] is the trait boundary: this crate never reads SWC or
//! driver tables; the driver (or [`crate::typed::SharedTables`]) implements
//! it over the seeded symbol table. [`is_assignable`] is the single query
//! the `flex-as3` lowering and the flow-typing receiver checks share.

use crate::ast::TypeExpression;

/// A nominal superclass/interface source: dotted QNames (`a.b.C`).
/// `None` from [`ClassHierarchy::base_of`] means "no base" (like `Object`)
/// OR "unknown" — callers treat unknown conservatively (assignable, silent).
pub trait ClassHierarchy {
    /// Direct superclass QName (dotted), if the class is known to have one.
    fn base_of(&self, qname: &str) -> Option<String>;
    /// `true` when `qname` names a known class or interface.
    fn is_known(&self, qname: &str) -> bool;
}

impl ClassHierarchy for () {
    fn base_of(&self, _qname: &str) -> Option<String> {
        None
    }
    fn is_known(&self, _qname: &str) -> bool {
        false
    }
}

/// Short name of a dotted/colon QName (`a.b.C` / `a.b:C` → `C`).
#[must_use]
pub fn short_name(qname: &str) -> &str {
    qname.rsplit(['.', ':']).next().unwrap_or(qname)
}

/// Package qualifier of a dotted/colon QName (`a.b.C` → `a.b`), if any.
#[must_use]
pub fn qualifier_of(qname: &str) -> Option<&str> {
    qname
        .rfind(['.', ':'])
        .map(|i| qname[..i].trim_end_matches(['.', ':']))
        .filter(|q| !q.is_empty())
}

/// Printed form of a type annotation for lattice queries: the dotted/apply
/// print (`Vector.<int>` keeps its args; `?` nullability is erased — a
/// `String?` accepts the same values as `String` for strict-call purposes).
#[must_use]
pub fn normalize_annotation(ty: &TypeExpression) -> String {
    ty.qualified()
}

/// The `*` (Any) annotation.
#[must_use]
pub fn is_any(name: &str) -> bool {
    name == "*" || name.is_empty()
}

/// Primitive value types with implicit conversion between them.
fn is_numeric(name: &str) -> bool {
    matches!(name, "int" | "uint" | "Number")
}

/// Value types the lattice knows without a hierarchy: the primitives,
/// `Null`, and `Object`.
fn is_builtin(name: &str) -> bool {
    is_numeric(name) || matches!(name, "String" | "Boolean" | "Null" | "Object")
}

/// `true` when a value of type `from` may flow into `to` without a strict
/// error. Rules (mirroring ASC strict assignability, open-world flavored):
///
/// - `*` (Any) is the top: everything flows to and from `*`.
/// - `void` flows only to `void` (and `*`).
/// - `Null` flows to any reference type (everything except the numerics,
///   `Boolean`, and `void`); `*` covers the rest.
/// - Numerics convert among `int` / `uint` / `Number`, and box into
///   `Object`.
/// - `String` / `Boolean` are final: only themselves (plus `Object` / `*`).
/// - `Object` accepts everything except `void`.
/// - Nominal classes: `from` must equal `to` or derive from it (transitive
///   base walk with a cycle guard). Interfaces are accepted by name only —
///   the hierarchy source reports them via [`ClassHierarchy::is_known`]
///   but this query has no implementor edges, so an interface `to` only
///   accepts itself, `Object`, and `*` (conservative: never a false error).
/// - Either side unknown (not a builtin, not in the hierarchy) is dynamic:
///   assignable. A fully-known `from` never flows into an unknown `to`'s
///   absence silently — unknowns are `*`-like, so this stays permissive
///   rather than erroring on off-path player types.
pub fn is_assignable(from: &str, to: &str, hierarchy: &dyn ClassHierarchy) -> bool {
    let from = from.trim();
    let to = to.trim();
    if is_any(from) || is_any(to) {
        return true;
    }
    if from == to {
        return true;
    }
    if from == "void" || to == "void" {
        // `void` only flows to `void` (handled by equality above).
        return false;
    }
    if from == "Null" {
        return !is_numeric(to) && to != "Boolean";
    }
    if to == "Object" {
        return true;
    }
    if is_numeric(from) && is_numeric(to) {
        return true;
    }
    if from == "String" || from == "Boolean" {
        // Final primitives: only `Object`/`*`/self (handled above).
        return false;
    }
    // Nominal walk: unknown sides are dynamic (off-path player/framework
    // types never produce a false error). Both sides are known from here
    // on, so the walk below only sees real hierarchy links.
    if !is_builtin(from) && !hierarchy.is_known(from) {
        return true;
    }
    if !is_builtin(to) && !hierarchy.is_known(to) {
        return true;
    }
    // Nominal walk: `from` derives from `to`?
    let mut cursor = from.to_string();
    let mut seen = 0;
    loop {
        if seen > 64 {
            return false;
        }
        seen += 1;
        let Some(base) = hierarchy.base_of(&cursor) else {
            return false;
        };
        if base == to {
            return true;
        }
        // `Object` as an intermediate base accepts everything (already
        // returned for `to == "Object"`; reaching it mid-walk with a
        // non-Object `to` means no match below).
        if base == "Object" {
            return false;
        }
        cursor = base;
    }
}

/// `true` when `name` can be checked for members (a known class with a
/// member table somewhere up the boundary). Builtins with members that the
/// reference knows statically (`String`, `Array`, `Vector`, …) count as
/// known here so flow-typed receivers over them stay silent rather than
/// erroring on an incomplete member list.
pub fn is_statically_known_type(name: &str, hierarchy: &dyn ClassHierarchy) -> bool {
    let short = short_name(name);
    if is_any(name) || name == "void" || name == "Null" || name == "Object" {
        return false;
    }
    if matches!(
        short,
        "String"
            | "Array"
            | "Vector"
            | "XML"
            | "XMLList"
            | "RegExp"
            | "Namespace"
            | "QName"
            | "Function"
            | "Class"
            | "Math"
            | "Date"
            | "Error"
            | "int"
            | "uint"
            | "Number"
            | "Boolean"
    ) {
        return true;
    }
    hierarchy.is_known(name) || hierarchy.is_known(short)
}
