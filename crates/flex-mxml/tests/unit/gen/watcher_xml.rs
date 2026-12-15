//! XML/E4X watcher paths: descendant access, `@attribute`
//! selectors, filter predicates, and index suffixes (Java
//! `DataBindingFirstPassEvaluator` XML handling, `:579-649`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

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
