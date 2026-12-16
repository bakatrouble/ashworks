//! Halo-root direct declaration children (MXML 2006): value-node
//! and non-visual component children of a halo document root are
//! declarations, not descriptor content
//! (`DocumentBuilder.defaultPropertyElement` /
//! `nestedDeclaration`, `DocumentBuilder.java:646-664,666-683,
//! 720-723`). They declare typed members and initialize through
//! the declaration factories, so bindings rooted at them resolve
//! (watcher chains eligible) instead of falling back to the
//! skeleton util.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::collections::HashSet;
use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct HaloDeclModel;

fn prop(ty: &str, events: &[&str]) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: events.is_empty(),
        is_getter: !events.is_empty(),
        bindable_events: events.iter().map(|e| (e.to_string(), true)).collect(),
        ..Default::default()
    }
}

impl ComponentModel for HaloDeclModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.core.Application"
                | "mx.core.Repeater"
                | "mx.controls.Label"
                | "mx.formatters.DateFormatter"
                | "mx.formatters.Formatter"
                | "Array"
                | "XML"
                | "Object"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "mx.core.Application" => {
                info.ancestors =
                    HashSet::from(["mx.core.Container".to_string(), "Object".to_string()]);
            }
            "mx.core.Repeater" => {
                info.ancestors =
                    HashSet::from(["mx.core.IUIComponent".to_string(), "Object".to_string()]);
                info.properties
                    .insert("dataProvider".into(), prop("Object", &[]));
                info.properties
                    .insert("currentItem".into(), prop("Object", &["nextRepeaterItem"]));
            }
            "mx.controls.Label" => {
                info.ancestors =
                    HashSet::from(["mx.core.IUIComponent".to_string(), "Object".to_string()]);
                info.properties.insert("text".into(), prop("String", &[]));
            }
            "mx.formatters.DateFormatter" => {
                info.ancestors =
                    HashSet::from(["mx.formatters.Formatter".to_string(), "Object".to_string()]);
                info.properties
                    .insert("formatString".into(), prop("String", &[]));
            }
            "mx.formatters.Formatter" | "Array" | "XML" | "Object" => {
                info.ancestors = HashSet::from(["Object".to_string()]);
            }
            _ => return None,
        }
        Some(info)
    }
}

fn gen_doc(body: &str) -> flex_mxml::r#gen::Generated {
    let text = format!(
        "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\">\
         <mx:Script><![CDATA[[Bindable] public var dummy:String = \"d\";]]></mx:Script>\
         {body}</mx:Application>"
    );
    let doc = parse(&text).unwrap();
    let mut opts = GenOptions::new("", "HaloDecl");
    opts.component_model = Some(Arc::new(HaloDeclModel));
    generate(&doc, &opts).unwrap()
}

#[test]
fn halo_direct_value_children_declare_typed_members() {
    let out = gen_doc(
        "<mx:Array id=\"dp\"><mx:String>a</mx:String></mx:Array>\
         <mx:XML id=\"xdata\"><root><item>hi</item></root></mx:XML>\
         <mx:String id=\"s\">hi</mx:String>\
         <mx:Object id=\"obj\"><mx:foo>bar</mx:foo></mx:Object>\
         <mx:Label id=\"lab\" text=\"{dummy}\"/>",
    );
    for needle in [
        "public var dp : Array;",
        "public var xdata : XML;",
        "public var s : String;",
        "public var obj : Object;",
    ] {
        assert!(out.code.contains(needle), "missing {needle}:\n{}", out.code);
    }
    assert!(
        !out.code.contains("mx.controls.Object"),
        "mx:Object must stay the flash Object literal type:\n{}",
        out.code
    );
}

#[test]
fn halo_direct_httpservice_declares_service_member() {
    let out = gen_doc(
        "<mx:HTTPService id=\"svc\" url=\"http://x\"/>\
         <mx:Label id=\"lab\" text=\"{dummy}\"/>",
    );
    assert!(
        out.code
            .contains("public var svc : mx.rpc.http.mxml.HTTPService;"),
        "direct service child must declare its member:\n{}",
        out.code
    );
}

#[test]
fn halo_direct_nonvisual_component_declares_via_factory() {
    // A non-visual component child (here a formatter) routes to
    // the declaration factory, not the root descriptor.
    let out = gen_doc(
        "<mx:DateFormatter id=\"df\"/>\
         <mx:Label id=\"lab\" text=\"{dummy}\"/>",
    );
    assert!(
        out.code
            .contains("public var df : mx.formatters.DateFormatter;"),
        "formatter member missing:\n{}",
        out.code
    );
    assert!(
        out.code.contains("_HaloDecl_DateFormatter1_i()")
            && out
                .code
                .contains("private function _HaloDecl_DateFormatter1_i()"),
        "declaration factory missing:\n{}",
        out.code
    );
    assert!(
        !out.code.contains("type: mx.formatters.DateFormatter"),
        "formatter must not render as a descriptor entry:\n{}",
        out.code
    );
}

#[test]
fn halo_direct_array_root_repeater_watcher_chains_eligible() {
    // The repeater `dataProvider="{dp}"` binding roots at the
    // id-declared Array member: chains stay eligible (no skeleton
    // fallback) with the repeater item watcher shape.
    let out = gen_doc(
        "<mx:Array id=\"dp\"><mx:String>a</mx:String></mx:Array>\
         <mx:Repeater id=\"rep\" dataProvider=\"{dp}\">\
         <mx:Label text=\"{rep.currentItem}\"/></mx:Repeater>\
         <mx:Label text=\"{dummy}\"/>",
    );
    let chains = out.watcher_chains.expect("chains eligible");
    assert!(
        chains
            .iter()
            .any(|(_, segs)| segs.iter().any(|s| s == "dp@propertyChange:0")),
        "dp root chain missing: {chains:?}"
    );
    assert!(
        chains
            .iter()
            .any(|(_, segs)| segs.iter().any(|s| s == "~repItem~:3")),
        "repeater item segment missing: {chains:?}"
    );
}

#[test]
fn halo_direct_xml_root_watcher_chain_eligible() {
    let out = gen_doc(
        "<mx:XML id=\"xdata\"><root><item>hi</item></root></mx:XML>\
         <mx:Label text=\"{xdata.item}\"/>\
         <mx:Label text=\"{dummy}\"/>",
    );
    let chains = out.watcher_chains.expect("chains eligible");
    assert!(
        chains
            .iter()
            .any(|(_, segs)| segs.iter().any(|s| s == "xdata@propertyChange:0")),
        "xdata root chain missing: {chains:?}"
    );
}
