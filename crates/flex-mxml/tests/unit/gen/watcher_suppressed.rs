//! Suppressed/getter-only segment resolution (Java `findEvents`
//! suppress and getter-bypass branches, `:921-1043`) and written
//! member `FunctionReturnWatcher`s under suppressed bases
//! (`PropertyWatcher.shouldWriteSelf`, `PropertyWatcher.java:39-62`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct SuppModel;

fn prop(ty: &str, writable: bool, events: &[&str]) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable,
        bindable: !events.is_empty(),
        bindable_events: events.iter().map(|e| ((*e).to_string(), true)).collect(),
        ..Default::default()
    }
}

impl ComponentModel for SuppModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Group"
                | "spark.components.Label"
                | "mx.formatters.NumberFormatter"
                | "String"
                | "flash.system.Capabilities"
                | "mx.core.FlexGlobals"
                | "Helper"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" => {
                info.methods.insert("getStyle".into());
                info.style_methods.insert("getStyle".into());
            }
            "spark.components.Label" => {
                info.properties
                    .insert("text".into(), prop("String", true, &[]));
                info.methods.insert("getStyle".into());
                info.style_methods.insert("getStyle".into());
            }
            // `<mx:NumberFormatter>` resolves via `mx-manifest.xml:113`
            // (`mx.formatters.NumberFormatter`, not the old catch-all).
            "mx.formatters.NumberFormatter" => {
                info.properties
                    .insert("plain".into(), prop("Object", true, &[]));
                info.properties
                    .insert("only".into(), prop("String", false, &[]));
                // Merged instance-getter + static-const twin (the
                // builtin `length` shape): instance resolution must
                // take the getter bypass, not the const suppress.
                let mut both = prop("int", false, &[]);
                both.is_const = true;
                both.is_static = true;
                both.is_getter = true;
                info.properties.insert("both".into(), both);
            }
            "String" => {
                info.properties
                    .insert("length".into(), prop("int", false, &[]));
            }
            "flash.system.Capabilities" => {
                let mut version = prop("String", false, &[]);
                version.is_static = true;
                info.properties.insert("version".into(), version);
            }
            "mx.core.FlexGlobals" => {
                let mut app = prop("Object", true, &[]);
                app.is_static = true;
                info.properties.insert("topLevelApplication".into(), app);
            }
            // Sibling-defined class view (driver harvest shape).
            "Helper" => {
                info.properties
                    .insert("text".into(), prop("String", true, &["propertyChange"]));
                let mut my_static = prop("String", false, &[]);
                my_static.is_static = true;
                my_static.is_getter = true;
                info.properties.insert("myStatic".into(), my_static);
                info.methods.insert("getStr".into());
                info.method_return_types
                    .insert("getStr".into(), "String".into());
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains(doc_text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", "WatcherSupp");
    opts.component_model = Some(Arc::new(SuppModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

const HEAD: &str = "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
     xmlns:s=\"library://ns.adobe.com/flex/spark\" \
     xmlns:mx=\"library://ns.adobe.com/flex/mx\">";

#[test]
fn writable_eventless_segment_suppresses_but_getter_only_writes_null() {
    // `Label.text` (getter+setter, no events) suppresses; the
    // getter-only `only` writes with null events.
    let got = chains(
        &format!(
            "{HEAD}<fx:Declarations><s:Label id=\"myLab\"/><mx:NumberFormatter id=\"fmt\"/></fx:Declarations>\
             <s:Label text=\"{{myLab.text}}\"/><s:Label text=\"{{fmt.only}}\"/></s:Group>"
        ),
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "myLab@propertyChange:0".to_string(),
                    "~suppressed~text:1".to_string()
                ]
            ),
            (
                1,
                vec!["fmt@propertyChange:2".to_string(), "only@-:3".to_string()]
            ),
        ],
        "{got:?}"
    );
}

#[test]
fn merged_const_getter_twin_writes_null_on_instance_receiver() {
    let got = chains(&format!(
        "{HEAD}<fx:Declarations><mx:NumberFormatter id=\"fmt\"/></fx:Declarations>\
             <s:Label text=\"{{fmt.both}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec!["fmt@propertyChange:0".to_string(), "both@-:1".to_string()]
        )],
        "getter bypass beats merged const flag: {got:?}"
    );
}

#[test]
fn suppressed_middle_segment_writes_when_descendant_writes() {
    let got = chains(&format!(
        "{HEAD}<fx:Declarations><mx:NumberFormatter id=\"fmt\"/></fx:Declarations>\
             <s:Label text=\"{{fmt.plain.value}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "fmt@propertyChange:0".to_string(),
                "plain@-:1".to_string(),
                "value@-:2".to_string()
            ]
        )],
        "suppressed-but-effective middle segment: {got:?}"
    );
}

#[test]
fn object_receiver_segment_writes_null_events() {
    let got = chains(&format!(
        "{HEAD}<fx:Script><![CDATA[[Bindable] public var obj:Object;]]></fx:Script>\
             <s:Label text=\"{{obj.foo}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec!["obj@propertyChange:0".to_string(), "foo@-:1".to_string()]
        )],
        "{got:?}"
    );
}

#[test]
fn suppressed_root_member_style_call_writes_parent_and_fr() {
    let got = chains(&format!(
        "{HEAD}<fx:Script><![CDATA[
             import spark.components.Label;
             public var plainLab:Label;
             ]]></fx:Script>\
             <s:Label text=\"{{plainLab.getStyle('color')}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "plainLab@-:0".to_string(),
                "~getStyle~-~s~\"color\":1".to_string()
            ]
        )],
        "suppressed-parent FR chain: {got:?}"
    );
}

#[test]
fn getter_only_and_writable_statics_without_events() {
    let got = chains(&format!(
        "{HEAD}<fx:Script><![CDATA[
             import flash.system.Capabilities;
             import mx.core.FlexGlobals;
             public static function get myStatic():String {{ return \"x\"; }}
             ]]></fx:Script>\
             <s:Label text=\"{{Capabilities.version}}\"/>\
             <s:Label text=\"{{FlexGlobals.topLevelApplication}}\"/>\
             <s:Label text=\"{{myStatic}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert!(
        got.contains(&(
            0,
            vec!["$flash\u{1}system\u{1}Capabilities~version@-:0".to_string()]
        )),
        "getter-only imported static writes null: {got:?}"
    );
    assert!(
        got.contains(&(
            1,
            vec!["~suppressed~mx\u{1}core\u{1}FlexGlobals\u{1}topLevelApplication:1".to_string()]
        )),
        "writable eventless static suppresses: {got:?}"
    );
    assert!(
        got.contains(&(2, vec!["$WatcherSupp~myStatic@-:2".to_string()])),
        "document static getter writes null with doc class: {got:?}"
    );
}

#[test]
fn sibling_class_receivers_resolve_through_model() {
    // A sibling-defined class view (driver harvest): member chain,
    // call-result trailing, and a static leaf all resolve on it.
    let got = chains(&format!(
        "{HEAD}<fx:Script><![CDATA[
             import Helper;
             [Bindable] public var helper:Helper;
             ]]></fx:Script>\
             <s:Label text=\"{{helper.text}}\"/><s:Label text=\"{{helper.getStr().length}}\"/>\
             <s:Label text=\"{{Helper.myStatic}}\"/></s:Group>"
    ))
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (
                0,
                vec![
                    "helper@propertyChange:0".to_string(),
                    "text@propertyChange:1".to_string()
                ]
            ),
            (
                1,
                vec![
                    "helper@propertyChange:0".to_string(),
                    "~getStr~-~-~:2".to_string(),
                    "length@-:3".to_string()
                ]
            ),
            (2, vec!["$Helper~myStatic@-:4".to_string()]),
        ],
        "{got:?}"
    );
}
