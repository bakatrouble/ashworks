//! Repeater `currentItem`/`currentIndex` watcher shapes at the
//! watcher-slice level (Java `setupRepeaterWatchers`,
//! `DataBindingFirstPassEvaluator.java:1245-1296`): the repeater
//! root, a null-events `dataProvider` child, and a fresh
//! `RepeaterItemWatcher` per binding, with deeper segments null
//! under the item watcher. `currentIndex` writes nothing and
//! consumes three orphan array-element watcher ids.
//!
//! Destination-aware since the repeater main-codegen lane: the
//! repeater shape only applies while the destination sits inside
//! that repeater (`BindingExpression.getRepeaterLevel`,
//! `:766-792`); outside destinations walk the plain property
//! chain (`currentItem`/`currentIndex` carry the repeater's
//! `nextRepeaterItem` bindable events, `Repeater.as:318,345`).
//! Plain roots created at destination level > 1 are
//! `RepeaterComponentWatcher`s (`watchRootProperty`, `:1549-1555`),
//! encoded `~repComp~…`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct RepWatchModel;

fn prop(ty: &str, events: &[&str]) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(ty.to_string()),
        writable: events.is_empty(),
        is_getter: !events.is_empty(),
        bindable_events: events.iter().map(|e| (e.to_string(), true)).collect(),
        ..Default::default()
    }
}

impl ComponentModel for RepWatchModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.core.Repeater"
                | "flash.system.Capabilities"
                | "mx.controls.Label"
                | "mx.containers.VBox"
                | "mx.containers.HBox"
                | "spark.components.Group"
                | "spark.components.Label"
                | "String"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "mx.core.Repeater" => {
                info.properties
                    .insert("dataProvider".into(), prop("Object", &[]));
                info.properties
                    .insert("currentItem".into(), prop("Object", &["nextRepeaterItem"]));
                info.properties
                    .insert("currentIndex".into(), prop("int", &["nextRepeaterItem"]));
            }
            "flash.system.Capabilities" => {
                info.properties.insert(
                    "version".into(),
                    PropertyInfo {
                        type_name: Some("String".to_string()),
                        is_getter: true,
                        is_static: true,
                        ..Default::default()
                    },
                );
            }
            "mx.controls.Label" | "spark.components.Label" => {
                info.properties.insert("text".into(), prop("String", &[]));
            }
            "mx.containers.VBox" | "mx.containers.HBox" => {
                info.ancestors.insert("mx.core.IContainer".to_string());
            }
            "String" => {
                info.properties.insert(
                    "length".into(),
                    PropertyInfo {
                        type_name: Some("int".to_string()),
                        writable: false,
                        is_getter: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Group" => {}
            _ => return None,
        }
        Some(info)
    }
}

fn gen_chains(text: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(text).unwrap();
    let mut opts = GenOptions::new("", "WatcherRep");
    opts.component_model = Some(Arc::new(RepWatchModel));
    generate(&doc, &opts).unwrap().watcher_chains
}

/// Declarations-repeater document: bound labels sit *outside* the
/// repeater.
fn chains(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    gen_chains(&format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[
         [Bindable] public var dp:Array = [\"a\"];
         [Bindable] public var dummy:String = \"d\";
         ]]></fx:Script>\
         <fx:Declarations><mx:Repeater id=\"rep\" dataProvider=\"{{dp}}\"/></fx:Declarations>\
         {body}</s:Group>"
    ))
}

/// Visual-repeater document: the caller supplies the full
/// `mx:VBox` subtree (labels inside repeaters have repeater
/// destinations).
fn visual_chains(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    gen_chains(&format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[
         import flash.system.Capabilities;
         [Bindable] public var dp:Array = [\"a\"];
         [Bindable] public var groups:Array = [\"g\"];
         [Bindable] public var dummy:String = \"d\";
         ]]></fx:Script>\
         {body}</s:Group>"
    ))
}

#[test]
fn current_item_chain_is_rep_dataprovider_item_then_null_segments() {
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"rep\" dataProvider=\"{dp}\">\
         <mx:Label text=\"{rep.currentItem.name}\"/></mx:Repeater>\
         <mx:Label text=\"{dummy}\"/></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "rep@propertyChange:1".to_string(),
                    "dataProvider@-:2".to_string(),
                    "~repItem~:3".to_string(),
                    "name@-:4".to_string(),
                ]
            ),
            (2, vec!["dummy@propertyChange:5".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn current_index_writes_nothing_and_consumes_three_ids() {
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"rep\" dataProvider=\"{dp}\">\
         <mx:Label text=\"{rep.currentIndex}\"/></mx:Repeater>\
         <mx:Label text=\"{dummy}\"/></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (2, vec!["dummy@propertyChange:4".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn outside_destination_walks_plain_current_item_chain() {
    // Destination level 0: `getRepeaterLevel("rep")` is -1
    // (`BindingExpression.java:766-792`), so the source is a plain
    // chain whose `currentItem` segment carries the repeater's
    // `nextRepeaterItem` events and whose deeper segment resolves
    // on `Object` (null events).
    let got = chains(
        "<s:Label text=\"{rep.currentItem}\"/><s:Label text=\"{rep.currentItem.name}\"/>\
         <s:Label text=\"{dummy}\"/>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "rep@propertyChange:1".to_string(),
                    "currentItem@nextRepeaterItem:2".to_string(),
                ]
            ),
            (
                2,
                vec![
                    "rep@propertyChange:1".to_string(),
                    "currentItem@nextRepeaterItem:2".to_string(),
                    "name@-:3".to_string(),
                ]
            ),
            (3, vec!["dummy@propertyChange:4".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn outside_destination_current_index_is_plain_chain() {
    let got = chains("<s:Label text=\"{rep.currentIndex}\"/><s:Label text=\"{dummy}\"/>")
        .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "rep@propertyChange:1".to_string(),
                    "currentIndex@nextRepeaterItem:2".to_string(),
                ]
            ),
            (2, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn nested_destination_level_roots_are_repeater_component_watchers() {
    // `watchRootProperty` (`:1549-1555`): roots first created by a
    // binding whose destination level exceeds one (`inner` at
    // level 2, `dummy` bound into level 2) are
    // `RepeaterComponentWatcher`s; `outer` (destination `inner`,
    // level 1) stays a plain `PropertyWatcher`.
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"outer\" dataProvider=\"{groups}\">\
         <mx:HBox><mx:Repeater id=\"inner\" dataProvider=\"{outer.currentItem.items}\">\
         <mx:Label text=\"{inner.currentItem}\"/><mx:Label text=\"{dummy}\"/>\
         </mx:Repeater></mx:HBox></mx:Repeater></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["groups@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "outer@propertyChange:1".to_string(),
                    "dataProvider@-:2".to_string(),
                    "~repItem~:3".to_string(),
                    "items@-:4".to_string(),
                ]
            ),
            (
                2,
                vec![
                    "~repComp~inner@propertyChange:5".to_string(),
                    "dataProvider@-:6".to_string(),
                    "~repItem~:7".to_string(),
                ]
            ),
            (3, vec!["~repComp~dummy@propertyChange:8".to_string()]),
        ],
        "{got:?}"
    );
}

#[test]
fn static_root_at_nested_destination_is_repeater_component_watcher() {
    // `watchRootProperty` creates the root watcher before
    // `findEvents` marks it static (`:1549-1561,166-173`): at
    // destination level > 1 the static leaf encodes as a
    // repeater-component root carrying its class, so the emitter
    // writes `RepeaterComponentWatcher` with the class bottom
    // instead of `StaticPropertyWatcher`.
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"outer\" dataProvider=\"{groups}\">\
         <mx:HBox><mx:Repeater id=\"inner\" dataProvider=\"{outer.currentItem.items}\">\
         <mx:Label text=\"{Capabilities.version}\"/>\
         </mx:Repeater></mx:HBox></mx:Repeater></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["groups@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "outer@propertyChange:1".to_string(),
                    "dataProvider@-:2".to_string(),
                    "~repItem~:3".to_string(),
                    "items@-:4".to_string(),
                ]
            ),
            (
                2,
                vec!["~repComp~version@-~flash\u{1}system\u{1}Capabilities:5".to_string()]
            ),
        ],
        "{got:?}"
    );
}

#[test]
fn repeater_child_member_root_resolves_segments_on_array() {
    // An explicit-id child inside a repeater declares as `Array`
    // in the document class (`InitializedPropertyDeclaration.
    // java:57`); a sibling binding rooted at it resolves deeper
    // segments on `Array`, where `text` suppresses
    // (`findEvents` `:1018-1043`) — the id is consumed, nothing
    // is written for the segment.
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"rep\" dataProvider=\"{dp}\">\
         <mx:Label id=\"first\" text=\"x\"/><mx:Label text=\"{first.text}\"/>\
         </mx:Repeater></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "first@propertyChange:1".to_string(),
                    "~suppressed~text:2".to_string(),
                ]
            ),
        ],
        "{got:?}"
    );
}

#[test]
fn cast_of_current_item_inside_repeater_walks_repeater_watchers() {
    let got = visual_chains(
        "<mx:VBox><mx:Repeater id=\"rep\" dataProvider=\"{dp}\">\
         <mx:Label text=\"{String(rep.currentItem).length}\"/></mx:Repeater>\
         <mx:Label text=\"{dummy}\"/></mx:VBox>",
    )
    .expect("eligible");
    assert_eq!(
        got,
        vec![
            (0, vec!["dp@propertyChange:0".to_string()]),
            (
                1,
                vec![
                    "rep@propertyChange:1".to_string(),
                    "dataProvider@-:2".to_string(),
                    "~repItem~:3".to_string(),
                    "length@-:4".to_string(),
                ]
            ),
            (2, vec!["dummy@propertyChange:5".to_string()]),
        ],
        "{got:?}"
    );
}
