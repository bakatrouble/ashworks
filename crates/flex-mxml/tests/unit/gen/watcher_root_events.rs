//! Root-segment watcher events: Java `DataBindingFirstPassEvaluator`
//! `findEvents` resolves the watched property's `[Bindable]` metadata
//! on the document class (`addBindables`/`getEventName`: the
//! `event=` attribute or sole positional parameter, else the
//! `propertyChange` default) instead of always emitting
//! `propertyChange`. Here the root properties are inherited from the
//! document's base class, so they arrive through the component model
//! (the SWC trait harvest in `flex-compiler-core`); a script
//! `[Bindable(event=…)]` var takes the same path.

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

/// Synthetic model: the application base declares `currentItem` with
/// a declared bindable event and `plainThing` with the bare
/// `[Bindable]` default `propertyChange` (what
/// `bindable_events_of` harvests for a plain `[Bindable]` trait).
#[derive(Debug)]
struct RootPropModel;

impl ComponentModel for RootPropModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(q, "spark.components.Application" | "spark.components.Label")
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Application" => {
                info.properties.insert(
                    "currentItem".into(),
                    PropertyInfo {
                        type_name: Some("Object".into()),
                        writable: true,
                        bindable: true,
                        bindable_events: vec![("itemChanged".to_string(), true)],
                        ..Default::default()
                    },
                );
                info.properties.insert(
                    "plainThing".into(),
                    PropertyInfo {
                        type_name: Some("Object".into()),
                        writable: true,
                        bindable: true,
                        bindable_events: vec![("propertyChange".to_string(), true)],
                        ..Default::default()
                    },
                );
            }
            "spark.components.Label" => {
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            _ => return None,
        }
        Some(info)
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]
fn binding_chains(doc_text: &str, with_model: bool) -> Option<Vec<(usize, Vec<String>)>> {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", "WatcherRoot");
    if with_model {
        opts.component_model = Some(Arc::new(RootPropModel));
    }
    generate(&doc, &opts).unwrap().watcher_chains
}

#[test]
fn root_property_bindable_event_is_watched() {
    // A declared `[Bindable(event=…)]` root property resolves to its
    // event; a plain `[Bindable]` root property resolves to the
    // `propertyChange` default. Both pin the exact watcher chain.
    for (property, chain) in [
        ("currentItem", "currentItem@itemChanged:0"),
        ("plainThing", "plainThing@propertyChange:0"),
    ] {
        let chains = binding_chains(
            &format!(
                "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
                 <s:Label text=\"{{{property}}}\"/>\
                 </s:Application>"
            ),
            true,
        );
        assert_eq!(chains, Some(vec![(0, vec![chain.to_string()])]));
    }
}

#[test]
fn script_bindable_var_declared_event_is_watched() {
    let chains = binding_chains(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[\n\
         [Bindable(event=\"itemChanged\")] public var currentItem:Object;\n\
         ]]></fx:Script>\
         <s:Label text=\"{currentItem}\"/>\
         </s:Application>",
        false,
    );
    assert_eq!(
        chains,
        Some(vec![(0, vec!["currentItem@itemChanged:0".to_string()])])
    );
}
