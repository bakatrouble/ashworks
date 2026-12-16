//! FLEX-30 residue (items 5 and 8): `<s:states>` initializer typing
//! (`AbstractBuilder.processPropertyText`/`processRValueNodes`,
//! AbstractBuilder.java:754-787,917-968) and qualified-attribute
//! resolution (`AttributeHandler.invoke` AttributeHandler.java:38-69 +
//! `ComponentBuilder.qualifiedAttribute` ComponentBuilder.java:289-315).
//! Public API only, stub component model (`builder_stub`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use flex_mxml::parse;

use super::builder_stub::{code, doc, errors};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
     xmlns:s=\"library://ns.adobe.com/flex/spark\" \
     xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

fn full_doc(body: &str) -> flex_mxml::dom::Document {
    parse(&format!("{HEAD}{body}</s:Application>")).unwrap()
}

// ---- item 8: qualified attributes -------------------------------------

#[test]
fn node_ns_id_alone_assigns_id_property() {
    // `s:id` is qualified in the node's own namespace: it resolves
    // as the ordinary `id` property (emitted `temp.id = "a"`), it
    // does not register a declaration.
    let generated = code(&doc("<s:Button s:id=\"a\"/>"));
    assert!(generated.contains("temp.id = \"a\";"), "{generated}");
}

#[test]
fn node_ns_id_alongside_plain_id_accepted() {
    // The exact FLEX-30 probe shape: distinct expanded names
    // (`{spark}id` property vs `{ }id` special registration).
    let generated = code(&doc("<s:Button s:id=\"a\" id=\"b\"/>"));
    assert!(generated.contains("temp.id = \"a\";"), "{generated}");
    assert!(generated.contains("b = temp;"), "{generated}");
}

#[test]
fn node_ns_property_resolves_by_local_part() {
    let generated = code(&doc("<s:Button s:width=\"10\"/>"));
    assert!(generated.contains("temp.width = 10;"), "{generated}");
}

#[test]
fn node_ns_property_duplicates_unqualified_initializer() {
    let errs = errors(&doc("<s:Button s:label=\"x\" label=\"y\"/>"));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "Multiple initializers for property 'label'. \
         (note: 'label' is the default property of 'spark.components.Button')."
    );
}

#[test]
fn language_ns_special_attribute_consumed() {
    // `fx:id`: language-namespace special attributes
    // (`isSpecialAttribute`, ComponentBuilder.java:866-877) are
    // consumed without a property assignment.
    let generated = code(&doc("<s:Button fx:id=\"b1\"/>"));
    assert!(!generated.contains("temp.id"), "{generated}");
}

#[test]
fn language_ns_non_special_attribute_unknown() {
    let errs = errors(&doc("<s:Button fx:width=\"10\"/>"));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "Cannot resolve attribute 'width' in namespace \
         'http://ns.adobe.com/mxml/2009' for component type spark.components.Button."
    );
}

#[test]
fn foreign_ns_attribute_ignored() {
    // `mx:width` on a spark component: neither the language nor the
    // node namespace, so the builder ignores it as a private
    // annotation (`qualifiedAttribute` else arm).
    let generated = code(&full_doc("<s:Button mx:width=\"10\" mx:nope=\"1\"/>"));
    assert!(!generated.contains("temp.width"), "{generated}");
}

#[test]
fn node_ns_include_in_is_not_a_state_filter() {
    // `s:includeIn` resolves by local part as an ordinary (unknown)
    // attribute; only unqualified/language state filters are special.
    let errs = errors(&doc("<s:Button s:includeIn=\"x\"/>"));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "Cannot resolve attribute 'includeIn' in namespace \
         'library://ns.adobe.com/flex/spark' for component type spark.components.Button."
    );
}

// ---- item 5: states initializer typing --------------------------------

#[test]
fn states_text_alongside_state_is_object_rvalue() {
    // The exact FLEX-30 probe shape: text counts as an `Object`
    // rvalue in the multiple-rvalue Array-coercion dispatch.
    let errs = errors(&doc("<s:states>hello<s:State name=\"x\"/></s:states>"));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "In initializer for 'states', type Object is not assignable \
         to target Array element type mx.states.State."
    );
}

#[test]
fn states_text_only_reports_both_text_errors() {
    // Lone CDATA takes the `processPropertyText` arm: element type
    // not serializable, then the Array parse fails.
    let errs = errors(&doc("<s:states>hello</s:states>"));
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "Initializer for 'states': values of type mx.states.State \
         cannot be represented in text."
    );
    assert_eq!(
        errs[1].message,
        "Initializer for 'states': cannot parse value of type \
         Array[mx.states.State] from text 'hello'."
    );
}

#[test]
fn states_wrong_element_singleton_wording() {
    let errs = errors(&doc("<s:states><s:Button/></s:states>"));
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert_eq!(
        errs[0].message,
        "In initializer for 'states', type spark.components.Button is not \
         assignable to target type Array or target element type mx.states.State."
    );
}

#[test]
fn states_with_state_children_generates() {
    let generated = code(&doc("<s:states><s:State name=\"x\"/></s:states>"));
    assert!(generated.contains("mx.states.State"), "{generated}");
}

#[test]
fn states_empty_generates() {
    code(&doc("<s:states></s:states>"));
}
