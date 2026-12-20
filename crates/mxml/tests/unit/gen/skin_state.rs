//! Synthetic tests for the Spark skin manifest and state override rules.

use flex_mxml::{GenOptions, generate, parse};

#[test]
fn state_with_no_overrides_still_initializes_overrides_array() {
    // Java `StatesModel.State.getDefinitionBody` (StatesModel.java:1122-1153)
    // always writes `overrides: [...]`, including an empty list.
    let src = r#"<?xml version="1.0"?>
<s:Skin xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <s:states><s:State name='up'/><s:State name='over'/></s:states>
</s:Skin>"#;
    let doc = parse(src).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "MySkin")).unwrap();
    assert!(
        generated
            .code
            .contains("new State({name: \"up\", overrides: []})"),
        "{}",
        generated.code
    );
}

/// A state-qualified named-property element (`<s:stroke.over>`)
/// lowers to a `SetProperty` override on the owner component
/// (StatesModel property overrides), never a dotted
/// `temp.stroke.over = …` assignment; the owner is ensured as a
/// declaration so the override can target it by symbol.
#[test]
fn scoped_named_property_element_becomes_set_property_override() {
    let src = r#"<?xml version="1.0"?>
<s:Skin xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark">
  <s:states><s:State name='up'/><s:State name='over'/></s:states>
  <s:Rect>
    <s:stroke.over><s:SolidColorStroke color="0xFF0000"/></s:stroke.over>
    <s:fill><s:SolidColor color="0x00FF00"/></s:fill>
  </s:Rect>
</s:Skin>"#;
    let doc = parse(src).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "MySkin")).unwrap();
    assert!(
        generated.code.contains(
            "new mx.states.SetProperty().initializeFromObject({target: \"_MySkin_Rect1\", name: \"stroke\", value: _MySkin_SolidColorStroke1_c()})"
        ),
        "{}",
        generated.code
    );
    assert!(
        !generated.code.contains("temp.stroke.over"),
        "{}",
        generated.code
    );
}

#[test]
fn spark_skin_tag_uses_support_classes_package() {
    // `spark-manifest.xml`: `<component id="Skin"
    // className="spark.components.supportClasses:Skin">`.
    let src = r#"<?xml version="1.0"?>
<s:Skin xmlns:fx="http://ns.adobe.com/mxml/2009" xmlns:s="library://ns.adobe.com/flex/spark"/>"#;
    let doc = parse(src).unwrap();
    let generated = generate(&doc, &GenOptions::new("", "MySkin")).unwrap();
    assert!(
        generated
            .code
            .contains("extends spark.components.supportClasses.Skin"),
        "{}",
        generated.code
    );
    assert!(!generated.code.contains("extends spark.components.Skin"));
}
