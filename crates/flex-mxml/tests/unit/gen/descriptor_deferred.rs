//! Halo-descriptor default content for deferred-instance default
//! properties: a spark `SkinnableContainer` descendant (its
//! `[DefaultProperty("mxmlContentFactory")]`, SkinnableContainer.as:231)
//! nested under a halo container encodes its content as
//! `mxmlContentFactory: new DeferredInstanceFromFunction(_ArrayN_c)`
//! in the descriptor (`ValueInitializer.java:203-213`), not as an
//! inline `mxmlContent: [...]` array. A transient-typed property
//! additionally takes the `_r` reset argument and destructor
//! (`ValueInitializer.java:254-258,671-698`).

#![allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

/// `spark.components.NavigatorContent` view: default property
/// `mxmlContentFactory` typed per the parameter (inherited from
/// `SkinnableContainer`, NavigatorContent.as:77; the setter type is
/// `IDeferredInstance`, SkinnableContainer.as:711).
#[derive(Debug)]
struct NavigatorModel(&'static str);

impl ComponentModel for NavigatorModel {
    fn class_exists(&self, _qname: &str) -> bool {
        true
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        for (name, ty) in [
            ("label", "String"),
            ("height", "Number"),
            ("width", "Number"),
            ("text", "String"),
        ] {
            info.properties.insert(
                name.into(),
                PropertyInfo {
                    type_name: Some(ty.into()),
                    writable: true,
                    ..Default::default()
                },
            );
            info.methods.insert(name.into());
        }
        if qname == "spark.components.NavigatorContent" {
            info.default_property = Some("mxmlContentFactory".into());
            info.properties.insert(
                "mxmlContentFactory".into(),
                PropertyInfo {
                    type_name: Some(self.0.into()),
                    writable: true,
                    ..Default::default()
                },
            );
        }
        Some(info)
    }
}

fn generated(model_ty: &'static str) -> String {
    let doc = parse(
        "<mx:VBox xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <mx:Accordion id=\"acc\">\
         <s:NavigatorContent label=\"Third\" height=\"200\">\
         <s:Label id=\"pageLabel3\" text=\"Three\"/>\
         </s:NavigatorContent></mx:Accordion></mx:VBox>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "DeferredDesc");
    opts.component_model = Some(Arc::new(NavigatorModel(model_ty)));
    generate(&doc, &opts).unwrap().code
}

#[test]
fn descriptor_deferred_default_content_uses_content_factory() {
    let code = generated("mx.core.IDeferredInstance");
    assert!(
        code.contains(
            "mxmlContentFactory: new mx.core.DeferredInstanceFromFunction(_DeferredDesc_Array1_c)"
        ),
        "deferred factory missing:\n{code}"
    );
    assert!(
        !code.contains("mxmlContent: ["),
        "inline mxmlContent must not appear:\n{code}"
    );
    assert!(
        code.contains("private function _DeferredDesc_Array1_c() : Array")
            && code.contains("var temp : Array = [_DeferredDesc_Label1_i()];"),
        "array creator missing:\n{code}"
    );
    // The array definition precedes the item definitions
    // (`ValueInitializer.getDefinitionBody` pre-order).
    let arr = code.find("_DeferredDesc_Array1_c() : Array").unwrap();
    let lab = code.find("_DeferredDesc_Label1_i() :").unwrap();
    assert!(arr < lab, "array def must precede item defs:\n{code}");
}

#[test]
fn descriptor_transient_default_content_takes_reset_argument() {
    let code = generated("mx.core.ITransientDeferredInstance");
    assert!(
        code.contains(
            "mxmlContentFactory: new mx.core.DeferredInstanceFromFunction(_DeferredDesc_Array1_c, _DeferredDesc_Array1_r)"
        ),
        "transient reset argument missing:\n{code}"
    );
    assert!(
        code.contains("private function _DeferredDesc_Array1_r() : void")
            && code.contains("pageLabel3 = null;"),
        "destructor must null declared ids:\n{code}"
    );
}
