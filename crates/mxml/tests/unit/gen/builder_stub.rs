//! Builder dispatch fidelity (`AbstractBuilder` / `DeclarationHandler` /
//! `ComponentAttributeHandler` / `DocumentBuilder` parity): unified
//! `processPropertyText` usage checks, `processRValueNodes` type
//! compatibility, `processStateAttributes`, scoped-name dispatch errors,
//! `parseRootAttributes` parsing, and root/declaration invalid-attribute
//! checks. Public API only, synthetic inputs.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo, ValidationError};
use flex_mxml::{GenOptions, generate, parse};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct StubModel {
    views: HashMap<String, ComponentInfo>,
}

fn prop(type_name: &str) -> PropertyInfo {
    PropertyInfo {
        type_name: Some(type_name.to_string()),
        writable: true,
        ..Default::default()
    }
}

impl StubModel {
    pub(crate) fn new(frame_factory: Option<String>) -> Self {
        let mut button = HashMap::new();
        button.insert("label".into(), prop("String"));
        // `mx.core.UIComponent.id` (String): a node-namespace-qualified
        // `s:id` resolves as this property (`ComponentBuilder.
        // qualifiedAttribute`, ComponentBuilder.java:306-311).
        button.insert("id".into(), prop("String"));
        let mut width = prop("Number");
        width.percent_proxy = true;
        width.percent_proxy_name = Some("percentWidth".into());
        button.insert("width".into(), width);
        button.insert("percentWidth".into(), prop("Number"));
        button.insert("alpha".into(), prop("Number"));
        button.insert("count".into(), prop("int"));
        button.insert("small".into(), prop("uint"));
        button.insert("flag".into(), prop("Boolean"));
        let mut source = prop("String");
        source.format = Some("File".into());
        button.insert("source".into(), source);
        button.insert("items".into(), prop("Vector.<String>"));
        let mut readonly = prop("int");
        readonly.writable = false;
        button.insert("numChildren".into(), readonly);
        let mut styles = HashMap::new();
        styles.insert("color".to_string(), Some("uint".to_string()));
        let mut button_info = ComponentInfo {
            properties: button,
            styles,
            effects: HashSet::from(["showEffect".to_string()]),
            default_property: Some("label".to_string()),
            events: HashSet::from(["click".to_string()]),
            ..Default::default()
        };
        button_info
            .style_formats
            .insert("color".to_string(), Some("Color".to_string()));
        let mut label = ComponentInfo::default();
        label.properties.insert("text".into(), prop("String"));
        let app = ComponentInfo {
            default_property: Some("mxmlContentFactory".into()),
            frame_factory_class: frame_factory,
            styles: HashMap::from([("backgroundColor".to_string(), Some("uint".to_string()))]),
            style_formats: HashMap::from([(
                "backgroundColor".to_string(),
                Some("Color".to_string()),
            )]),
            ..Default::default()
        };
        StubModel {
            views: [
                ("spark.components.Button".to_string(), button_info),
                ("spark.components.Label".to_string(), label),
                ("spark.components.Application".to_string(), app),
                ("mx.controls.Button".to_string(), ComponentInfo::default()),
            ]
            .into_iter()
            .collect(),
        }
    }

    pub(crate) fn plain() -> Self {
        Self::new(None)
    }
}

impl ComponentModel for StubModel {
    fn class_exists(&self, qname: &str) -> bool {
        self.views.contains_key(qname)
    }
    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        if qname == "mx.controls.Button" {
            // 2006 body views share the spark Button table under the mx name.
            let mut spark = self.views.get("spark.components.Button")?.clone();
            spark.default_property = None;
            return Some(spark);
        }
        self.views.get(qname).cloned()
    }
}

pub(crate) fn opts(model: StubModel, class: &str) -> GenOptions {
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(std::sync::Arc::new(model));
    opts
}

pub(crate) fn doc(body: &str) -> flex_mxml::dom::Document {
    parse(&format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">{body}</s:Application>"
    ))
    .unwrap()
}

pub(crate) fn root_doc(attrs: &str, body: &str) -> flex_mxml::dom::Document {
    parse(&format!(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" {attrs}>{body}</s:Application>"
    ))
    .unwrap()
}

pub(crate) fn errors(doc: &flex_mxml::dom::Document) -> Vec<ValidationError> {
    match generate(doc, &opts(StubModel::plain(), "Dispatch")) {
        Err(flex_mxml::r#gen::GenError::Validation { errors }) => errors,
        Ok(_) => panic!("expected validation errors"),
        Err(other) => panic!("expected validation errors, got {other}"),
    }
}

pub(crate) fn messages(doc: &flex_mxml::dom::Document) -> Vec<String> {
    errors(doc).into_iter().map(|e| e.message).collect()
}

pub(crate) fn code(doc: &flex_mxml::dom::Document) -> String {
    generate(doc, &opts(StubModel::plain(), "Dispatch"))
        .expect("must generate")
        .code
}
