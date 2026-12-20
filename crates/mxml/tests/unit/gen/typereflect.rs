//! Type-assignability reflection parity (Java `TypeTable`/`As3Class`/
//! `BindingExpression`; public API only).

use std::sync::Arc;

use flex_mxml::r#gen::{
    ComponentInfo, ComponentModel, PropertyInfo, binding_dest_type, is_assignable_to,
    is_subclass_of,
};
use flex_mxml::{GenOptions, generate, parse};

/// Synthetic model: `spark.components.Label.text` exists but carries no
/// declared type (`type_name: None`, a `*`-typed trait), so
/// `BindingExpression.getDestinationTypeName` (`BindingExpression.java:
/// 573-619`) resolves the destination type to NOTYPE (`*`,
/// `SymbolTable.java:56`), never `String`.
#[derive(Debug)]
struct UntypedTextModel;

impl ComponentModel for UntypedTextModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(q, "spark.components.Application" | "spark.components.Label")
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Application" => {
                info.properties.insert(
                    "currentItem".into(),
                    PropertyInfo {
                        type_name: Some("Object".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Label" => {
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: None,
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
fn binding_dest_without_declared_type_is_notype_star() {
    // Java `BindingExpression.getDestinationTypeName` (:611-618): a null
    // destination property type yields `SymbolTable.NOTYPE` (`*`), so the
    // generated source function is `function():*` with a plain return —
    // not the `String` coercion shape. Dotted source forces the
    // function form (`ClassDefLib.vm`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"lab\" text=\"{currentItem.foo}\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "NoTypeDest");
    opts.component_model = Some(Arc::new(UntypedTextModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("function():*"),
        "expected NOTYPE dest:\n{code}"
    );
    assert!(
        !code.contains("String(result)"),
        "untyped dest must not coerce through String:\n{code}"
    );
}

#[test]
fn notype_target_is_always_assignable_but_never_superclass() {
    // Java `TypeTable.isAssignableTo` NOTYPE arm (`TypeTable.java:742`,
    // `As3Class.java:438`) vs `isSubclassOf` NOTYPE arm
    // (`TypeTable.java:690-692,706-709`, `As3Class.java:412-415`).
    let info = ComponentInfo::default();
    assert!(is_assignable_to("com.example.Widget", Some(&info), "*"));
    assert!(is_assignable_to("com.example.Widget", None, "*"));
    assert!(!is_subclass_of("com.example.Widget", Some(&info), "*"));
    assert!(is_subclass_of(
        "com.example.Widget",
        Some(&info),
        "com.example.Widget"
    ));
}

#[test]
fn repeater_target_excludes_non_repeaters() {
    // Java memoizes non-Repeaters (`TypeTable.java:737-740,777-781`):
    // only `mx.core.Repeater` (colon `StandardDefs.java:271`, dotted in
    // the harvested closure) and its subclasses are assignable to it.
    let mut info = ComponentInfo::default();
    info.ancestors.insert("mx.core.UIComponent".to_string());
    assert!(!is_assignable_to(
        "com.example.Child",
        Some(&info),
        "mx.core.Repeater"
    ));
    assert!(!is_assignable_to(
        "com.example.Child",
        Some(&info),
        "mx.core:Repeater"
    ));
    assert!(is_assignable_to(
        "mx.core.Repeater",
        None,
        "mx.core.Repeater"
    ));
    info.ancestors.insert("mx.core.Repeater".to_string());
    assert!(is_assignable_to(
        "com.example.Child",
        Some(&info),
        "mx.core.Repeater"
    ));
    assert!(is_assignable_to(
        "com.example.Child",
        Some(&info),
        "mx.core:Repeater"
    ));
}

#[test]
fn binding_dest_type_falls_back_to_notype_not_string() {
    // `BindingExpression.getDestinationTypeName` (`:611-618`): no
    // property/style type resolves to `*` (NOTYPE), with or without a
    // model; a declared property type wins.
    let mut info = ComponentInfo::default();
    assert_eq!(binding_dest_type("text", Some(&info)), "*");
    assert_eq!(binding_dest_type("text", None), "*");
    info.properties.insert(
        "text".into(),
        PropertyInfo {
            type_name: Some("int".into()),
            writable: true,
            ..Default::default()
        },
    );
    assert_eq!(binding_dest_type("text", Some(&info)), "int");
    info.styles.insert("gap".into(), Some("Number".into()));
    assert_eq!(binding_dest_type("gap", Some(&info)), "Number");
}

/// Synthetic model for the `hasMetadata` half of `uses_initialized`:
/// the class carries `[IMXMLObject]` (harvested inheriting flag) but no
/// `IMXMLObject` ancestor.
#[derive(Debug)]
struct MetadataOnlyModel;

impl ComponentModel for MetadataOnlyModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Label"
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Label" {
            return None;
        }
        let mut info = ComponentInfo {
            imxmlobject: true,
            ..Default::default()
        };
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
fn imxmlobject_metadata_alone_publishes_initialized() {
    // Java: `isAssignableTo(IMXMLObject) || hasMetadata(MD_IMXMLOBJECT,
    // true)` (`ValueInitializer.java:602-607`; `TypeTable.java:596-603`).
    // Metadata alone (no ancestor) takes the `initialized` publish.
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:Label id=\"m1\"/>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "MetaOnly");
    opts.component_model = Some(Arc::new(MetadataOnlyModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("temp.initialized(this, \"m1\")"),
        "metadata-only publish:\n{code}"
    );
}
