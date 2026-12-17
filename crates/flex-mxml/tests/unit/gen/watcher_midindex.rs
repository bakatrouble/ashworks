//! Mid-path `[index]` accesses (`items[0].length`): the index is
//! a `GetExpressionNode` wherever it sits
//! (`DataBindingFirstPassEvaluator.java:531-567`): an
//! `ArrayElementWatcher` per index, an orphan per bare-literal
//! index (`LiteralNumberNode` `:599-607`), index-expression
//! roots after the AE watcher, and following segments suppress
//! on the unknown `Array` element type.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct MidIndexModel;

impl ComponentModel for MidIndexModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Group" | "spark.components.Label" | "String"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" => {}
            "spark.components.Label" => {
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "String" => {
                let mut length = PropertyInfo {
                    type_name: Some("int".into()),
                    writable: false,
                    ..Default::default()
                };
                length.is_getter = true;
                info.properties.insert("length".into(), length);
            }
            _ => return None,
        }
        Some(info)
    }
}

const SCRIPT: &str = "<fx:Script><![CDATA[\
    [Bindable] public var dummy:String = \"d\";\
    [Bindable] public var aStr:String = \"a\";\
    [Bindable] public var count:int = 0;\
    [Bindable] public var items:Array = [];\
    public function getStr(s:String):String { return s; }\
    ]]></fx:Script>";

fn chains(expr: &str) -> Vec<(usize, Vec<String>)> {
    let text = format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">{SCRIPT}\
         <s:Label text=\"{{{expr}}}\"/><s:Label text=\"{{dummy}}\"/></s:Group>"
    );
    let doc = parse(&text).unwrap();
    let mut opts = GenOptions::new("", "WatcherMidIndex");
    opts.component_model = Some(Arc::new(MidIndexModel));
    generate(&doc, &opts)
        .unwrap()
        .watcher_chains
        .expect("eligible")
}

fn seg(s: &str) -> String {
    s.to_string()
}

#[test]
fn mid_index_literal_consumes_orphan_and_suppresses_trailing_segment() {
    assert_eq!(
        chains("items[0].length"),
        vec![
            (
                0,
                vec![
                    seg("items@propertyChange:0"),
                    seg("[0]:1"),
                    seg("~suppressed~length:3"),
                ]
            ),
            (1, vec![seg("dummy@propertyChange:4")]),
        ]
    );
}

#[test]
fn mid_index_identifier_expression_becomes_root_after_ae() {
    assert_eq!(
        chains("items[count].length"),
        vec![
            (
                0,
                vec![
                    seg("items@propertyChange:0"),
                    seg("[count]:1"),
                    seg("~suppressed~length:3"),
                ]
            ),
            (0, vec![seg("count@propertyChange:2")]),
            (1, vec![seg("dummy@propertyChange:4")]),
        ]
    );
}

#[test]
fn mid_index_dotted_expression_chains_after_ae() {
    assert_eq!(
        chains("items[aStr.length].length"),
        vec![
            (
                0,
                vec![
                    seg("items@propertyChange:0"),
                    seg("[aStr\u{1}length]:1"),
                    seg("~suppressed~length:4"),
                ]
            ),
            (0, vec![seg("aStr@propertyChange:2"), seg("length@-:3")]),
            (1, vec![seg("dummy@propertyChange:5")]),
        ]
    );
}

#[test]
fn consecutive_indexes_each_create_ae_and_orphan() {
    assert_eq!(
        chains("items[0][1]"),
        vec![
            (
                0,
                vec![seg("items@propertyChange:0"), seg("[0]:1"), seg("[1]:3"),]
            ),
            (1, vec![seg("dummy@propertyChange:5")]),
        ]
    );
}

#[test]
fn mid_index_inside_call_argument_and_this_prefix() {
    assert_eq!(
        chains("getStr(items[0].length)"),
        vec![
            (
                0,
                vec![
                    seg("items@propertyChange:1"),
                    seg("[0]:2"),
                    seg("~suppressed~length:4"),
                ]
            ),
            (1, vec![seg("dummy@propertyChange:5")]),
        ],
        "unwritten FR consumes id 0"
    );
    assert_eq!(
        chains("this.items[0].length"),
        vec![
            (
                0,
                vec![
                    seg("items@propertyChange:0"),
                    seg("[0]:1"),
                    seg("~suppressed~length:3"),
                ]
            ),
            (1, vec![seg("dummy@propertyChange:4")]),
        ]
    );
}
