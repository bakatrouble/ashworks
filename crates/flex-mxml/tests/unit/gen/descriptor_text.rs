//! Descriptor/factory text-run resolution
//! (`ChildNodeHandler.java:124-135`): character-data children take
//! the parent's `[DefaultProperty]` — harvested
//! (`TypeTable.java:610-622`) or the framework annotation table —
//! scalar properties as one entry, Array properties as string
//! elements. Classes with no default property anywhere in their
//! hierarchy (the mx text classes) emit no text entry.

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo, generate};
use flex_mxml::{GenOptions, parse};

#[derive(Debug)]
struct TextModel;

fn prop(info: &mut ComponentInfo, name: &str, ty: &str) {
    info.properties.insert(
        name.to_string(),
        PropertyInfo {
            type_name: Some(ty.to_string()),
            writable: true,
            ..Default::default()
        },
    );
}

impl ComponentModel for TextModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.containers.VBox"
                | "spark.components.Application"
                | "spark.components.Label"
                | "spark.components.TextArea"
                | "spark.components.Button"
                | "spark.components.Group"
                | "mx.controls.Label"
                | "mx.containers.Panel"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Label" => {
                info.default_property = Some("text".to_string());
                prop(&mut info, "text", "String");
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            "spark.components.TextArea" => {
                info.default_property = Some("content".to_string());
                prop(&mut info, "content", "Object");
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            "spark.components.Button" => {
                info.default_property = Some("label".to_string());
                prop(&mut info, "label", "String");
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            "spark.components.Group" => {
                info.default_property = Some("mxmlContent".to_string());
                prop(&mut info, "mxmlContent", "Array");
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            "spark.components.Application" => {
                info.default_property = Some("mxmlContentFactory".to_string());
                prop(&mut info, "mxmlContentFactory", "mx.core.IDeferredInstance");
            }
            "mx.containers.Panel" => {
                prop(&mut info, "title", "String");
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            // mx Label: `[DefaultProperty]` appears nowhere in the
            // SDK hierarchy, so the harvest yields none.
            "mx.containers.VBox" | "mx.controls.Label" => {
                info.ancestors.insert("mx.core.IVisualElement".to_string());
            }
            _ => return None,
        }
        Some(info)
    }
}

fn gen_err(doc_text: &str, class: &str) -> String {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(TextModel));
    generate(&doc, &opts).unwrap_err().to_string()
}

fn gen_code(doc_text: &str, class: &str, model: bool) -> String {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    if model {
        opts.component_model = Some(Arc::new(TextModel));
    }
    generate(&doc, &opts).unwrap().code
}

const MX: &str = "xmlns:mx=\"library://ns.adobe.com/flex/mx\"";
const SPARK: &str = "xmlns:s=\"library://ns.adobe.com/flex/spark\"";

#[test]
fn descriptor_label_text_takes_harvested_default_property() {
    let code = gen_code(
        &format!("<mx:VBox {MX} {SPARK}><s:Label id=\"lab\">hello descriptor</s:Label></mx:VBox>"),
        "HaloText",
        true,
    );
    assert!(
        code.contains("text: \"hello descriptor\""),
        "harvested DP text entry:\n{code}"
    );
}

#[test]
fn descriptor_label_text_falls_back_to_framework_table() {
    // No model supplied: the framework `[DefaultProperty]` table
    // (`Label.as:70`) decides, gracefully and without a class list
    // keyed to the test.
    let code = gen_code(
        &format!("<mx:VBox {MX} {SPARK}><s:Label id=\"lab\">hello fallback</s:Label></mx:VBox>"),
        "HaloTextLoose",
        false,
    );
    assert!(
        code.contains("text: \"hello fallback\""),
        "framework-table DP entry:\n{code}"
    );
}

#[test]
fn descriptor_mx_label_text_has_no_default_property() {
    // `mx.controls.Label` has no `[DefaultProperty]` in the SDK
    // (`TypeTable.java:610-622` yields none), so the child takes
    // the builder's no-default `textContent()` arm
    // (`ComponentBuilder.java:647-661,768-782`): the text parsed as
    // the component type is not serializable (binary-SDK probe).
    let doc = parse(&format!(
        "<mx:VBox {MX}><mx:Label id=\"lab\">hello halo</mx:Label></mx:VBox>"
    ))
    .unwrap();
    let mut opts = GenOptions::new("", "HaloMxText");
    opts.component_model = Some(Arc::new(TextModel));
    let err = generate(&doc, &opts).unwrap_err();
    assert!(
        err.to_string().contains(
            "Initializer for 'mx.controls.Label': values of type mx.controls.Label cannot be represented in text."
        ),
        "{err}"
    );
}

#[test]
fn factory_textarea_and_button_text_take_their_default_properties() {
    let code = gen_code(
        &format!(
            "<s:Application {SPARK}><s:TextArea id=\"ta\">some text</s:TextArea>\
             <s:Button id=\"b\">Click me</s:Button></s:Application>"
        ),
        "SparkText",
        true,
    );
    assert!(
        code.contains("temp.content = \"some text\";"),
        "TextArea content DP (TextArea.as:83):\n{code}"
    );
    assert!(
        code.contains("temp.label = \"Click me\";"),
        "Button inherited label DP (ButtonBase.as:247):\n{code}"
    );
}

#[test]
fn factory_group_text_becomes_array_element() {
    let code = gen_code(
        &format!("<s:Application {SPARK}><s:Group id=\"g\">stray text</s:Group></s:Application>"),
        "SparkGroupText",
        true,
    );
    assert!(
        code.contains("temp.mxmlContent = [\"stray text\"];"),
        "Array DP string element (OkCoerceToArray):\n{code}"
    );
}

#[test]
fn factory_mx_label_text_is_not_serializable() {
    // No-default arm on the factory path (`ComponentBuilder.java:
    // 647-661`): binary-SDK probe rejects mx Label text children.
    let err = gen_err(
        &format!(
            "<s:Application {SPARK} {MX}><mx:Label id=\"lab\">hello halo</mx:Label></s:Application>"
        ),
        "SparkMxText",
    );
    assert!(
        err.contains(
            "Initializer for 'mx.controls.Label': values of type mx.controls.Label cannot be represented in text."
        ),
        "{err}"
    );
}

#[test]
fn factory_panel_text_with_attribute_initializer_rejected() {
    // `hasAttributeInitializers` arm: a `title` attribute plus a
    // text child (`ComponentBuilder.java:653-656`).
    let err = gen_err(
        &format!(
            "<s:Application {SPARK} {MX}><mx:Panel id=\"p\" title=\"t\">stray text</mx:Panel></s:Application>"
        ),
        "SparkPanelText",
    );
    assert!(
        err.contains("Component may not have both a text initializer and attributes."),
        "{err}"
    );
}

#[test]
fn factory_label_mixed_and_multi_token_text_count_per_node() {
    // Scalar default + multiple default nodes: one
    // `DefaultPropertyNotMultiple` per node
    // (`AbstractBuilder.java:1181-1196,1242-1255`); binary-SDK
    // probes: text+element → 2, three text tokens → 3.
    let err = gen_err(
        &format!(
            "<s:Application {SPARK}><s:Label id=\"lab\">hello<s:Group/></s:Label></s:Application>"
        ),
        "SparkLabelMixed",
    );
    assert_eq!(
        err.matches("Multiple initializer values for default property, 'text', of type 'String'.")
            .count(),
        2,
        "{err}"
    );
    let err = gen_err(
        &format!(
            "<s:Application {SPARK}><s:Label id=\"lab\">aa<![CDATA[bb]]>cc</s:Label></s:Application>"
        ),
        "SparkLabelTokens",
    );
    assert_eq!(
        err.matches("Multiple initializer values for default property, 'text', of type 'String'.")
            .count(),
        3,
        "{err}"
    );
}

#[test]
fn factory_application_root_text_rejected_as_deferred_instance() {
    // Root text takes the `mxmlContentFactory` deferred lvalue:
    // `ErrInvalidTextForType` (`TextParser.java:459-468`;
    // binary-SDK probe message).
    let err = gen_err(
        &format!("<s:Application {SPARK}>stray root text</s:Application>"),
        "SparkRootText",
    );
    assert!(
        err.contains(
            "Initializer for 'mxmlContentFactory': cannot parse value of type mx.core.IDeferredInstance from text 'stray root text'."
        ),
        "{err}"
    );
}
