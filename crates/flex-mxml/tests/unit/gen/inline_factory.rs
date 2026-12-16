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
