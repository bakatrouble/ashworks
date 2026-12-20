//! Halo descriptor special cases: RadioButtonGroup declaration
//! routing (`ComponentBuilder.java:588-624`) and the
//! `_documentDescriptor` assignment for halo-container values on
//! the factory path (`ValueInitializer.java:533-561`).

#![expect(clippy::unwrap_used, reason = "integration test: fail loudly on bugs")]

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

/// Default-property-less root placement (`DocumentChildNodeHandler.
/// nestedDeclaration`, `DocumentBuilder.java:666-711`): halo roots
/// (`mx:Application` and kin) declare no `[DefaultProperty]`, so a
/// non-visual direct child logs `NestedDeclaration` ("since it does
/// not implement 'mx.core.IUIComponent'",
/// `compiler_en.properties:204`) instead of generating as content.
#[derive(Debug)]
struct HaloRootModel;

impl ComponentModel for HaloRootModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "mx.core.Application"
                | "mx.controls.SWFLoader"
                | "mx.controls.Button"
                | "mx.formatters.DateFormatter"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            // `mx.core.Application`: container, no default property.
            "mx.core.Application" => {
                info.ancestors.insert("mx.core.IContainer".to_string());
                info.ancestors.insert("Object".to_string());
            }
            // `mx.controls.SWFLoader`: visual but not a container.
            "mx.controls.SWFLoader" => {
                info.ancestors.insert("mx.core.UIComponent".to_string());
                info.ancestors.insert("Object".to_string());
            }
            "mx.controls.Button" => {
                info.ancestors.insert("mx.core.IUIComponent".to_string());
                info.ancestors.insert("Object".to_string());
            }
            "mx.formatters.DateFormatter" => {
                info.ancestors.insert("mx.formatters.Formatter".to_string());
                info.ancestors.insert("Object".to_string());
            }
            _ => return None,
        }
        Some(info)
    }
}

fn gen_root_doc(
    doc_text: &str,
    class: &str,
) -> Result<flex_mxml::r#gen::Generated, flex_mxml::r#gen::GenError> {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(HaloRootModel));
    flex_mxml::r#gen::generate(&doc, &opts)
}

#[test]
fn dateformatter_at_halo_root_is_nested_declaration() {
    let err = gen_root_doc(
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:DateFormatter id=\"df\"/></mx:Application>",
        "RootDf",
    )
    .unwrap_err();
    assert_eq!(
        err,
        flex_mxml::r#gen::GenError::Validation {
            errors: vec![flex_mxml::r#gen::ValidationError {
                line: 1,
                message: "'DateFormatter' declaration must be contained within the \
                          <Declarations> tag since it does not implement \
                          'mx.core.IUIComponent'."
                    .to_string(),
            }]
        }
    );
}

#[test]
fn visual_child_at_halo_root_generates() {
    gen_root_doc(
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Button label=\"hi\"/></mx:Application>",
        "RootBtn",
    )
    .expect("visual child of a container root generates");
}

#[test]
fn visual_child_at_non_container_root_is_nested_declaration() {
    let err = gen_root_doc(
        "<mx:SWFLoader xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Button label=\"hi\"/></mx:SWFLoader>",
        "RootLoader",
    )
    .unwrap_err();
    assert!(
        err.to_string().contains(
            "'Button' declaration must be contained within the <Declarations> tag \
             since it does not implement 'mx.core.IUIComponent'."
        ),
        "{err}"
    );
}

#[test]
fn two_misplaced_children_log_per_child() {
    let err = gen_root_doc(
        "<mx:Application xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:DateFormatter id=\"a\"/><mx:DateFormatter id=\"b\"/></mx:Application>",
        "RootTwoDf",
    )
    .unwrap_err();
    let flex_mxml::r#gen::GenError::Validation { errors } = err else {
        panic!("expected validation errors, got {err}");
    };
    assert_eq!(errors.len(), 2, "{errors:?}");
}
