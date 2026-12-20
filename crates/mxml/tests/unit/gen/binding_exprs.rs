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
            "private function _BindExprs_bindingExprs(): void\n    {\n        var destination;\n        lab.text = ti.text;"
        ),
        "bindingExprs must seed `var destination;` before its assignments:\n{code}"
    );
}

/// Document-class statics take the function form, never the
/// 5-argument `null` form: Java's `isSourcePublicProperty` reads
/// the skeleton class's instance trait table
/// (`BindingExpression.java:202-232`), so a bare static — script
/// declaration or inherited from the superclass chain — compiles
/// through a source function with no trailing source name.
#[test]
fn binding_to_document_static_uses_source_function() {
    // Script-declared static.
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[\n            public static var cfg:String = \"x\";\n        ]]></fx:Script>\
         <s:Label text=\"{cfg}\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "StaticBind");
    opts.component_model = Some(Arc::new(BindingModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("var result:* = (cfg);"),
        "static source must read through a source function:\n{code}"
    );
    assert!(
        !code.contains(", \"cfg\");"),
        "static source takes no trailing source name:\n{code}"
    );
}

/// Inherited-static counterpart via the root class view: the
/// model's `is_static` property on the document superclass flips
/// the same switch (the sibling-`.as` superclass shape).
#[test]
fn binding_to_inherited_static_uses_source_function() {
    // A hand model whose Application view carries a static trait.
    #[derive(Debug)]
    struct StaticModel;
    impl ComponentModel for StaticModel {
        fn class_exists(&self, q: &str) -> bool {
            matches!(q, "spark.components.Application" | "spark.components.Label")
        }
        fn component_info(&self, q: &str) -> Option<ComponentInfo> {
            if !self.class_exists(q) {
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
            if q == "spark.components.Application" {
                info.properties.insert(
                    "myStatic".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        is_static: true,
                        ..Default::default()
                    },
                );
            }
            Some(info)
        }
    }
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label text=\"{myStatic}\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "InheritedStatic");
    opts.component_model = Some(Arc::new(StaticModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("var result:* = (myStatic);"),
        "inherited static must read through a source function:\n{code}"
    );
    assert!(
        !code.contains(", \"myStatic\");"),
        "inherited static takes no trailing source name:\n{code}"
    );
}

/// `fx:Binding` with an inherited *instance* source takes the
/// `null` form plus the trailing source name — the same
/// `isSourcePublicProperty` predicate (`BindingExpression.java:
/// 202-232`) read over the superclass chain, not just own members.
#[test]
fn fx_binding_to_inherited_instance_uses_null_form() {
    #[derive(Debug)]
    struct InstanceModel;
    impl ComponentModel for InstanceModel {
        fn class_exists(&self, q: &str) -> bool {
            matches!(q, "spark.components.Application" | "spark.components.Label")
        }
        fn component_info(&self, q: &str) -> Option<ComponentInfo> {
            if !self.class_exists(q) {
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
            if q == "spark.components.Application" {
                info.properties.insert(
                    "instProp".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            Some(info)
        }
    }
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"lab\" text=\"x\"/>\
         <fx:Binding source=\"instProp\" destination=\"lab.text\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "FxInherited");
    opts.component_model = Some(Arc::new(InstanceModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("\"instProp\");"),
        "inherited instance source keeps the trailing source name:\n{code}"
    );
    assert!(
        !code.contains("return (instProp);") && !code.contains("var result:* = (instProp);"),
        "inherited instance source takes the null source function:\n{code}"
    );
}

/// Control: a script `public var` (instance) keeps the
/// 5-argument `null` form with the trailing source name.
#[test]
fn binding_to_public_var_keeps_null_form() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[\n            public var title:String = \"x\";\n        ]]></fx:Script>\
         <s:Label text=\"{title}\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "PublicBind");
    opts.component_model = Some(Arc::new(BindingModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        !code.contains("var result:* = (title);"),
        "public instance var keeps the null source function:\n{code}"
    );
    assert!(
        code.contains(", \"title\");"),
        "public instance var keeps the trailing source name:\n{code}"
    );
}
