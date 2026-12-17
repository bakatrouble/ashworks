//! Value-node declaration placement (`DocumentBuilder` root
//! dispatch + `AbstractBuilder` default-content typing):
//! `fx:Model`/`XML`/`Vector`/primitives/`fx:Object` at the root or
//! in a nested visual container must be contained in
//! `<fx:Declarations>` (`DocumentBuilder.java:430-460,666-711`;
//! `AbstractBuilder.java:1203-1278`; messages
//! `compiler_en.properties:205-206,252-253`).

#![allow(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct PlacementModel;

impl ComponentModel for PlacementModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Application" | "spark.components.Label" | "spark.components.Group"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if !self.class_exists(q) {
            return None;
        }
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Application" | "spark.components.Group" => {
                info.ancestors.insert("mx.core.IVisualElement".into());
                info.default_property = Some("mxmlContent".to_string());
                info.properties.insert(
                    "mxmlContent".into(),
                    PropertyInfo {
                        type_name: Some("Array".into()),
                        writable: true,
                        array_element_type: Some("mx.core.IVisualElement".into()),
                        ..Default::default()
                    },
                );
            }
            "spark.components.Label" => {
                info.ancestors.insert("mx.core.IVisualElement".into());
                info.default_property = Some("text".to_string());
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

fn gen_audit(body: &str) -> Result<String, String> {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">{body}</s:Application>"
    );
    let doc = parse(&text).map_err(|e| e.to_string())?;
    let mut opts = GenOptions::new("", "Audit");
    opts.component_model = Some(Arc::new(PlacementModel));
    generate(&doc, &opts)
        .map(|g| g.code)
        .map_err(|e| e.to_string())
}

#[test]
fn root_value_nodes_are_nested_declarations() {
    // `DocumentBuilder` root dispatch (`DocumentBuilder.java:430-460`):
    // a lone value-node child whose type (`Object` for Model,
    // `String` for a primitive) is assignable neither to the default
    // property type `Array` nor to its element type logs the
    // single-rvalue nested-declaration wording.
    for (body, local) in [
        ("<fx:Model id='m'><foo>bar</foo></fx:Model>", "Model"),
        ("<fx:XML id='x'><a>1</a></fx:XML>", "XML"),
        ("<fx:Number id='n'>3</fx:Number>", "Number"),
        ("<fx:Object id='o'/>", "Object"),
        ("<fx:Vector id='v' type='String'/>", "Vector"),
    ] {
        let err = gen_audit(body).unwrap_err();
        assert!(
            err.contains(&format!(
                "'{local}' declaration must be contained within the <Declarations> tag, \
                 since it is not assignable to the default property's type 'Array' or \
                 element type 'mx.core.IVisualElement'."
            )),
            "{local}: {err}"
        );
    }
}

#[test]
fn root_value_node_with_sibling_uses_multi_wording() {
    // Several rvalues at the root: the multi-rvalue wording drops
    // the target-type arm (`compiler_en.properties:206`).
    let err =
        gen_audit("<s:Label text='x'/><fx:Model id='m'><foo>bar</foo></fx:Model>").unwrap_err();
    assert!(
        err.contains(
            "'Model' declaration must be contained within the <Declarations> tag, \
             since it is not assignable to the default property's element type \
             'mx.core.IVisualElement'."
        ),
        "{err}"
    );
}

#[test]
fn root_array_value_node_is_assignable_to_array_default() {
    // `fx:Array` matches the `Array`-typed default itself.
    gen_audit("<fx:Array id='a'><fx:String>x</fx:String></fx:Array>")
        .expect("Array root child assignable to Array default");
    // In Declarations the same shapes are plain declarations.
    gen_audit("<fx:Declarations><fx:Model id='m'><foo>bar</foo></fx:Model></fx:Declarations>")
        .expect("Model inside Declarations generates");
}

#[test]
fn nested_value_node_default_content_is_not_assignable() {
    // `AbstractBuilder` initializer wording for a nested component's
    // default property (`Group.mxmlContent: Array[IVisualElement]`),
    // with the child's resolved type (`Object` for Model/Object).
    for (body, ty) in [
        (
            "<s:Group><fx:Model id='m'><foo>bar</foo></fx:Model></s:Group>",
            "Object",
        ),
        ("<s:Group><fx:Object id='o'/></s:Group>", "Object"),
        ("<s:Group><fx:XML id='x'><a>1</a></fx:XML></s:Group>", "XML"),
    ] {
        let err = gen_audit(body).unwrap_err();
        assert!(
            err.contains(&format!(
                "In initializer for 'mxmlContent', type {ty} is not assignable to target \
                 type Array or target element type mx.core.IVisualElement."
            )),
            "{body}: {err}"
        );
    }
}
