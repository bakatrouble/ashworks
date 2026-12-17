//! FLEX-30 MXML codegen audit fixes (2026-12-15): manifest rows,
//! state-name validation, nested `fx:Declarations`/Library
//! restrictions, primitive `key` attributes, text-run initializers,
//! typed named-property emission, and anonymous-object primitives.

use std::sync::Arc;

use flex_mxml::dom::Node;
use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, Tag, generate, parse, resolve_tag_class};

const SPARK: &str = "library://ns.adobe.com/flex/spark";
const MX: &str = "library://ns.adobe.com/flex/mx";
const MXML_2006: &str = "http://www.adobe.com/2006/mxml";

fn tag(namespace: &str, prefix: &str, local: &str) -> Tag {
    Tag {
        prefix: prefix.to_string(),
        local: local.to_string(),
        namespace: namespace.to_string(),
        line: 1,
        col: 0,
        end_line: 1,
    }
}

fn resolved(namespace: &str, prefix: &str, local: &str) -> Option<String> {
    resolve_tag_class(&tag(namespace, prefix, local), None)
}

#[test]
fn manifest_rows_resolve_to_sdk_classes() {
    // `mx-manifest.xml` / `spark-manifest.xml` rows the catch-alls
    // previously mis-resolved.
    for (ns, prefix, local, class) in [
        (
            MX,
            "mx",
            "ArrayCollection",
            "mx.collections.ArrayCollection",
        ),
        (MX, "mx", "TitleWindow", "mx.containers.TitleWindow"),
        (MX, "mx", "FormHeading", "mx.containers.FormHeading"),
        (MX, "mx", "StringValidator", "mx.validators.StringValidator"),
        (MX, "mx", "DateFormatter", "mx.formatters.DateFormatter"),
        (
            MX,
            "mx",
            "CurrencyFormatter",
            "mx.formatters.CurrencyFormatter",
        ),
        (MX, "mx", "Box", "mx.containers.Box"),
        (MX, "mx", "Container", "mx.core.Container"),
        (MX, "mx", "UIComponent", "mx.core.UIComponent"),
        (MX, "mx", "Repeater", "mx.core.Repeater"),
        (MX, "mx", "PrintDataGrid", "mx.printing.PrintDataGrid"),
        (MX, "mx", "TraceTarget", "mx.logging.targets.TraceTarget"),
        (MX, "mx", "HTTPOperation", "mx.rpc.http.Operation"),
        (SPARK, "s", "Spacer", "mx.controls.Spacer"),
        (SPARK, "s", "Module", "spark.modules.Module"),
        (SPARK, "s", "Animation", "spark.effects.animation.Animation"),
        (
            SPARK,
            "s",
            "GridItemRenderer",
            "spark.components.gridClasses.GridItemRenderer",
        ),
        (SPARK, "s", "Transform", "mx.geom.Transform"),
        (SPARK, "s", "Stroke", "mx.graphics.Stroke"),
    ] {
        assert_eq!(
            resolved(ns, prefix, local).as_deref(),
            Some(class),
            "{prefix}:{local}"
        );
    }
    // No `DateFormatter`/`PhoneFormatter` row in `spark-manifest.xml`:
    // the catch-all class does not exist, so resolution stays lenient
    // there (the driver reports it unresolvable) — never guess.
    assert_eq!(
        resolved(SPARK, "s", "DateFormatter").as_deref(),
        Some("spark.components.DateFormatter")
    );
    // `mx:Object` is an anonymous literal like `fx:Object`.
    assert_eq!(
        resolved(MXML_2006, "mx", "Object").as_deref(),
        Some("Object")
    );
}

#[derive(Debug)]
struct AuditModel;

impl ComponentModel for AuditModel {
    fn class_exists(&self, q: &str) -> bool {
        matches!(
            q,
            "spark.components.Application"
                | "spark.components.Label"
                | "spark.components.Group"
                | "spark.components.Button"
                | "mx.collections.ArrayCollection"
        )
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if !self.class_exists(q) {
            return None;
        }
        let mut info = ComponentInfo::default();
        match q {
            "spark.components.Application" => {
                info.default_property = Some("mxmlContent".to_string());
                info.properties.insert(
                    "mxmlContent".into(),
                    PropertyInfo {
                        type_name: Some("Array".into()),
                        writable: true,
                        array_element_type: Some("mx.core.IVisualElement".into()),
                        ..Default::default()
                    },
                );
            }
            "spark.components.Label" => {
                info.ancestors.insert("mx.core.IVisualElement".into());
                info.default_property = Some("text".to_string());
                info.properties.insert(
                    "text".into(),
                    PropertyInfo {
                        type_name: Some("String".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            "spark.components.Group" => {
                info.ancestors.insert("mx.core.IVisualElement".into());
                info.default_property = Some("mxmlContent".to_string());
                info.properties.insert(
                    "mxmlContent".into(),
                    PropertyInfo {
                        type_name: Some("Array".into()),
                        writable: true,
                        array_element_type: Some("mx.core.IVisualElement".into()),
                        ..Default::default()
                    },
                );
            }
            "spark.components.Button" => {
                info.ancestors.insert("mx.core.IVisualElement".into());
                for (name, ty, proxy) in [
                    ("width", "Number", Some("percentWidth")),
                    ("enabled", "Boolean", None),
                    ("label", "String", None),
                ] {
                    info.properties.insert(
                        name.into(),
                        PropertyInfo {
                            type_name: Some(ty.into()),
                            writable: true,
                            percent_proxy: proxy.is_some(),
                            percent_proxy_name: proxy.map(str::to_string),
                            ..Default::default()
                        },
                    );
                }
            }
            "mx.collections.ArrayCollection" => {
                info.default_property = Some("source".to_string());
                info.properties.insert(
                    "source".into(),
                    PropertyInfo {
                        type_name: Some("Array".into()),
                        writable: true,
                        ..Default::default()
                    },
                );
            }
            _ => {}
        }
        Some(info)
    }
}

#[allow(clippy::unwrap_used, reason = "test helper: fixtures are known-valid")]
fn gen_audit(body: &str) -> Result<String, String> {
    let text = format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" \
         xmlns:mx=\"library://ns.adobe.com/flex/mx\">{body}</s:Application>"
    );
    let doc = parse(&text).map_err(|e| e.to_string())?;
    let mut opts = GenOptions::new("", "Audit");
    opts.component_model = Some(Arc::new(AuditModel));
    generate(&doc, &opts)
        .map(|g| g.code)
        .map_err(|e| e.to_string())
}

#[test]
fn duplicate_state_name_rejected() {
    let err = gen_audit("<s:states><s:State name='a'/><s:State name='a'/></s:states>").unwrap_err();
    assert!(err.contains("Multiple definitions for state 'a'."), "{err}");
}

#[test]
fn invalid_state_name_rejected() {
    for bad in ["", "a b"] {
        let err = gen_audit(&format!("<s:states><s:State name='{bad}'/></s:states>")).unwrap_err();
        assert!(
            err.contains(&format!("'{bad}' is not a valid identifier.")),
            "{err}"
        );
    }
}

#[test]
fn nested_declarations_rejected() {
    let err = gen_audit(
        "<fx:Declarations><fx:Declarations><fx:String id='s1'>hi</fx:String>\
         </fx:Declarations></fx:Declarations>",
    )
    .unwrap_err();
    assert!(
        err.contains("is not allowed to follow '<fx:Declarations>'"),
        "{err}"
    );
}

#[test]
fn definition_in_declarations_rejected() {
    let err = gen_audit(
        "<fx:Declarations><fx:Definition name='D'><s:Button/></fx:Definition>\
         </fx:Declarations>",
    )
    .unwrap_err();
    assert!(
        err.contains("is not allowed to follow '<fx:Declarations>'"),
        "{err}"
    );
}

#[test]
fn library_in_group_rejected() {
    let err = gen_audit(
        "<s:Group><fx:Library><fx:Definition name='D'><s:Button/></fx:Definition>\
         </fx:Library></s:Group>",
    )
    .unwrap_err();
    assert!(
        err.contains("is not allowed to follow '<s:Group>'"),
        "{err}"
    );
}

#[test]
fn two_text_runs_are_multiple_initializers() {
    let err = gen_audit("<s:Label id='l'>pre<![CDATA[mid]]></s:Label>").unwrap_err();
    assert_eq!(
        err.matches("Multiple initializer values for default property, 'text'")
            .count(),
        2,
        "{err}"
    );
}

#[test]
fn group_two_runs_are_array_element_errors() {
    let err = gen_audit("<s:Group>one<![CDATA[two]]></s:Group>").unwrap_err();
    assert_eq!(
        err.matches(
            "type Object is not assignable to target Array element type mx.core.IVisualElement"
        )
        .count(),
        2,
        "{err}"
    );
}

#[test]
fn named_property_text_is_typed() {
    let code = gen_audit(
        "<s:Button id='bb'><s:width>50%</s:width><s:enabled>false</s:enabled>\
         <s:label>hi</s:label></s:Button>",
    )
    .unwrap();
    assert!(code.contains("temp.percentWidth = 50.0;"), "{code}");
    assert!(code.contains("temp.enabled = false;"), "{code}");
    assert!(code.contains("temp.label = \"hi\";"), "{code}");
}

#[test]
fn nested_object_primitive_child_emits() {
    let code = gen_audit(
        "<fx:Declarations><fx:Object id='o'><fx:a>1</fx:a>\
         <fx:b><fx:String>2</fx:String></fx:b></fx:Object></fx:Declarations>",
    )
    .expect("nested fx:Object primitive must generate");
    assert!(code.contains("b: \"2\""), "{code}");
}

#[test]
fn object_component_grandchild_emits_factory_call() {
    // Element grandchildren of an `fx:Object` dynamic property are
    // rvalues (`processRValueNodes`, `AbstractBuilder.java:917-1050`):
    // a component grandchild materializes through its factory, not
    // as a folded key/value pair.
    let code = gen_audit(
        "<fx:Declarations><fx:Object id='o'>\
         <fx:a><s:Button label='x'/></fx:a></fx:Object></fx:Declarations>",
    )
    .expect("component grandchild must generate");
    assert!(code.contains("{a: _Audit_Button1_c()}"), "{code}");
    assert!(!code.contains("{Button:"), "{code}");
}

#[test]
fn object_array_and_mixed_grandchildren_emit_values() {
    // A bare `<fx:Array>` child is the dynamic property `Array`; a
    // text+component mix coerces to an array in document order
    // (`OkCoerceToArray`, `AbstractBuilder.java:949-955`).
    let code = gen_audit(
        "<fx:Declarations><fx:Object id='o'>\
         <fx:Array><fx:String>a</fx:String></fx:Array>\
         <fx:b>hi<s:Button label='y'/></fx:b></fx:Object></fx:Declarations>",
    )
    .expect("array and mixed grandchildren must generate");
    assert!(code.contains("Array: [\"a\"]"), "{code}");
    assert!(code.contains("b: [\"hi\", _Audit_Button1_c()]"), "{code}");
}

#[test]
fn declaration_array_collection_single_array_source_unwrapped() {
    let code = gen_audit(
        "<fx:Declarations><s:ArrayCollection id='ac'><fx:Array>\
         <fx:Object><fx:k>v</fx:k></fx:Object></fx:Array></s:ArrayCollection>\
         </fx:Declarations>",
    )
    .expect("array collection must generate");
    assert!(code.contains("temp.source = [{k: \"v\"}];"), "{code}");
}

#[test]
fn text_runs_coalesce_entities() {
    // Entity/character references are one SAX run in the reference
    // (`MxmlScanner.characters`); the port tokenizer coalesces them,
    // so the label default takes a single text initializer.
    let code = gen_audit("<s:Label id='l'>a &amp; &#65;</s:Label>").unwrap();
    assert!(code.contains("a & A"), "{code}");
    // And the DOM carries one text node for the run.
    let text = "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
        xmlns:s=\"library://ns.adobe.com/flex/spark\">\
        <s:Label id='l'>a &amp; &#65;</s:Label></s:Application>";
    let doc = parse(text).unwrap();
    let Node::Application { children, .. } = &doc.root else {
        panic!("root");
    };
    let label = children
        .iter()
        .find_map(|c| match c {
            Node::Component { tag, children, .. } if tag.local == "Label" => Some(children),
            _ => None,
        })
        .expect("label");
    let texts: Vec<&String> = label
        .iter()
        .filter_map(|c| match c {
            Node::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1, "{texts:?}");
}
