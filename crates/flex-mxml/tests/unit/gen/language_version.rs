//! Document language version from the declared language namespace
//! (`MxmlScanner.getLanguageVersion`, MxmlScanner.java:947-959;
//! `startPrefixMapping`, :575-593): `http://www.adobe.com/2006/mxml`
//! is version 3 (< 4) regardless of the root tag's namespace.
//!
//! Version < 4 root content is not deferred through
//! `mxmlContentFactory` (`DocumentBuilder.defaultPropertyElement`,
//! DocumentBuilder.java:646-664 routes version < 4 roots to
//! `nestedDeclaration`), and `_StylesInit` is emitted only when
//! `getIsFlexApplication` holds (`MxmlDocument.java:743-748`):
//! main document that is a container, or — only at version >= 4 —
//! a simple-style component (`StandardDefs.java:762-766,825-829`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::r#gen::{ComponentInfo, ComponentModel};
use flex_mxml::{GenOptions, generate, parse};

/// Harvested view of `spark.components.Application`: a
/// `SkinnableContainer` (default property `mxmlContentFactory`)
/// whose `ISimpleStyleClient` assignability arrives through
/// `UIComponent`'s `IAdvancedStyleClient` chain
/// (`IAdvancedStyleClient.as:32`, `IStyleClient.as:42`).
#[derive(Debug)]
struct ApplicationModel;

impl ComponentModel for ApplicationModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Application"
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Application" {
            return None;
        }
        let mut info = ComponentInfo {
            default_property: Some("mxmlContentFactory".to_string()),
            ..Default::default()
        };
        info.ancestors
            .insert("mx.styles.ISimpleStyleClient".to_string());
        info.ancestors.insert("mx.core.IUIComponent".to_string());
        Some(info)
    }
}

fn generate_with_fx_ns(fx_ns: &str) -> String {
    let source = format!(
        "<s:Application xmlns:fx=\"{fx_ns}\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>"
    );
    let doc = parse(&source).unwrap();
    let mut opts = GenOptions::new("", "Main");
    opts.component_model = Some(std::sync::Arc::new(ApplicationModel));
    generate(&doc, &opts).unwrap().code
}

#[test]
fn version3_root_content_is_direct_and_styleless() {
    let code = generate_with_fx_ns("http://www.adobe.com/2006/mxml");
    assert!(
        code.contains("_Main_Button1_i();"),
        "version < 4 root instantiates children directly:\n{code}"
    );
    assert!(
        !code.contains("mxmlContentFactory"),
        "version < 4 root defers nothing through mxmlContentFactory:\n{code}"
    );
    assert!(
        !code.contains("_Main_StylesInit"),
        "spark root at version < 4 is not a flex application:\n{code}"
    );
    assert!(
        !code.contains("_Main_Array"),
        "version < 4 root content consumes no Array factory:\n{code}"
    );
}

#[test]
fn version4_root_content_defers_and_initializes_styles() {
    let code = generate_with_fx_ns("http://ns.adobe.com/mxml/2009");
    assert!(
        code.contains(
            "this.mxmlContentFactory = new mx.core.DeferredInstanceFromFunction(_Main_Array1_c);"
        ),
        "version >= 4 root defers content through the factory:\n{code}"
    );
    assert!(
        code.contains("_Main_StylesInit"),
        "version >= 4 simple-style main document initializes styles:\n{code}"
    );
}
