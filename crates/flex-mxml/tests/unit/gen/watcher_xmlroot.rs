//! Script-var XML roots: a suppressed root writes itself
//! (null events) under a written `XMLWatcher` child
//! (`PropertyWatcher.java:39-62`); bare suppressed roots stay
//! silent but consume their id.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::{GenOptions, generate, parse};

/// A plain (non-`[Bindable]`) script XML var suppresses alone
/// but writes itself with null events under a written
/// `XMLWatcher` child (`PropertyWatcher.java:39-62`).
#[test]
fn xml_script_var_root_writes_effectively_under_xml_child() {
    let script = "<fx:Script><![CDATA[\
        [Bindable] public var dummy:String = \"d\";\
        public var xdata:XML = <x/>;\
        ]]></fx:Script>";
    let chains_for = |expr: &str| {
        let text = format!(
            "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
             xmlns:s=\"library://ns.adobe.com/flex/spark\">{script}\
             <s:Label text=\"{{{expr}}}\"/><s:Label text=\"{{dummy}}\"/></s:Application>"
        );
        let doc = parse(&text).unwrap();
        generate(&doc, &GenOptions::new("", "WatcherXml"))
            .unwrap()
            .watcher_chains
            .expect("eligible")
    };
    assert_eq!(
        chains_for("xdata.item"),
        vec![
            (0, vec!["xdata@-:0".to_string(), "item@xml:1".to_string()]),
            (1, vec!["dummy@propertyChange:2".to_string()]),
        ]
    );
    assert_eq!(
        chains_for("xdata"),
        vec![
            (0, vec!["~suppressed~xdata:0".to_string()]),
            (1, vec!["dummy@propertyChange:1".to_string()]),
        ],
        "bare suppressed root consumes its id silently"
    );
    assert_eq!(
        chains_for("xdata.item[0]"),
        vec![
            (0, vec!["xdata@-:0".to_string(), "item@xml:1".to_string()]),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "literal index orphan consumes id 2"
    );
    // Invoke segments (`children()`, `text()`): the FR watcher
    // consumes an id but never writes on an XML receiver
    // (`InvokeNode` `:579-597`); the root stays suppressed under
    // `children()` alone, written under `item`.
    assert_eq!(
        chains_for("xdata.children()[0]"),
        vec![
            (0, vec!["~suppressed~xdata:0".to_string()]),
            (1, vec!["dummy@propertyChange:3".to_string()]),
        ],
        "FR id 1 and literal orphan id 2 consumed silently"
    );
    assert_eq!(
        chains_for("xdata.item[0].text()"),
        vec![
            (0, vec!["xdata@-:0".to_string(), "item@xml:1".to_string()]),
            (1, vec!["dummy@propertyChange:4".to_string()]),
        ],
        "literal orphan id 2 and FR id 3 consumed silently"
    );
}
