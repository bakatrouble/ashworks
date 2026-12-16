//! Inline `<fx:Component>` property values are wrapped in a
//! `ClassFactory` on every emission path: Java's
//! `InlineComponentBuilder.analyze` unconditionally builds the
//! factory rvalue via `factoryFromClass`
//! (`InlineComponentBuilder.java:50-54`,
//! `AbstractBuilder.java:1112-1163`), and inner classes are minted
//! in document order (`createInlineComponentUnit`,
//! `InterfaceCompiler.java:1418-1473`). Descriptor properties
//! (`mx:Tree` itemRenderer) and non-`itemRenderer` factory properties
//! (`mx:itemEditor`) previously degraded to `null`, dropping the
//! inline units and their whole dependency closure
//! (`MXItemRendererTests.mxml` payload divergence, FLEX-35).

#![allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use std::collections::HashSet;
use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

const SRC: &str = "<mx:VBox xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
    xmlns:s=\"library://ns.adobe.com/flex/spark\" xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
    <mx:Tree id=\"t\"><mx:itemRenderer><fx:Component>\
    <s:MXTreeItemRenderer><s:Label text=\"{data.label}\"/></s:MXTreeItemRenderer>\
    </fx:Component></mx:itemRenderer></mx:Tree>\
    <mx:DataGrid id=\"g\"><mx:columns><mx:DataGridColumn>\
    <mx:itemRenderer><fx:Component>\
    <s:MXDataGridItemRenderer><s:Label text=\"{data.Album}\"/></s:MXDataGridItemRenderer>\
    </fx:Component></mx:itemRenderer>\
    <mx:itemEditor><fx:Component>\
    <s:MXDataGridItemRenderer><s:TextInput text=\"{data.Album}\"/></s:MXDataGridItemRenderer>\
    </fx:Component></mx:itemEditor>\
    </mx:DataGridColumn></mx:columns></mx:DataGrid></mx:VBox>";

#[test]
fn inline_components_become_class_factories_in_document_order() {
    let doc = parse(SRC).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "InlineFactory")).unwrap();
    let code = &generated.code;
    // Descriptor path: the Tree's itemRenderer carries the factory
    // call for the first inner class, never `null`.
    assert!(
        code.contains("itemRenderer: _InlineFactory_ClassFactory1_c()"),
        "descriptor itemRenderer must be a factory call:\n{code}"
    );
    assert!(
        !code.contains("itemRenderer: null"),
        "descriptor itemRenderer must not degrade to null:\n{code}"
    );
    // Factory path: both DataGridColumn renderer and editor carry
    // factory calls for the second and third inner classes.
    assert!(
        code.contains("temp.itemRenderer = _InlineFactory_ClassFactory2_c();"),
        "column itemRenderer must be a factory call:\n{code}"
    );
    assert!(
        code.contains("temp.itemEditor = _InlineFactory_ClassFactory3_c();"),
        "column itemEditor must be a factory call:\n{code}"
    );
    assert!(
        !code.contains("itemEditor = null"),
        "column itemEditor must not degrade to null:\n{code}"
    );
    let names: Vec<&str> = generated
        .extra_units
        .iter()
        .map(|unit| unit.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "InlineFactoryInnerClass0",
            "InlineFactoryInnerClass1",
            "InlineFactoryInnerClass2"
        ],
        "three inline units in document order"
    );
}

/// Host-document view for `outerDocument` typing: the document
/// class carries its id members as bindable properties.
#[derive(Debug)]
struct OuterModel;

impl ComponentModel for OuterModel {
    fn class_exists(&self, _q: &str) -> bool {
        true
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo {
            ancestors: HashSet::from(["Object".to_string()]),
            ..Default::default()
        };
        match q {
            "OuterDoc" => {
                info.properties.insert(
                    "dummy".into(),
                    PropertyInfo {
                        type_name: Some("spark.components.Label".into()),
                        writable: true,
                        bindable: true,
                        bindable_events: vec![("propertyChange".to_string(), true)],
                        ..Default::default()
                    },
                );
            }
            "spark.components.Application" => {
                info.ancestors =
                    HashSet::from(["mx.core.IContainer".to_string(), "Object".to_string()]);
            }
            "spark.components.Label" => {
                info.ancestors =
                    HashSet::from(["mx.core.IUIComponent".to_string(), "Object".to_string()]);
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
        Some(info)
    }
}

#[test]
fn declarations_inline_component_mints_unit_with_outer_document() {
    // A `<fx:Component>` declaration mints its companion unit
    // (`InterfaceCompiler.java:1418-1473`): typed ClassFactory
    // member + `_i` declaration, and bindings rooted at
    // `outerDocument` type-walk against the host class view
    // (`DocumentNode.inlineDocumentNode`, `:81-84`) so the
    // companion watcher chains stay eligible.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><fx:Component id=\"comp\" className=\"MyComp\">\
         <s:Label text=\"{outerDocument.dummy}\"/>\
         </fx:Component></fx:Declarations>\
         <s:Label id=\"dummy\" text=\"x\"/></s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "OuterDoc");
    opts.component_model = Some(Arc::new(OuterModel));
    let generated = generate(&doc, &opts).unwrap();
    assert!(
        generated
            .code
            .contains("public var comp : mx.core.ClassFactory;"),
        "declaration member must be the ClassFactory:\n{}",
        generated.code
    );
    assert!(
        generated.code.contains("_OuterDoc_ClassFactory1_i()")
            && generated.code.contains("temp.generator = MyComp;"),
        "declaration factory missing:\n{}",
        generated.code
    );
    let unit = generated
        .extra_units
        .iter()
        .find(|unit| unit.name == "MyComp")
        .expect("MyComp companion unit minted");
    assert!(
        unit.code.contains("public var outerDocument : OuterDoc;"),
        "outerDocument member declared by codegen:\n{}",
        unit.code
    );
    let chains = unit.watcher_chains.as_ref().expect("companion chains");
    assert!(
        chains.iter().any(|(_, segs)| segs
            .first()
            .is_some_and(|s| s.starts_with("outerDocument@"))),
        "outerDocument chain missing: {chains:?}"
    );
}
