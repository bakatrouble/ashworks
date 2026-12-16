//! `Class`/`Function`-typed attribute values emit bare (Java
//! `ValueInitializer.formatExpr` targets `classType`/`functionType`):
//! a `Function` property (`labelFunction='fmt'`) and a `Class` style
//! (`skinClass='spark.skins.spark.ButtonSkin'`) are member/function
//! references in the generated AS3, never string literals. A
//! `String`-typed property in the same document stays quoted.

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct TypedRefsModel;

impl ComponentModel for TypedRefsModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(q, "spark.components.List" | "spark.components.Button")
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.List" => {
                info.properties.insert(
                    "labelFunction".into(),
                    PropertyInfo {
                        type_name: Some("Function".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
                info.properties.insert(
                    "label".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Button" => {
                info.styles.insert("skinClass".into(), Some("Class".into()));
                info.properties.insert(
                    "label".into(),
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

#[test]
fn class_and_function_typed_values_emit_bare() {
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:List labelFunction='fmt' label='plain'/>\
         <s:Button skinClass='spark.skins.spark.ButtonSkin' label='skinned'/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "TypedRefs");
    opts.component_model = Some(std::sync::Arc::new(TypedRefsModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("temp.labelFunction = fmt;"),
        "Function-typed value must be a bare reference:\n{code}"
    );
    assert!(
        code.contains("temp.setStyle(\"skinClass\", spark.skins.spark.ButtonSkin);"),
        "Class-typed style must be a bare member expression:\n{code}"
    );
    assert!(
        code.contains("temp.label = \"plain\";"),
        "String-typed value stays quoted:\n{code}"
    );
    assert!(
        !code.contains("\"fmt\"") && !code.contains("\"spark.skins.spark.ButtonSkin\""),
        "typed references must not be string literals:\n{code}"
    );
}
