//! Type-lattice tests (was `type_lattice.rs` unit tests).

use asc_frontend::type_lattice::{is_assignable, qualifier_of, short_name, ClassHierarchy};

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
fn short_and_qualifier_split() {
    assert_eq!(short_name("a.b.C"), "C");
    assert_eq!(short_name("a.b:C"), "C");
    assert_eq!(short_name("C"), "C");
    assert_eq!(qualifier_of("a.b.C"), Some("a.b"));
    assert_eq!(qualifier_of("C"), None);
}
