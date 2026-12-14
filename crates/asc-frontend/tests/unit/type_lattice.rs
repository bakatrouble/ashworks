//! Type-lattice tests (was `type_lattice.rs` unit tests).

use asc_frontend::ast::TypeExpression;
use asc_frontend::lexer::Span;
use asc_frontend::type_lattice::{
    ClassHierarchy, is_assignable, is_builtin, is_subclass_of, normalize_annotation, qualifier_of,
    short_name,
};

struct Chain(Vec<(&'static str, Option<&'static str>)>);

impl ClassHierarchy for Chain {
    fn base_of(&self, qname: &str) -> Option<String> {
        let short = short_name(qname);
        self.0
            .iter()
            .find(|(n, _)| *n == qname || *n == short)
            .and_then(|(_, b)| *b)
            .map(std::string::ToString::to_string)
    }
    fn is_known(&self, qname: &str) -> bool {
        let short = short_name(qname);
        self.0.iter().any(|(n, _)| *n == qname || *n == short)
    }
}

fn chain() -> Chain {
    // Widget extends Sprite extends DisplayObject extends Object.
    Chain(vec![
        ("Widget", Some("Sprite")),
        ("Sprite", Some("DisplayObject")),
        ("DisplayObject", Some("Object")),
        ("Object", None),
        ("IEventDispatcher", None),
    ])
}

#[test]
fn any_is_top_and_bottom() {
    let h = chain();
    assert!(is_assignable("*", "Widget", &h));
    assert!(is_assignable("Widget", "*", &h));
    assert!(is_assignable("*", "*", &h));
}

#[test]
fn void_only_flows_to_void() {
    let h = chain();
    assert!(is_assignable("void", "void", &h));
    assert!(!is_assignable("void", "Object", &h));
    assert!(!is_assignable("Object", "void", &h));
    assert!(is_assignable("void", "*", &h));
}

#[test]
fn null_flows_to_references_not_numerics() {
    let h = chain();
    assert!(is_assignable("Null", "Widget", &h));
    assert!(is_assignable("Null", "Object", &h));
    assert!(is_assignable("Null", "String", &h));
    assert!(!is_assignable("Null", "int", &h));
    assert!(!is_assignable("Null", "Boolean", &h));
    assert!(!is_assignable("Null", "void", &h));
}

#[test]
fn numerics_convert_and_box() {
    let h = chain();
    for (a, b) in [("int", "uint"), ("uint", "Number"), ("Number", "int")] {
        assert!(is_assignable(a, b, &h), "{a} -> {b}");
    }
    assert!(is_assignable("int", "Object", &h));
    assert!(!is_assignable("int", "String", &h));
    assert!(!is_assignable("String", "int", &h));
}

#[test]
fn nominal_walk_follows_bases() {
    let h = chain();
    assert!(is_assignable("Widget", "Sprite", &h));
    assert!(is_assignable("Widget", "DisplayObject", &h));
    assert!(is_assignable("Widget", "Object", &h));
    assert!(!is_assignable("Sprite", "Widget", &h));
    assert!(!is_assignable("Widget", "IEventDispatcher", &h));
}

#[test]
fn unknown_sides_are_dynamic() {
    let h = chain();
    // Off-path player/framework types never produce false errors.
    assert!(is_assignable("flash.display.Sprite", "Object", &h));
    assert!(is_assignable("SomeOffPath", "Widget", &h));
    assert!(is_assignable("Widget", "SomeOffPath", &h));
    assert!(!is_assignable("Widget", "int", &h));
}

#[test]
fn cycle_guard_terminates() {
    struct Loopy;
    impl ClassHierarchy for Loopy {
        fn base_of(&self, qname: &str) -> Option<String> {
            Some(qname.to_string())
        }
        fn is_known(&self, _qname: &str) -> bool {
            true
        }
    }
    assert!(!is_assignable("A", "B", &Loopy));
}

#[test]
fn es4_numerics_include_double_and_decimal() {
    // Java `TypeInfo.isNumeric`/`TypeValue.isNumeric`
    // (`TypeInfo.java:72-75`, `TypeValue.java:246-249`): `int`, `uint`,
    // `double`, `Number`, and (under `es4_numerics`) `decimal`. Null
    // never flows into a numeric, which pins membership through the
    // public query (unknown types would stay dynamic/true).
    let h = chain();
    for ty in ["double", "decimal"] {
        assert!(!is_assignable("Null", ty, &h), "Null must not flow to {ty}");
        assert!(is_assignable(ty, "Number", &h), "{ty} -> Number");
        assert!(is_assignable("int", ty, &h), "int -> {ty}");
    }
}

#[test]
fn full_builtin_map_names_are_known_value_types() {
    // Java `Context.isBuiltin` is the full `statics.builtins` map
    // (`Context.java:1333-1336` and the `builtins.put` sites
    // `:1048-1327`): `Array`/`XML`/`Function` etc. are known, so they no
    // longer enjoy the unknown-side dynamic pass into a known class.
    let h = chain();
    for ty in ["Array", "XML", "XMLList", "Function", "Class", "RegExp"] {
        assert!(!is_assignable(ty, "Widget", &h), "{ty} -> Widget");
    }
}

#[test]
fn nullable_annotation_is_preserved_and_admits_null() {
    // `normalize_annotation` keeps the trailing `?`
    // (`TypeExpression.nullable`, Java `TypeInfo` nullability
    // `TypeInfo.java:83-93`): a nullable numeric accepts `Null`, a plain
    // numeric does not.
    let mut ty = TypeExpression::simple("int", Span::default());
    ty.nullable = true;
    let normalized = normalize_annotation(&ty);
    assert_eq!(normalized, "int?");
    let h = chain();
    assert!(is_assignable("Null", &normalized, &h));
    assert!(!is_assignable("Null", "int", &h));
    assert!(is_assignable("int", &normalized, &h));
}

/// Hierarchy with interface edges: `Gadget` extends `Widget`, which
/// implements `IEventDispatcher` (itself extending `IResponder`).
struct IfaceChain;

impl ClassHierarchy for IfaceChain {
    fn base_of(&self, qname: &str) -> Option<String> {
        match qname {
            "Gadget" => Some("Widget".into()),
            "Widget" => Some("Sprite".into()),
            "Sprite" => Some("DisplayObject".into()),
            "DisplayObject" => Some("Object".into()),
            _ => None,
        }
    }
    fn interfaces_of(&self, qname: &str) -> Vec<String> {
        match qname {
            "Widget" => vec!["IEventDispatcher".into()],
            "IEventDispatcher" => vec!["IResponder".into()],
            _ => Vec::new(),
        }
    }
    fn is_known(&self, qname: &str) -> bool {
        matches!(
            qname,
            "Gadget"
                | "Widget"
                | "Sprite"
                | "DisplayObject"
                | "Object"
                | "IEventDispatcher"
                | "IResponder"
        )
    }
}

#[test]
fn interface_walk_reaches_implementors_and_superinterfaces() {
    // Java `As3Class.isAssignableTo` recurses interfaces
    // (`As3Class.java:470-481`); `TypeValue.includes` walks them with
    // `InterfaceWalker` (`TypeValue.java:217-228`).
    let h = IfaceChain;
    assert!(is_assignable("Widget", "IEventDispatcher", &h));
    assert!(is_assignable("Gadget", "IEventDispatcher", &h));
    assert!(is_assignable("Gadget", "IResponder", &h));
    assert!(is_assignable("IEventDispatcher", "IResponder", &h));
    assert!(!is_assignable("Sprite", "IEventDispatcher", &h));
    assert!(!is_assignable("IResponder", "Widget", &h));
}

#[test]
fn subclass_of_rejects_notype_target() {
    // Java `As3Class.isSubclassOf` (`As3Class.java:412-415`): NOTYPE is
    // assignable-to everything but a supertype of nothing.
    let h = IfaceChain;
    assert!(is_assignable("Widget", "*", &h));
    assert!(!is_subclass_of("Widget", "*", &h));
    assert!(is_subclass_of("Gadget", "IEventDispatcher", &h));
    assert!(is_subclass_of("Widget", "Widget", &h));
}

#[test]
fn builtin_predicate_matches_java_map() {
    // `Context.isBuiltin` (`Context.java:1333-1336`): the full
    // `statics.builtins` map (`:1048-1327`), nothing playerglobal-only.
    for name in [
        "*",
        "double",
        "decimal",
        "Null",
        "Vector",
        "__AS3__.vec:Vector",
    ] {
        assert!(is_builtin(name), "{name}");
    }
    for name in ["Date", "Error", "Math", "Namespace", "QName", "Widget"] {
        assert!(!is_builtin(name), "{name}");
    }
}

#[test]
fn short_and_qualifier_split() {
    assert_eq!(short_name("a.b.C"), "C");
    assert_eq!(short_name("a.b:C"), "C");
    assert_eq!(short_name("C"), "C");
    assert_eq!(qualifier_of("a.b.C"), Some("a.b"));
    assert_eq!(qualifier_of("C"), None);
}
