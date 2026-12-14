//! Renderer watcher presence comes from the bindings generation
//! event (`DataBindingExtension.java:153-160`), never from emitted
//! text: a literal `WatcherSetupUtil` string with no bindings does
//! not mark the companion, and a real binding does.

use flex_mxml::{GenOptions, generate, parse};

fn renderer_unit(label_attr: &str) -> flex_mxml::r#gen::GeneratedUnit {
    let src = format!(
        "<s:Application xmlns=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:fx=\"http://ns.adobe.com/mxml/2009\">\
         <s:List><s:itemRenderer><fx:Component>\
         <s:ItemRenderer><s:Label {label_attr}/></s:ItemRenderer>\
         </fx:Component></s:itemRenderer></s:List></s:Application>"
    );
    let doc = parse(&src).expect("renderer document parses");
    let generated = generate(&doc, &GenOptions::new("", "Host")).expect("document generates");
    generated
        .extra_units
        .into_iter()
        .next()
        .expect("inline renderer companion unit")
}

#[test]
fn literal_watcher_name_without_bindings_is_not_a_watcher() {
    // The generated renderer code carries the literal string
    // `WatcherSetupUtil` (a label value), but no binding exists, so
    // Java generates no watcher companion for it.
    let unit = renderer_unit("text=\"WatcherSetupUtil\"");
    assert!(unit.code.contains("WatcherSetupUtil"), "literal present");
    assert!(!unit.watcher, "no bindings, no watcher companion");
    assert_eq!(unit.watcher_chains, None);
}

#[test]
fn binding_marks_renderer_as_watcher() {
    let unit = renderer_unit("text=\"{data}\"");
    assert!(unit.watcher, "binding present, watcher companion needed");
}
