//! `Array` destination bindings take the source-function form even
//! for a bare public source: Java passes `null` for the source
//! function only when the source is a public document property and
//! the destination type is not `Array`
//! (`ImplementationGenerator.java:588-598`), the source function
//! wraps a non-array/non-`Proxy` result in a one-element array
//! (`ImplementationGenerator.java:2510-2512,2533-2591`), and the
//! source property name is still appended for a public source
//! (`ImplementationGenerator.java:614-618`).

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct ArrayDestModel;

impl ComponentModel for ArrayDestModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Application" | "spark.components.Label" | "mx.collections.ArrayList"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if !self.class_exists(q) {
            return None;
        }
        let mut info = ComponentInfo::default();
        let (prop, ty) = if q == "mx.collections.ArrayList" {
            ("source", "Array")
        } else {
            ("text", "String")
        };
        info.properties.insert(
            prop.into(),
            PropertyInfo {
                type_name: Some(ty.into()),
                writable: true,
                ..Default::default()
            },
        );
        Some(info)
    }
}

#[expect(clippy::unwrap_used, reason = "test helper: fixtures are known-valid")]
fn generate_with(doc_text: &str, class: &str) -> String {
    let doc = parse(doc_text).unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(ArrayDestModel));
    generate(&doc, &opts).unwrap().code
}

#[test]
fn public_source_to_array_dest_takes_converted_source_function() {
    let code = generate_with(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[\
         [Bindable] public var items:Array = ['a'];\
         [Bindable] public var greeting:String = 'hi';\
         ]]></fx:Script>\
         <fx:Declarations><mx:ArrayList id=\"dp\" source=\"{items}\"/></fx:Declarations>\
         <s:Label id=\"lab\" text=\"{greeting}\"/>\
         </s:Application>",
        "ArrayDest",
    );
    assert!(
        code.contains("function():Array"),
        "Array destination must take the typed source function:\n{code}"
    );
    assert!(
        code.contains(
            "return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);"
        ),
        "Array source function must wrap non-array results:\n{code}"
    );
    assert!(
        code.contains("\"dp.source\"\n            , \"items\");"),
        "public source name must follow the destination path:\n{code}"
    );
    // A non-Array destination keeps the simple null-source form.
    assert!(
        code.contains("\"lab.text\"\n            , \"greeting\");"),
        "String destination must keep the simple form:\n{code}"
    );
    assert!(
        !code.contains("function():String"),
        "String destination must not take a source function:\n{code}"
    );
}

#[test]
fn dotted_source_to_array_dest_converts_without_source_name() {
    let code = generate_with(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">\
         <fx:Script><![CDATA[\
         [Bindable] public var bag:Object;\
         ]]></fx:Script>\
         <fx:Declarations><mx:ArrayList id=\"dp\" source=\"{bag.items}\"/></fx:Declarations>\
         </s:Application>",
        "ArrayDestDotted",
    );
    assert!(
        code.contains(
            "return ((result == null) || (result is Array) || (result is flash.utils.Proxy) ? result : [result]);"
        ),
        "dotted Array source must use the array conversion:\n{code}"
    );
    assert!(
        !code.contains(", \"bag.items\");"),
        "non-public-property source gets no trailing source name:\n{code}"
    );
}
