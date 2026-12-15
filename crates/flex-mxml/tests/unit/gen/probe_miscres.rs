//! Java probe adaptations for `mr-value-probe`:
//! `ArrayElementWatcher.shouldWriteSelf` under an `XMLWatcher`
//! parent (`ArrayElementWatcher.java:40-52`, `XMLWatcher.java`).
//! The probe's `InvalidStateAttributeUsage` arm (includeIn on a
//! language tag) diverges in the port — recorded in
//! `docs/workflow/probe-adaptation.md`.

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn xml_root_watcher_chain_truncates_at_xml_segment() {
    // Java: an `ArrayElementWatcher` whose parent is an `XMLWatcher`
    // has `shouldWriteSelf() == false` (`ArrayElementWatcher.java:
    // 40-52`: parent XML or not-self-writing suppresses the node,
    // and `shouldWriteChildren()` delegates to it), so no
    // array-element watcher is written for a `[index]` under an XML
    // path. The port encodes the same outcome in chain building:
    // XML roots take the root watcher plus one `item@xml` segment,
    // and deeper segments / any `[index]` are re-evaluated by the
    // binding's value closure (`gen/bindings/watchers.rs:144-157`,
    // `sim.rs:224-234` — a bare-literal index still consumes an
    // orphan watcher id, hence the ids 0 and 1 here).
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations>\
         <fx:XML id=\"data\"><root><item>one</item></root></fx:XML>\
         </fx:Declarations>\
         <s:Label text=\"{data.item[0]}\"/>\
         </s:Application>",
    )
    .unwrap();
    let generated = generate(&doc, &GenOptions::new("", "Main")).unwrap();
    assert_eq!(
        generated.watcher_chains,
        Some(vec![(
            0,
            vec![
                "data@propertyChange:0".to_string(),
                "item@xml:1".to_string()
            ],
        )])
    );
}
