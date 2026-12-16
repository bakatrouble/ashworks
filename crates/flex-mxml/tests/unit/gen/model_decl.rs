//! `fx:Model` declaration codegen (`ModelBuilder` port): the
//! member is typed `mx.utils.ObjectProxy`, the definition is
//! `_Class_ObjectProxy<N>_i` with `temp.*` assignments from the
//! model data, nested elements get `_c` definitions, and
//! duplicated names become arrays.

use flex_mxml::dom::Node;
use flex_mxml::{GenOptions, generate, parse};

const HEAD: &str = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
     xmlns:s=\"library://ns.adobe.com/flex/spark\">\
     <fx:Declarations>";

#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: fail loudly on bugs"
)]
fn generated(declarations: &str, tail: &str) -> String {
    let source = format!("{HEAD}{declarations}</fx:Declarations>{tail}</s:Application>");
    let doc = parse(&source).unwrap();
    generate(&doc, &GenOptions::new("", "Main"))
        .expect("model document must generate")
        .code
}

#[test]
fn model_declaration_is_object_proxy_with_typed_properties() {
    // `v10-model` shape: inline data, root element children are
    // the ObjectProxy's dynamic properties.
    let code = generated(
        "<fx:Model id='m1'><data><name>bob</name><age>9</age></data></fx:Model>",
        "<s:Label id='l1' text='{m1.name}'/>",
    );
    for needle in [
        "import mx.utils.ObjectProxy;",
        "public var m1 : mx.utils.ObjectProxy;",
        "_Main_ObjectProxy1_i();",
        "private function _Main_ObjectProxy1_i() : mx.utils.ObjectProxy",
        "var temp : mx.utils.ObjectProxy = new mx.utils.ObjectProxy();",
        "temp.name = \"bob\";",
        "temp.age = 9;",
        "m1 = temp;",
        "mx.binding.BindingManager.executeBindings(this, \"m1\", m1);",
        "return temp;",
    ] {
        assert!(code.contains(needle), "missing {needle}:\n{code}");
    }
    assert!(
        !code.contains("_Main_Object1_i"),
        "stub name leaked:\n{code}"
    );
    assert!(!code.contains("new Object()"), "stub body leaked:\n{code}");
}

#[test]
fn model_nested_elements_become_object_proxy_definitions() {
    // Nested element (`<addr>`) and attribute-only element both
    // lower to anonymous ObjectProxy models numbered in pre-order;
    // attribute values parse as Object (`zip` stays numeric).
    let code = generated(
        "<fx:Model id='m'><data>\
         <addr><city>X</city><zip>123</zip></addr>\
         <pos x=\"1\" y=\"2\"/>\
         <name>bob</name>\
         </data></fx:Model>",
        "<s:Label id='l1' text='{m.addr.city}'/>",
    );
    for needle in [
        "temp.addr = _Main_ObjectProxy2_c();",
        "private function _Main_ObjectProxy2_c() : mx.utils.ObjectProxy",
        "temp.city = \"X\";",
        "temp.zip = 123;",
        "temp.pos = _Main_ObjectProxy3_c();",
        "temp.x = 1;",
        "temp.y = 2;",
        "temp.name = \"bob\";",
    ] {
        assert!(code.contains(needle), "missing {needle}:\n{code}");
    }
}

#[test]
fn model_duplicate_children_become_array_after_singles() {
    // `createArrays` (`AnonymousObjectGraphBuilder.java:284-309`):
    // a repeated name collects into an array literal assigned in
    // the trailing pass, after the single properties.
    let code = generated(
        "<fx:Model id='m'><data><item>a</item><item>b</item><name>bob</name></data></fx:Model>",
        "<s:Label id='l1' text='{m.name}'/>",
    );
    assert!(code.contains("temp.item = [\"a\", \"b\"];"), "{code}");
    let name_at = code.find("temp.name").expect("name assignment");
    let item_at = code.find("temp.item").expect("item assignment");
    assert!(name_at < item_at, "array pass must trail singles:\n{code}");
}

#[test]
fn model_root_binding_watches_every_segment_as_property_change() {
    // `{m1.name}` on an `mx.utils.ObjectProxy` root: Java
    // `findEvents` takes the class-level `[Bindable("propertyChange")]`
    // for each segment on the anonymous object graph
    // (`DataBindingFirstPassEvaluator.java:877-904`).
    let source = format!(
        "{HEAD}<fx:Model id='m1'><data><name>bob</name></data></fx:Model>\
         </fx:Declarations><s:Label id='l1' text='{{m1.name}}'/></s:Application>"
    );
    let doc = parse(&source).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "Main")).unwrap();
    let chains = generated
        .watcher_chains
        .expect("model binding must keep the full watcher chain");
    let encoded: Vec<String> = chains.iter().flat_map(|(_, segs)| segs.clone()).collect();
    assert!(
        encoded.iter().any(|s| s.starts_with("m1@propertyChange")),
        "root segment: {encoded:?}"
    );
    assert!(
        encoded.iter().any(|s| s.starts_with("name@propertyChange")),
        "model data segment: {encoded:?}"
    );
}

#[test]
fn external_model_fragment_is_an_anonymous_root() {
    // `SyntaxAnalyzer.parseExternalXML` parses the `source=`
    // payload via `parseAnonymousObject`.
    let node = flex_mxml::parser::parse_xml_fragment("<data><name>zed</name></data>").unwrap();
    let Node::Anonymous { tag, children, .. } = node else {
        panic!("fragment root must be anonymous, got {node:?}");
    };
    assert_eq!(tag.local, "data");
    let Node::Anonymous {
        tag: child_tag,
        children: leaves,
        ..
    } = &children[0]
    else {
        panic!("fragment child must be anonymous");
    };
    assert_eq!(child_tag.local, "name");
    assert!(matches!(leaves[0], Node::Text(ref t) if t == "zed"));
}
