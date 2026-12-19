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

use asc_parser::ast::TypeExpression;

/// A nominal superclass/interface source: dotted QNames (`a.b.C`).
/// `None` from [`ClassHierarchy::base_of`] means "no base" (like `Object`)
/// OR "unknown" — callers treat unknown conservatively (assignable, silent).
pub trait ClassHierarchy {
    /// Direct superclass QName (dotted), if the class is known to have one.
    fn base_of(&self, qname: &str) -> Option<String>;
    /// Directly implemented (class) or extended (interface) interface
    /// QNames (dotted). Java: `As3Class.isAssignableTo` recurses through
    /// superclasses *and* interfaces (`As3Class.java:436-484`), and
    /// `TypeValue.includes` walks interfaces with `InterfaceWalker`
    /// (`TypeValue.java:216-228`, `InterfaceWalker.java` queueing the
    /// base class plus `interface_refs`). The default reports none, for
    /// hierarchies that only track bases.
    fn interfaces_of(&self, _qname: &str) -> Vec<String> {
        Vec::new()
    }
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
/// print (`Vector.<int>` keeps its args) with the trailing `?` preserved
/// (`String?`). Java carries nullability on the `TypeInfo` (`TypeInfo.java:
/// 83-93`): a nullable target admits `Null` where the plain type does not,
/// so erasing it would misjudge `Null` → `int?`.
#[must_use]
pub fn normalize_annotation(ty: &TypeExpression) -> String {
    let base = ty.qualified();
    if ty.nullable && !base.ends_with('?') {
        format!("{base}?")
    } else {
        base
    }
}

/// The `*` (Any) annotation.
#[must_use]
pub fn is_any(name: &str) -> bool {
    name == "*" || name.is_empty()
}

/// Primitive value types with implicit conversion between them. Java
/// `TypeInfo.isNumeric`/`TypeValue.isNumeric` (`TypeInfo.java:72-75`,
/// `TypeValue.java:246-249`): `int`, `uint`, `double`, `Number`, and
/// `decimal` under `es4_numerics` (`Context.java:1240-1254`). The port
/// exposes no `es4_numerics` switch and accepts the decimal path
/// unconditionally (mirroring the parser's pragma stance), so `decimal`
/// is numeric here; `double` is `Number`'s own type id in Java
/// (`Context.java:1206-1217` "treated the same as double").
fn is_numeric(name: &str) -> bool {
    matches!(name, "int" | "uint" | "Number" | "double" | "decimal")
}

/// `true` when `name` is a core type in Java's `statics.builtins` map
/// (`Context.isBuiltin`, `Context.java:1333-1336`): the map is populated
/// by the `builtins.put` sites at `Context.java:1048-1327` (`*`, `Object`,
/// `Array`, `void`, `Null`, `Boolean`, `String`, `Class`, `Function`,
/// `int`, `uint`, `Number`, `double`, `decimal`, `XML`, `RegExp`,
/// `XMLList`, `Vector` and `Vector$object` under `__AS3__.vec`). This is
/// the single definition both crates consult (`flex-as3` delegates here).
#[must_use]
pub fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "*" | "Object"
            | "Array"
            | "void"
            | "Null"
            | "Boolean"
            | "String"
            | "Class"
            | "Function"
            | "int"
            | "uint"
            | "Number"
            | "double"
            | "decimal"
            | "XML"
            | "RegExp"
            | "XMLList"
            | "Vector"
            | "__AS3__.vec:Vector"
            | "__AS3__.vec.Vector"
            | "__AS3__.vec:Vector$object"
            | "__AS3__.vec.Vector$object"
    )
}

/// `true` when a value of type `from` may flow into `to` without a strict
/// error. Rules (mirroring ASC strict assignability, open-world flavored):
///
/// - `*` (Any) is the top: everything flows to and from `*`.
/// - `void` flows only to `void` (and `*`).
/// - `Null` flows to any reference type (everything except the numerics,
///   `Boolean`, and `void`); `*` covers the rest.
/// - Numerics convert among `int` / `uint` / `double` / `decimal` /
///   `Number` (`TypeValue.java:246-249`), and box into `Object`.
/// - `String` / `Boolean` are final: only themselves (plus `Object` / `*`).
/// - `Object` accepts everything except `void`.
/// - Nominal classes: `from` must equal `to` or derive from it (transitive
///   walk over the base *and* interface edges with a cycle guard — Java
///   `As3Class.isAssignableTo` recurses through both, `As3Class.java:
///   460-481`; `TypeValue.includes` uses `InterfaceWalker` for interface
///   targets, `TypeValue.java:217-228`).
/// - Either side unknown (not a builtin, not in the hierarchy) is dynamic:
///   assignable. A fully-known `from` never flows into an unknown `to`'s
///   absence silently — unknowns are `*`-like, so this stays permissive
///   rather than erroring on off-path player types.
pub fn is_assignable(from: &str, to: &str, hierarchy: &dyn ClassHierarchy) -> bool {
    let from_raw = from.trim();
    let to_raw = to.trim();
    // Nullability (`TypeInfo.java:83-93`): a trailing `?` admits `Null`
    // even into a numeric/`Boolean` target; the base type otherwise
    // decides. (`es4_nullability` defaults off in Java —
    // `ContextStatics.java:194` — so a nullable *source* still flows.)
    let (from, _) = split_nullable(from_raw);
    let (to, to_nullable) = split_nullable(to_raw);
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
        return to_nullable || (!is_numeric(to) && to != "Boolean");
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
    // Nominal walk: `from` derives from `to`? Breadth-first over the
    // superclass edge and every interface edge (`As3Class.java:460-481`
    // recursion; `InterfaceWalker` queueing), cycle-guarded by `seen`.
    // `Object` as an intermediate node accepts everything (already
    // returned for `to == "Object"` above; reaching it with a non-Object
    // `to` cannot match below it, since its base is none).
    let mut queue: std::collections::VecDeque<String> =
        std::collections::VecDeque::from([from.to_string()]);
    let mut seen: std::collections::HashSet<String> =
        std::collections::HashSet::from([from.to_string()]);
    while let Some(cursor) = queue.pop_front() {
        let mut parents = hierarchy.interfaces_of(&cursor);
        if let Some(base) = hierarchy.base_of(&cursor) {
            parents.push(base);
        }
        for parent in parents {
            if parent == to {
                return true;
            }
            if seen.insert(parent.clone()) {
                queue.push_back(parent);
            }
        }
    }
    false
}

/// Java subclass test (`As3Class.isSubclassOf`, `As3Class.java:410-420`;
/// `TypeTable.isSubclassOf`, `TypeTable.java:684-714`): NOTYPE (`*`) is
/// never a supertype here, unlike plain assignability where it always is.
#[must_use]
pub fn is_subclass_of(from: &str, to: &str, hierarchy: &dyn ClassHierarchy) -> bool {
    if split_nullable(to.trim()).0 == "*" {
        return false;
    }
    is_assignable(from, to, hierarchy)
}

/// Split a trailing nullability `?` off a printed type name.
fn split_nullable(name: &str) -> (&str, bool) {
    match name.strip_suffix('?') {
        Some(base) => (base, true),
        None => (name, false),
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
