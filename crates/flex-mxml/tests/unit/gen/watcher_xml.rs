//! XML/E4X watcher paths: descendant access, `@attribute`
//! selectors, filter predicates, and index suffixes (Java
//! `DataBindingFirstPassEvaluator` XML handling, `:579-649`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

fn chains(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:XML id=\"xdata\"><root id=\"9\">\
         <item id=\"1\"><name>one</name></item></root></fx:XML></fx:Declarations>\
         {body}</s:Application>"
    );
    let doc = parse(&text).unwrap();
    generate(&doc, &GenOptions::new("", "WatcherXml"))
        .unwrap()
        .watcher_chains
}

fn dummy_script() -> &'static str {
    "<fx:Script><![CDATA[[Bindable] public var dummy:String = \"d\";]]></fx:Script>"
}

#[test]
fn xml_descendant_and_attribute_selectors_write_one_xml_watcher() {
    let got = chains("<s:Label text=\"{xdata..item}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "xdata@propertyChange:0".to_string(),
                "item@xml:1".to_string()
            ]
        )],
        "{got:?}"
    );
    let got = chains("<s:Label text=\"{xdata.@id}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec!["xdata@propertyChange:0".to_string(), "id@xml:1".to_string()]
        )],
        "{got:?}"
    );
}

#[test]
fn xml_deeper_tokens_consume_hidden_ids() {
    let got = chains(&format!(
        "{}{}<s:Label text=\"{{xdata.item.@id}}\"/><s:Label text=\"{{dummy}}\"/>",
        dummy_script(),
        ""
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "{got:?}"
    );
    let got = chains(&format!(
        "{}<s:Label text=\"{{xdata.root.item.name}}\"/><s:Label text=\"{{dummy}}\"/>",
        dummy_script()
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "root@xml:1".to_string()
                ]
            ),
            (1, vec!["dummy@propertyChange:4".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn xml_predicate_identifiers_become_suppressed_or_document_roots() {
    // First identifier suppresses (XML receiver); after the binary
    // operator the watcher list resets, so a document var becomes a
    // written root (`:279-302,609-649`).
    let got = chains(
        "<fx:Script><![CDATA[[Bindable] public var targetName:String = \"one\";]]></fx:Script>\
         <s:Label text=\"{xdata.item.(name==targetName)}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["~suppressed~name:2".to_string()]),
            (0, vec!["targetName@propertyChange:3".to_string()]),
        ],
        "{got:?}"
    );
    let got =
        chains("<s:Label text=\"{xdata.item.(@id=='1')}\"/><s:Label text=\"{xdata.item[@id]}\"/>")
            .expect("eligible");
    // The bracket form parses as an index in the port's slice; the
    // reference rejects `@id` there at AS level, so only the
    // predicate binding's shape is asserted here via contains.
    assert!(
        got.contains(&(0, vec!["~suppressed~id:2".to_string()])),
        "predicate attr root: {got:?}"
    );
}

#[test]
fn xml_index_suffixes_consume_literal_and_resolve_identifier_roots() {
    let got = chains(&format!(
        "{}<s:Label text=\"{{xdata.item[0]}}\"/><s:Label text=\"{{dummy}}\"/>",
        dummy_script()
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "literal index orphan: {got:?}"
    );
    let got = chains(
        "<fx:Script><![CDATA[[Bindable] public var idx:int = 0;]]></fx:Script>\
         <s:Label text=\"{xdata.item[idx]}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["idx@propertyChange:2".to_string()]),
        ],
        "identifier index root: {got:?}"
    );
}

/// Model for predicate-side tests: the document class carries a
/// writable eventless `name` (UIComponent shape) and `String`
/// carries getter-only `length`.
#[derive(Debug)]
struct PredModel;

impl ComponentModel for PredModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(q, "spark.components.Application" | "String")
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Application" => {
                info.properties.insert(
                    "name".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "String" => {
                info.properties.insert(
                    "length".into(),
                    PropertyInfo {
                        type_name: Some("int".into()),
                        writable: false,
                        is_getter: true,
                        ..Default::default()
                    },
                );
                info.methods.insert("toUpperCase".into());
                info.method_return_types
                    .insert("toUpperCase".into(), "String".into());
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains_with_model(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:XML id=\"xdata\"><root id=\"9\">\
         <item id=\"1\"><name>one</name></item></root></fx:XML></fx:Declarations>\
         {body}</s:Application>"
    );
    let doc = parse(&text).unwrap();
    let mut opts = GenOptions::new("", "WatcherXml");
    opts.component_model = Some(Arc::new(PredModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

#[test]
fn xml_qualified_selectors_write_qualified_xml_watcher() {
    let got = chains("<s:Label text=\"{xdata.ns::item}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "xdata@propertyChange:0".to_string(),
                "ns::item@xml:1".to_string()
            ]
        )],
        "{got:?}"
    );
    let got = chains(&format!(
        "{}<s:Label text=\"{{xdata..ns::item.name}}\"/><s:Label text=\"{{dummy}}\"/>",
        dummy_script()
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "ns::item@xml:1".to_string()
                ]
            ),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "deeper token consumes hidden id: {got:?}"
    );
}

#[test]
fn xml_predicate_calls_and_member_sides_walk_fresh_roots() {
    // `(name.toUpperCase()==targetName)`: suppressed `name` root,
    // unwritten FR, written `targetName` root (`:279-302,609-649`).
    let got = chains_with_model(
        "<fx:Script><![CDATA[[Bindable] public var targetName:String = \"one\";]]></fx:Script>\
         <s:Label text=\"{xdata.item.(name.toUpperCase()==targetName)}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["~suppressed~name:2".to_string()]),
            (0, vec!["targetName@propertyChange:4".to_string()]),
        ],
        "{got:?}"
    );
    // `(name.length==3)`: `name` writes effectively (null) under
    // its written `length` child.
    let got =
        chains_with_model("<s:Label text=\"{xdata.item.(name.length==3)}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["name@-:2".to_string(), "length@-:3".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn xml_predicate_dotted_unknown_root_writes_null_chain() {
    // `(foo.bar==targetName)`: `bar` writes null on the unknown
    // receiver, promoting `foo` effective-written
    // (`PropertyWatcher.java:43-62`).
    let got = chains_with_model(
        "<fx:Script><![CDATA[[Bindable] public var targetName:String = \"one\";]]></fx:Script>\
         <s:Label text=\"{xdata.item.(foo.bar==targetName)}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["foo@-:2".to_string(), "bar@-:3".to_string()]),
            (0, vec!["targetName@propertyChange:4".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn xml_predicate_ternary_sides_walk_fresh_roots() {
    // Conditional splits like a binary reset; literal branches
    // create nothing.
    let got = chains_with_model(
        "<fx:Script><![CDATA[[Bindable] public var targetName:String = \"one\";]]></fx:Script>\
         <s:Label text=\"{xdata.item.(name==targetName ? true : false)}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (0, vec!["~suppressed~name:2".to_string()]),
            (0, vec!["targetName@propertyChange:3".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn xml_predicate_member_call_trailing_segment_writes_fr_chain() {
    // `(name.toUpperCase().length==3)`: the member-call result's
    // trailing segment makes the FR write as a parent
    // (`FunctionReturnWatcher.java:43-46`,
    // `DataBindingFirstPassEvaluator.java:1214-1242`).
    let got = chains_with_model("<s:Label text=\"{xdata.item.(name.toUpperCase().length==3)}\"/>")
        .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "xdata@propertyChange:0".to_string(),
                    "item@xml:1".to_string()
                ]
            ),
            (
                0,
                vec![
                    "name@-:2".to_string(),
                    "~toUpperCase~-~-~:3".to_string(),
                    "length@-:4".to_string()
                ]
            ),
        ],
        "{got:?}"
    );
}
