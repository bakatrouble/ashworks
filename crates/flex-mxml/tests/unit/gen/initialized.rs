//! No-id `initialized(this, null)` publish gating (public API only).

use flex_mxml::r#gen::{ComponentInfo, ComponentModel};
use flex_mxml::{GenOptions, generate, parse};

/// Synthetic type table: `spark.primitives.Rect` is assignable to
/// `mx.core.IMXMLObject`, so its id'd factory publishes through
/// `initialized(this, id)` (`ValueInitializer.java:602-607`).
#[derive(Debug)]
struct RectModel;

impl ComponentModel for RectModel {
    fn class_exists(&self, qname: &str) -> bool {
        qname == "spark.primitives.Rect"
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        if qname != "spark.primitives.Rect" {
            return None;
        }
        let mut info = ComponentInfo::default();
        info.ancestors.insert("mx.core.IMXMLObject".to_string());
        for name in ["x", "y", "width", "height"] {
            info.properties.insert(
                name.to_string(),
                flex_mxml::r#gen::PropertyInfo {
                    type_name: Some("Number".to_string()),
                    writable: true,
                    ..Default::default()
                },
            );
        }
        info.properties.insert(
            "fill".to_string(),
            flex_mxml::r#gen::PropertyInfo {
                type_name: Some("*".to_string()),
                writable: true,
                ..Default::default()
            },
        );
        Some(info)
    }
}

#[test]
fn no_id_spark_fill_emits_no_initialized_call() {
    // Regression pin (candidate gate on the fxg initialized slice):
    // the no-id `initialized(this, null)` publish is fxg.views-only.
    // A spark fill's `<s:SolidColor/>` (mx.graphics, no id) must emit
    // neither `initialized` nor a document line, while the id'd
    // spark.primitives Rect keeps its `initialized(this, "rect1")`.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Graphic><s:Rect id=\"rect1\" x=\"10\" y=\"10\" width=\"60\" height=\"60\">\
         <s:fill><s:SolidColor color=\"red\"/></s:fill>\
         </s:Rect></s:Graphic></s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "RectBasic3");
    opts.component_model = Some(std::sync::Arc::new(RectModel));
    let out = generate(&doc, &opts).expect("spark Graphic fill must generate");
    assert!(
        out.code.contains("temp.initialized(this, \"rect1\")"),
        "{}",
        out.code
    );
    assert!(
        !out.code.contains("temp.initialized(this, null)"),
        "no-id mx.graphics fill must not publish via initialized:\n{}",
        out.code
    );
}

#[test]
fn no_id_fxg_view_emits_initialized_null() {
    // The proven fxg-14 shape: a no-id `fxg.views.*` element publishes
    // via `initialized(this, null)` (no trailing semicolon).
    use flex_mxml::r#gen::PackageClassCheck;
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:f=\"fxg.views.*\"><f:x0/></s:Application>",
    )
    .unwrap();
    let opts = GenOptions::new("", "FxgNoId")
        .with_package_classes(PackageClassCheck::new(|c: &str| c == "fxg.views.x0"));
    let out = generate(&doc, &opts).expect("fxg view must generate");
    assert!(
        out.code.contains("temp.initialized(this, null)"),
        "{}",
        out.code
    );
}
