//! AbstractService operation watchers (Java
//! `DataBindingFirstPassEvaluator.findEvents` operation branch,
//! `:888-891,1014-1017`): an unresolved segment on an
//! `AbstractService` subclass receiver becomes an operation
//! watcher carrying the class-level `operationsChange` event; its
//! child takes `resultForBinding`; deeper segments return to the
//! service receiver type (`getRef` fallback, `:1054-1099`).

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
struct OpsModel;

fn prop(ty: &str, events: &[&str]) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: true,
        bindable: !events.is_empty(),
        bindable_events: events.iter().map(|e| ((*e).to_string(), true)).collect(),
        ..Default::default()
    }
}

impl ComponentModel for OpsModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Group"
                | "spark.components.Label"
                | "mx.rpc.remoting.mxml.RemoteObject"
                | "mx.rpc.AbstractService"
                | "mx.rpc.http.mxml.HTTPService"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Group" => {}
            "spark.components.Label" => {
                info.properties.insert("text".into(), prop("String", &[]));
            }
            "mx.rpc.remoting.mxml.RemoteObject" => {
                // `AbstractService.as:78` `[Bindable(event="operationsChange")]`.
                info.class_bindable_events = vec![("operationsChange".to_string(), true)];
                info.ancestors = HashSet::from([
                    "mx.rpc.AbstractService".to_string(),
                    "mx.rpc.remoting.RemoteObject".to_string(),
                ]);
                info.properties
                    .insert("destination".into(), prop("String", &[]));
                // The merged inherited `Object.length` static
                // const every live class view carries: Java's
                // const branch ignores it (`findEvents` Object
                // length exception, `:921-945`).
                let mut length = prop("int", &[]);
                length.is_const = true;
                length.is_static = true;
                info.properties.insert("length".into(), length);
            }
            "mx.rpc.AbstractService" => {
                info.class_bindable_events = vec![("operationsChange".to_string(), true)];
            }
            "mx.rpc.http.mxml.HTTPService" => {
                // `HTTPService.lastResult` carries its own
                // `[Bindable("resultForBinding")]` getter
                // (`HTTPService.as:782`); no class-level events.
                info.properties.insert("url".into(), prop("String", &[]));
                let mut last = prop("Object", &["resultForBinding"]);
                last.writable = false;
                info.properties.insert("lastResult".into(), last);
            }
            _ => return None,
        }
        Some(info)
    }
}

fn chains(doc_text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", "WatcherOps");
    opts.component_model = Some(Arc::new(OpsModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

#[test]
fn service_operation_chain_alternates_operation_and_result_events() {
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations><mx:RemoteObject id=\"svc\" destination=\"x\">\
         <mx:method name=\"getFoo\"/></mx:RemoteObject></fx:Declarations>\
         <s:Label text=\"{svc.getFoo.lastResult.data.sub}\"/>\
         </s:Group>",
    )
    .expect("chains eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "svc@propertyChange:0".to_string(),
                "getFoo@operationsChange:1".to_string(),
                "lastResult@resultForBinding:2".to_string(),
                "data@operationsChange:3".to_string(),
                "sub@resultForBinding:4".to_string(),
            ]
        )],
        "operation chain: {got:?}"
    );
}

#[test]
fn abstract_service_script_var_operation_chain() {
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[
         import mx.rpc.AbstractService;
         [Bindable] public var svc:AbstractService;
         ]]></fx:Script>\
         <s:Label text=\"{svc.lastResult.data}\"/>\
         </s:Group>",
    )
    .expect("chains eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "svc@propertyChange:0".to_string(),
                "lastResult@operationsChange:1".to_string(),
                "data@resultForBinding:2".to_string(),
            ]
        )],
        "abstract service var chain: {got:?}"
    );
}

#[test]
fn operation_result_after_index_resolves_on_service_type() {
    // After `[0]` the receiver type is still the service type
    // (`getRef` fallback, `:1054-1099`), so the trailing segment
    // is another operation watcher.
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations><mx:RemoteObject id=\"svc\" destination=\"x\">\
         <mx:method name=\"getFoo\"/></mx:RemoteObject></fx:Declarations>\
         <s:Label text=\"{svc.getFoo.lastResult[0].length}\"/>\
         </s:Group>",
    )
    .expect("chains eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "svc@propertyChange:0".to_string(),
                "getFoo@operationsChange:1".to_string(),
                "lastResult@resultForBinding:2".to_string(),
                "[0]:3".to_string(),
                "length@operationsChange:5".to_string(),
            ]
        )],
        "literal orphan consumes id 4: {got:?}"
    );
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations><mx:HTTPService id=\"svc\" url=\"http://x\"/></fx:Declarations>\
         <s:Label text=\"{svc.lastResult[0].length}\"/>\
         </s:Group>",
    )
    .expect("chains eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "svc@propertyChange:0".to_string(),
                "lastResult@resultForBinding:1".to_string(),
                "[0]:2".to_string(),
                "length@-:4".to_string(),
            ]
        )],
        "Object element type writes null events: {got:?}"
    );
}

#[test]
fn http_service_last_result_keeps_its_own_bindable_event() {
    let got = chains(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Declarations><mx:HTTPService id=\"svc\" url=\"http://x\"/></fx:Declarations>\
         <s:Label text=\"{svc.lastResult}\"/>\
         </s:Group>",
    )
    .expect("chains eligible");
    assert_eq!(
        got,
        vec![(
            0,
            vec![
                "svc@propertyChange:0".to_string(),
                "lastResult@resultForBinding:1".to_string(),
            ]
        )],
        "http service chain: {got:?}"
    );
}
