//! Halo descriptor special cases: RadioButtonGroup declaration
//! routing (`ComponentBuilder.java:588-624`) and the
//! `_documentDescriptor` assignment for halo-container values on
//! the factory path (`ValueInitializer.java:533-561`).

#![allow(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct HaloModel;

impl ComponentModel for HaloModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.containers.VBox"
                | "mx.containers.ViewStack"
                | "mx.controls.RadioButton"
                | "mx.controls.RadioButtonGroup"
                | "spark.components.Group"
                | "spark.components.ButtonBar"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "mx.containers.VBox" | "mx.containers.ViewStack" => {
                info.ancestors.insert("mx.core.IContainer".to_string());
            }
            "mx.controls.RadioButtonGroup"
            | "mx.controls.RadioButton"
            | "spark.components.Group"
            | "spark.components.ButtonBar" => {}
            _ => return None,
        }
        Some(info)
    }
}

fn gen_code(doc_text: &str, class: &str) -> String {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(HaloModel));
    generate(&doc, &opts).unwrap().code
}

#[test]
fn radio_button_group_child_is_a_declaration_not_a_descriptor_child() {
    // Reference: the id'd group becomes `_RadioButtonTests_RadioButtonGroup1_i()`
    // called from the constructor's `// properties`; the root
    // descriptor's `childDescriptors` lists only the buttons.
    let code = gen_code(
        "<mx:VBox xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:RadioButtonGroup id=\"halo\"/>\
         <mx:RadioButton id=\"r1\" label=\"one\" groupName=\"halo\"/>\
         </mx:VBox>",
        "RadioButtonTests",
    );
    assert!(
        code.contains("_RadioButtonTests_RadioButtonGroup1_i();"),
        "group must instantiate through its declaration:\n{code}"
    );
    assert!(
        !code.contains("id: \"halo\""),
        "group must not ride in childDescriptors:\n{code}"
    );
    assert!(
        code.contains("id: \"r1\""),
        "buttons stay descriptor children:\n{code}"
    );
}

#[test]
fn halo_container_value_takes_document_descriptor_assignment() {
    // Reference (`spark-buttonbar` shape): the `mx:ViewStack`
    // value assigns `temp.mx_internal::_documentDescriptor` with
    // child descriptors instead of procedural `mxmlContent`.
    let code = gen_code(
        "<s:Group xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <s:ButtonBar id=\"bar\"/>\
         <mx:ViewStack id=\"stack\">\
         <mx:VBox label=\"foo\" width=\"100\"/>\
         </mx:ViewStack></s:Group>",
        "ButtonBarShape",
    );
    assert!(
        code.contains("temp.mx_internal::_documentDescriptor ="),
        "container value must take the descriptor assignment:\n{code}"
    );
    assert!(
        code.contains("temp.mx_internal::_documentDescriptor.document = this;"),
        "descriptor document wiring:\n{code}"
    );
    assert!(
        !code.contains("_VBox1_c()"),
        "descriptor children must not materialize as _c() factories:\n{code}"
    );
}
