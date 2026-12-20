//! Attribute/initializer validation against a stub component model
//! (public API only).
//!
//! Each case mirrors a fabricated exit-code case: with a model present,
//! the lowering collects positioned `ValidationError`s instead of
//! emitting blindly; without one the unchecked behavior stays.

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, GenError, PropertyInfo, ValidationError};
use flex_mxml::{GenOptions, generate, parse};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
struct StubModel {
    views: HashMap<String, ComponentInfo>,
}

impl StubModel {
    fn button_view() -> ComponentInfo {
        let mut properties = HashMap::new();
        properties.insert(
            "label".to_string(),
            PropertyInfo {
                type_name: Some("String".to_string()),
                writable: true,
                percent_proxy: false,
                bindable: false,
                bindable_events: Vec::new(),
                ..Default::default()
            },
        );
        properties.insert(
            "width".to_string(),
            PropertyInfo {
                type_name: Some("Number".to_string()),
                writable: true,
                percent_proxy: true,
                percent_proxy_name: Some("percentWidth".to_string()),
                bindable: false,
                bindable_events: Vec::new(),
                ..Default::default()
            },
        );
        properties.insert(
            "icon".to_string(),
            PropertyInfo {
                type_name: Some("Object".to_string()),
                writable: true,
                percent_proxy: false,
                bindable: false,
                bindable_events: Vec::new(),
                ..Default::default()
            },
        );
        properties.insert(
            "alpha".to_string(),
            PropertyInfo {
                type_name: Some("Number".to_string()),
                writable: true,
                percent_proxy: false,
                bindable: false,
                bindable_events: Vec::new(),
                ..Default::default()
            },
        );
        properties.insert(
            "numChildren".to_string(),
            PropertyInfo {
                type_name: Some("int".to_string()),
                writable: false,
                percent_proxy: false,
                bindable: false,
                bindable_events: Vec::new(),
                ..Default::default()
            },
        );
        let mut styles = HashMap::new();
        styles.insert("color".to_string(), Some("uint".to_string()));
        styles.insert("textAlign".to_string(), Some("String".to_string()));
        let mut effects = HashSet::new();
        effects.insert("showEffect".to_string());
        ComponentInfo {
            properties,
            methods: HashSet::new(),
            styles,
            effects,
            excludes: vec![("textAlign".to_string(), "style".to_string())],
            default_property: Some("label".to_string()),
            ancestors: HashSet::new(),
            events: HashSet::from(["click".to_string()]),
            deprecated: None,
            class_bindable: false,
            ..Default::default()
        }
    }

    fn button() -> Self {
        StubModel {
            views: [("spark.components.Button".to_string(), Self::button_view())]
                .into_iter()
                .collect(),
        }
    }
}

impl ComponentModel for StubModel {
    fn class_exists(&self, qname: &str) -> bool {
        self.views.contains_key(qname)
    }

    fn component_info(&self, qname: &str) -> Option<ComponentInfo> {
        self.views.get(qname).cloned()
    }
}

fn opts_with_model() -> GenOptions {
    let mut opts = GenOptions::new("", "Validate");
    opts.component_model = Some(std::sync::Arc::new(StubModel::button()));
    opts
}

fn doc(body: &str) -> Result<flex_mxml::dom::Document, flex_mxml::ParseError> {
    parse(&format!(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">{body}</s:Application>"
    ))
}

fn validation_messages(doc: &flex_mxml::dom::Document) -> Vec<ValidationError> {
    match generate(doc, &opts_with_model()) {
        Err(GenError::Validation { errors }) => errors,
        Ok(_) => panic!("expected validation errors"),
        Err(other) => panic!("expected validation errors, got {other}"),
    }
}

#[test]
fn unknown_attribute_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" noSuchProp=\"1\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Cannot resolve attribute 'noSuchProp' for component type spark.components.Button."
    );
    assert_eq!(errors[0].line, 1);
}

#[test]
fn unknown_qualified_attribute_rejected() {
    // Fabricated `e42-qualified-attr` shape: a prefixed unknown
    // attribute reports the local part plus the resolved namespace
    // URI (`UnknownQualifiedAttribute`).
    let errors = validation_messages(&doc("<s:Button id=\"b1\" s:nope=\"1\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Cannot resolve attribute 'nope' in namespace 'library://ns.adobe.com/flex/spark' \
         for component type spark.components.Button."
    );
    assert_eq!(errors[0].line, 1);
}

#[test]
fn readonly_property_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" numChildren=\"3\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].message, "Property 'numChildren' is read-only.");
}

#[test]
fn bad_number_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" width=\"wide\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Initializer for 'width': cannot parse value of type Number from text 'wide'."
    );
}

#[test]
fn malformed_percent_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" width=\"12%%x\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Initializer for 'width': invalid percentage expression: 12%%x."
    );
}

#[test]
fn percent_without_proxy_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" alpha=\"50%\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Initializer for 'alpha': percentages are not allowed here."
    );
}

#[test]
fn percent_with_proxy_accepted() {
    let code = generate(
        &doc("<s:Button id=\"b1\" width=\"50%\"/>").unwrap(),
        &opts_with_model(),
    )
    .expect("percent width must generate")
    .code;
    assert!(code.contains("percentWidth"), "{code}");
}

#[test]
fn embed_on_object_property_accepted() {
    // `TextParser.java:1007-1017`: @Embed is allowed when String is
    // assignable to the lvalue type — `Object` qualifies (e.g.
    // `BitmapImage.source`, here the stub Button's `icon`).
    let generated = generate(
        &doc("<s:Button id=\"b1\" icon=\"@Embed(source='d.jpg')\"/>").unwrap(),
        &opts_with_model(),
    );
    assert!(
        generated.is_ok(),
        "Object-typed @Embed must generate, got {generated:?}"
    );
}

#[test]
fn embed_on_number_rejected() {
    let errors = validation_messages(
        &doc("<s:Button id=\"b1\" width=\"@Embed(source='d.png')\"/>").unwrap(),
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Initializer for 'width': @Embed may not be used with type Number."
    );
}

#[test]
fn duplicate_property_initializer_rejected_with_default_note() {
    let errors = validation_messages(
        &doc("<s:Button id=\"b1\" label=\"a\"><s:label>b</s:label></s:Button>").unwrap(),
    );
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "Multiple initializers for property 'label'. (note: 'label' is the default property of 'spark.components.Button')."
    );
}

#[test]
fn excluded_style_rejected() {
    let errors = validation_messages(&doc("<s:Button id=\"b1\" textAlign=\"center\"/>").unwrap());
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "The style 'textAlign' is excluded by type 'spark.components.Button'."
    );
}

#[test]
fn no_model_keeps_unchecked_lowering() {
    // Without a component model the unchecked behavior stays:
    // everything
    // lowers blindly, no validation errors.
    let code = generate(
        &doc("<s:Button id=\"b1\" noSuchProp=\"1\"/>").unwrap(),
        &GenOptions::new("", "Unchecked"),
    )
    .expect("unchecked lowering must generate")
    .code;
    assert!(code.contains("noSuchProp"), "{code}");
}

/// FormItem-shaped stub: `helpContent` is Array-typed.
fn form_item_model() -> StubModel {
    let mut help = ComponentInfo::default();
    help.properties.insert(
        "helpContent".to_string(),
        PropertyInfo {
            type_name: Some("Array".to_string()),
            writable: true,
            percent_proxy: false,
            bindable: false,
            bindable_events: Vec::new(),
            ..Default::default()
        },
    );
    let mut label = StubModel::button_view();
    label.properties.insert(
        "text".to_string(),
        PropertyInfo {
            type_name: Some("String".to_string()),
            writable: true,
            percent_proxy: false,
            bindable: false,
            bindable_events: Vec::new(),
            ..Default::default()
        },
    );
    StubModel {
        views: [
            ("spark.components.FormItem".to_string(), help),
            ("spark.components.Label".to_string(), label),
        ]
        .into_iter()
        .collect(),
    }
}

#[test]
fn single_child_for_array_named_property_accepted() {
    // Regression (spark-form blessed case): a single Label inside the
    // Array-typed `helpContent` must auto-wrap, not reject.
    let doc = doc("<s:FormItem><s:helpContent><s:Label text=\"x\"/></s:helpContent></s:FormItem>")
        .unwrap();
    let mut opts = GenOptions::new("", "Validate");
    opts.component_model = Some(std::sync::Arc::new(form_item_model()));
    generate(&doc, &opts).expect("single child for Array property must generate");
}
