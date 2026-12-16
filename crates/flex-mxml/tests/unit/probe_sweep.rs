//! Java probe adaptation for the `mxml.rep.XML`/`XMLList`
//! `setHasBindings` arms of `sweep-misc-probe`
//! (`XML.java:30-50`, `XMLList.java:30-50`): the per-model
//! has-bindings flag. The Rust DOM `Node::Xml`/`Node::XmlList`
//! carry no such flag (recorded in the compres-rep gap in
//! `docs/workflow/probe-adaptation.md`); the observable analogue is
//! the document-level `Generated.has_bindings`, which mirrors
//! `DataBindingExtension` generating the watcher util when the
//! binding-info list is non-empty.
//!
//! The `sweep-gen-probe` helpers (`TextGen`, `CodeFragmentList`)
//! have no Rust types — recorded as a gap there, not asserted here.

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, GenOptions, PropertyInfo};
use flex_mxml::{generate, parse};

#[derive(Debug)]
struct BindingModel;

impl ComponentModel for BindingModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Application"
                | "spark.components.Label"
                | "spark.components.TextInput"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if !matches!(
            q,
            "spark.components.Application"
                | "spark.components.Label"
                | "spark.components.TextInput"
        ) {
            return None;
        }
        let mut info = ComponentInfo::default();
        info.properties.insert(
            "text".into(),
            PropertyInfo {
                type_name: Some("String".into()),
                writable: true,
                ..Default::default()
            },
        );
        Some(info)
    }
}

#[test]
fn document_without_bindings_reports_no_bindings() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"lab\" text=\"hi\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "NoBindings");
    opts.component_model = Some(Arc::new(BindingModel));
    let generated = generate(&doc, &opts).unwrap();
    assert!(!generated.has_bindings, "{}", generated.code);
}

#[test]
fn document_with_binding_reports_has_bindings() {
    // `DataBindingExtension`: the watcher companion is generated
    // when the binding-info list is non-empty
    // (`DataBindingExtension.java:153-160`); `has_bindings` is the
    // document-level signal consumers key on.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Binding source=\"ti.text\" destination=\"lab.text\"/>\
         <s:TextInput id=\"ti\" text=\"hi\"/>\
         <s:Label id=\"lab\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "HasBindings");
    opts.component_model = Some(Arc::new(BindingModel));
    let generated = generate(&doc, &opts).unwrap();
    assert!(generated.has_bindings, "{}", generated.code);
}
