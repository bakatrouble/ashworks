//! Style/effect binding destinations emit a `setStyle` destination
//! closure, never the simple-chain `null` (Java
//! `BindingExpression.isStyle` = `destinationStyle != null`
//! (`BindingExpression.java:696-699`); `processEffectText` /
//! `processStyleText` set it (`AbstractBuilder.java:665,721`);
//! `ImplementationGenerator.generateBinding` takes the `null`
//! destination only for simple chains (`:600-609`) and
//! `generateDestinationFunction` emits
//! `root.setStyle(style, _sourceFunctionReturnValue)` (`:1513-1519`)).
//! Property destinations keep the `null` destination function.

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct StyleDestModel;

impl ComponentModel for StyleDestModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Application" | "spark.components.Button" | "spark.components.Label"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Button" => {
                info.properties.insert(
                    "label".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
                info.effects.insert("showEffect".into());
                info.styles
                    .insert("chromeColor".into(), Some("uint".into()));
            }
            "spark.components.Label" => {
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Application" => {}
            _ => return None,
        }
        Some(info)
    }
}

#[test]
fn effect_and_style_binding_dests_emit_setstyle_closure() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Declarations><s:Label id=\"src\" text=\"x\"/></fx:Declarations>\
         <s:Button id=\"b1\" label=\"{src.text}\" showEffect=\"{src}\" chromeColor=\"{src.text}\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "StyleDest");
    opts.component_model = Some(Arc::new(StyleDestModel));
    let code = generate(&doc, &opts).unwrap().code;
    // Effect destination (bare source): untyped parameter (no
    // property/style type resolves -> NOTYPE `*`,
    // `BindingExpression.java:595-618`), `setStyle` body.
    assert!(
        code.contains(
            "function(_sourceFunctionReturnValue:*):void\n            {\n                b1.setStyle(\"showEffect\", _sourceFunctionReturnValue);"
        ),
        "effect binding dest must emit the setStyle closure:\n{code}"
    );
    // Style destination (dotted source): style-typed parameter.
    assert!(
        code.contains(
            "function(_sourceFunctionReturnValue:uint):void\n            {\n                b1.setStyle(\"chromeColor\", _sourceFunctionReturnValue);"
        ),
        "style binding dest must emit the typed setStyle closure:\n{code}"
    );
    // Property destination: no setStyle closure anywhere.
    assert!(
        !code.contains("setStyle(\"label\""),
        "property binding dest must keep the null destination:\n{code}"
    );
}
