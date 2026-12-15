//! Repeater `currentItem`/`currentIndex` watcher shapes at the
//! watcher-slice level (Java `setupRepeaterWatchers`,
//! `DataBindingFirstPassEvaluator.java:1245-1296`): the repeater
//! root, a null-events `dataProvider` child, and a fresh
//! `RepeaterItemWatcher` per binding, with deeper segments null
//! under the item watcher. `currentIndex` writes nothing and
//! consumes three orphan array-element watcher ids.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::{GenOptions, generate, parse};

fn chains(body: &str) -> Option<Vec<(usize, Vec<String>)>> {
    let text = format!(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[
         [Bindable] public var dp:Array = [\"a\"];
         [Bindable] public var dummy:String = \"d\";
         ]]></fx:Script>\
         <fx:Declarations><mx:Repeater id=\"rep\" dataProvider=\"{{dp}}\"/></fx:Declarations>\
         {body}</s:Group>"
    );
    let doc = parse(&text).unwrap();
    generate(&doc, &GenOptions::new("", "WatcherRep"))
        .unwrap()
        .watcher_chains
}

#[test]
fn current_item_chain_is_rep_dataprovider_item_then_null_segments() {
    let got = chains("<s:Label text=\"{rep.currentItem.name}\"/><s:Label text=\"{dummy}\"/>")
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
    let got = chains("<s:Label text=\"{rep.currentIndex}\"/><s:Label text=\"{dummy}\"/>")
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
