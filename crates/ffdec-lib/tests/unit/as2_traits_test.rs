// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-74 tests: AS2 trait model
//! (`Variable`/`Method` toString + getters) and the
//! built-in class index (`ActionScript2Classes`).

use ffdec_lib::flash::action::as2::action_script2_classes::ActionScript2Classes;
use ffdec_lib::flash::action::as2::method::Method;
use ffdec_lib::flash::action::as2::trait_::Trait;
use ffdec_lib::flash::action::as2::variable::Variable;

#[test]
fn variable_trait_to_string_and_getters() {
    let var = Variable::new(false, "length", "Number", "Array");
    assert!(!var.is_static());
    assert_eq!(var.get_name(), "length");
    assert_eq!(var.get_type(), "Number");
    assert_eq!(var.get_call_type(), None);
    assert_eq!(var.get_class_name(), "Array");
    assert_eq!(var.trait_to_string(), "var length: Number");
    assert_eq!(format!("{var}"), "var length: Number");

    let static_var = Variable::new(true, "CASEINSENSITIVE", "Number", "Array");
    assert!(static_var.is_static());
    assert_eq!(
        static_var.trait_to_string(),
        "static var CASEINSENSITIVE: Number"
    );
}

#[test]
fn method_trait_to_string_and_getters() {
    let method = Method::new(false, "toString", "String", "Object");
    assert!(!method.is_static());
    assert_eq!(method.get_name(), "toString");
    assert_eq!(method.get_type(), "Function");
    assert_eq!(method.get_call_type(), Some("String".to_string()));
    assert_eq!(method.get_return_type(), "String");
    assert_eq!(method.get_class_name(), "Object");
    assert_eq!(method.trait_to_string(), "function toString: String");

    let static_method = Method::new(true, "registerClass", "Boolean", "Object");
    assert!(static_method.is_static());
    assert_eq!(
        static_method.trait_to_string(),
        "static function registerClass: Boolean"
    );
}

#[test]
fn builtin_registry_traits_and_inheritance() {
    // Force initialization (Java traitExists does not).
    let array_traits =
        ActionScript2Classes::get_class_traits("Array", false).expect("Array is builtin");
    let names: Vec<&str> = array_traits.iter().map(|(name, _)| name.as_str()).collect();
    // TreeMap order: sorted by name.
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    assert!(names.contains(&"length"));
    assert!(names.contains(&"CASEINSENSITIVE"));
    // No inheritance: Object-only addProperty is absent.
    assert!(!names.contains(&"addProperty"));

    let length = array_traits
        .iter()
        .find(|(name, _)| name == "length")
        .map(|(_, trait_)| trait_)
        .expect("length present");
    assert_eq!(length.get_type(), "Number");
    assert_eq!(length.get_class_name(), "Array");
    assert!(!length.is_static());

    let case_insensitive = array_traits
        .iter()
        .find(|(name, _)| name == "CASEINSENSITIVE")
        .map(|(_, trait_)| trait_)
        .expect("CASEINSENSITIVE present");
    assert!(case_insensitive.is_static());

    // With inheritance: Object traits appended after own.
    let with_parents =
        ActionScript2Classes::get_class_traits("Array", true).expect("Array is builtin");
    let with_names: Vec<&str> = with_parents.iter().map(|(name, _)| name.as_str()).collect();
    assert!(with_names.contains(&"addProperty"));
    // Inherited traits keep their declaring class name.
    let add_property = with_parents
        .iter()
        .find(|(name, _)| name == "addProperty")
        .map(|(_, trait_)| trait_)
        .expect("inherited addProperty present");
    assert_eq!(add_property.get_class_name(), "Object");
    assert_eq!(add_property.get_call_type(), Some("Boolean".to_string()));
    // Array's own toString shadows Object's (name already present).
    let to_string = with_parents
        .iter()
        .find(|(name, _)| name == "toString")
        .map(|(_, trait_)| trait_)
        .expect("toString present");
    assert_eq!(to_string.get_class_name(), "Array");
}

#[test]
fn builtin_registry_trait_exists_and_bevel_filter() {
    // Force initialization (Java traitExists does not).
    let _ = ActionScript2Classes::get_class_traits("Array", false);
    assert!(ActionScript2Classes::trait_exists("Array", "length", false));
    assert!(!ActionScript2Classes::trait_exists(
        "Array",
        "addProperty",
        false
    ));
    assert!(ActionScript2Classes::trait_exists(
        "Array",
        "addProperty",
        true
    ));
    assert!(!ActionScript2Classes::trait_exists(
        "Array",
        "noSuchTrait",
        true
    ));
    assert!(!ActionScript2Classes::trait_exists(
        "NoSuchClass",
        "length",
        true
    ));
    assert!(ActionScript2Classes::get_class_traits("NoSuchClass", true).is_none());

    // Java main() sample: BevelFilter quality var, two parents.
    assert!(ActionScript2Classes::trait_exists(
        "flash.filters.BevelFilter",
        "quality",
        false
    ));
    let inheritance = ActionScript2Classes::get_class_inheritance();
    let bevel_parents: Vec<&str> = inheritance
        .get("flash.filters.BevelFilter")
        .map_or_default(|parents| parents.iter().map(String::as_str).collect());
    assert_eq!(bevel_parents, ["flash.filters.BitmapFilter", "Object"]);
    let all = ActionScript2Classes::get_class_to_traits();
    assert!(all.contains_key("Array"));
    assert!(all.contains_key("Object"));
}
