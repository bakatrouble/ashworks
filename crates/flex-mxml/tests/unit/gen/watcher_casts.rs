//! Cast primaries and call-result member access (Java
//! `CallExpressionNode` cast branch `:304-357`, `as` binary
//! `:279-302`): casts create no `FunctionReturnWatcher`, trailing
//! segments resolve on the cast type, and a trailing segment on a
//! plain call result makes the FR watcher write as a parent.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct CastModel;

impl ComponentModel for CastModel {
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
                info.methods.insert("getStyle".into());
                info.style_methods.insert("getStyle".into());
            }
            "String" => {
                info.properties.insert(
                    "length".into(),
                    PropertyInfo {
                        type_name: Some("int".into()),
                        writable: false,
                        ..Default::default()
                    },
                );
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let text = format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[
         import spark.components.Label;
         [Bindable] public var myLab:Label;
         [Bindable] public var obj:Object;
         [Bindable] public var baseStr:String = \"abc\";
         [Bindable] public var dummy:String = \"d\";
         public function getStr(v:Object):String {{ return String(v); }}
         ]]></fx:Script>\
         {body}</s:Group>"
    );
    let doc = parse(&text).unwrap();
    let mut opts = GenOptions::new("", "WatcherCasts");
    opts.component_model = Some(Arc::new(CastModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

#[test]
fn call_cast_creates_no_function_return_watcher() {
    let got =
        chains("<s:Label text=\"{Label(myLab)}\"/><s:Label text=\"{dummy}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["myLab@propertyChange:0".to_string()]),
            (1, vec!["dummy@propertyChange:1".to_string()]),
        ],
        "standalone cast consumes no FR id: {got:?}"
    );
}

#[test]
fn cast_trailing_segments_resolve_on_the_cast_type() {
    let got = chains("<s:Label text=\"{Label(myLab).text}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "myLab@propertyChange:0".to_string(),
                "~suppressed~text:1".to_string()
            ]
        )],
        "call-cast trailing: {got:?}"
    );
    let got = chains("<s:Label text=\"{(obj as Label).text}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "obj@propertyChange:0".to_string(),
                "~suppressed~text:1".to_string()
            ]
        )],
        "as-cast trailing: {got:?}"
    );
    let got = chains("<s:Label text=\"{(obj as String).length}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec!["obj@propertyChange:0".to_string(), "length@-:1".to_string()]
        )],
        "as-cast getter-only trailing: {got:?}"
    );
}

#[test]
fn member_call_on_cast_result_is_child_of_inner_chain() {
    let got = chains("<s:Label text=\"{(obj as Label).getStyle('color')}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "obj@propertyChange:0".to_string(),
                "~getStyle~-~s~\"color\":1".to_string()
            ]
        )],
        "{got:?}"
    );
}

#[test]
fn call_result_trailing_segment_makes_fr_write_as_parent() {
    let got = chains("<s:Label text=\"{getStr(baseStr).length}\"/>").expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "~getStr~-~-~target\u{1}baseStr:0".to_string(),
                    "length@-:2".to_string()
                ]
            ),
            (0, vec!["baseStr@propertyChange:1".to_string()]),
        ],
        "FR(0) -> arg(1) -> trailing(2): {got:?}"
    );
}
