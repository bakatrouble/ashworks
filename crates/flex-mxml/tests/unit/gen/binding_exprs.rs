//! `_bindingExprs` seeding: Java `generateBindingExprsFunction`
//! starts the body with an untyped `var destination;`
//! (`ImplementationGenerator.java:778-785`), which ASC materializes
//! as a prologue local in the emitted ABC even though no assignment
//! uses it.

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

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
fn binding_exprs_seeds_var_destination() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Binding source=\"ti.text\" destination=\"lab.text\"/>\
         <s:TextInput id=\"ti\" text=\"hi\"/>\
         <s:Label id=\"lab\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "BindExprs");
    opts.component_model = Some(Arc::new(BindingModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains(
            "private function _BindExprs_bindingExprs():void\n    {\n        var destination;\n        lab.text = ti.text;"
        ),
        "bindingExprs must seed `var destination;` before its assignments:\n{code}"
    );
}
