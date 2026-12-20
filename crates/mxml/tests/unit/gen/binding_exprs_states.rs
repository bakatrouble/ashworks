//! `_bindingExprs` destination-model filter, the `currentState`
//! single-emission guard, and the empty-array assignment for
//! all-state-filtered default content.
//!
//! Java rules:
//! * `generateBindingExprsFunction` (ImplementationGenerator.java:
//!   779-828) opens with `var destination;` and emits
//!   `destinationProperty = sourceExpression` only for bindings
//!   whose destination model is null — `fx:Binding` tags
//!   (DocumentBuilder.java:337-339) and attribute two-way
//!   counterparts (MxmlDocument.java:897-902), never plain
//!   attribute bindings (AbstractBuilder.java:561-563).
//! * `StatesModel.setInitialState` (StatesModel.java:139-150)
//!   defaults `currentState` to the first state only when the
//!   root does not already carry the property.
//! * Default-property nodes that are all state-filtered still
//!   create the synthetic array model (`ComponentBuilder.java:
//!   445-447`, `OkCoerceToArray` at AbstractBuilder.java:949-955),
//!   so the empty array assignment/factory is emitted.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use flex_mxml::r#gen::{ComponentInfo, ComponentModel};
use flex_mxml::{GenOptions, generate, parse};

/// `Panel` carries `[DefaultProperty("mxmlContentFactory")]`
/// (`SkinnableContainer.as:231`); the harvested SWC view supplies
/// it in real compiles.
#[derive(Debug)]
struct PanelModel;

impl ComponentModel for PanelModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Panel"
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Panel" {
            return None;
        }
        Some(ComponentInfo {
            default_property: Some("mxmlContentFactory".to_string()),
            ..Default::default()
        })
    }
}

fn generate_main(source: &str) -> String {
    let doc = parse(source).unwrap();
    generate(&doc, &GenOptions::new("", "Main")).unwrap().code
}

fn binding_exprs_body(code: &str) -> &str {
    let start = code
        .find("_Main_bindingExprs")
        .expect("_bindingExprs present");
    let rest = &code[start..];
    let end = rest.find("watcherSetupUtil").unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn binding_exprs_only_fx_binding_lines() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[[Bindable] public var title:String = \"hi\";]]></fx:Script>\
         <fx:Declarations><fx:String id=\"who\">world</fx:String></fx:Declarations>\
         <fx:Binding source=\"who\" destination=\"title\"/>\
         <s:VGroup><s:Button id=\"b\" label=\"{title}\"/>\
         <s:Label text=\"{title} {who}\"/></s:VGroup>\
         </s:Application>",
    );
    let body = binding_exprs_body(&code);
    assert!(
        body.contains("var destination;"),
        "bindingExprs opens with var destination:\n{body}"
    );
    assert!(
        body.contains("title = who;"),
        "fx:Binding forward line present:\n{body}"
    );
    assert!(
        !body.contains("b.label"),
        "attribute binding must not appear in bindingExprs:\n{body}"
    );
    assert!(
        !body.contains(".text ="),
        "attribute binding must not appear in bindingExprs:\n{body}"
    );
}

#[test]
fn explicit_current_state_emitted_once() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\" currentState=\"b\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:VGroup><s:Button includeIn=\"a\"/></s:VGroup>\
         </s:Application>",
    );
    assert_eq!(
        code.matches("this.currentState = \"b\";").count(),
        1,
        "explicit currentState emitted exactly once:\n{code}"
    );
    assert!(
        !code.contains("this.currentState = \"a\";"),
        "first-state default must not duplicate the explicit attribute:\n{code}"
    );
}

#[test]
fn implicit_current_state_defaults_to_first() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:Button includeIn=\"a\"/>\
         </s:Application>",
    );
    assert_eq!(
        code.matches("this.currentState = \"a\";").count(),
        1,
        "implicit currentState defaults to the first state once:\n{code}"
    );
}

#[test]
fn all_filtered_content_assigns_empty_array() {
    let code = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:VGroup><s:Button id=\"b\" includeIn=\"a\"/>\
         <s:Label excludeFrom=\"b\"/></s:VGroup>\
         </s:Application>",
    );
    assert!(
        code.contains("temp.mxmlContent = [];"),
        "all-filtered default content assigns the empty array:\n{code}"
    );
}

#[test]
fn autogenerated_endpoint_is_inspectable() {
    // `AbstractBuilder.registerModel` (AbstractBuilder.java:
    // 1658-1662): state-ensured autogenerated declarations carry
    // `[Inspectable]`; plain binding endpoints (declared via
    // `BindingExpression` -> `ensureDeclaration(model)`,
    // `MxmlDocument.java:312-317`) and explicit ids do not (unless
    // `Object`-typed).
    let filtered = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[[Bindable] public var title:String = \"hi\";]]></fx:Script>\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:VGroup><s:Label text=\"{title}\" excludeFrom=\"b\"/>\
         <s:Button id=\"b\" label=\"x\"/></s:VGroup>\
         </s:Application>",
    );
    assert!(
        filtered.contains("[Inspectable]\n/**\n * @private\n **/\n    public var _Main_Label1"),
        "state-filtered autogenerated member is inspectable:\n{filtered}"
    );
    assert!(
        !filtered.contains("[Inspectable]\n\t/**\n * @private\n **/\n    public var b "),
        "explicit-id member is not inspectable:\n{filtered}"
    );
    let endpoint = generate_main(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <fx:Script><![CDATA[[Bindable] public var title:String = \"hi\";]]></fx:Script>\
         <s:VGroup><s:Label text=\"{title}\"/><s:Button id=\"b\" label=\"x\"/></s:VGroup>\
         </s:Application>",
    );
    assert!(
        !endpoint.contains("[Inspectable]\n/**\n * @private\n **/\n    public var _Main_Label1"),
        "binding-endpoint-only autogenerated member is not inspectable:\n{endpoint}"
    );
    assert!(
        endpoint.contains("public var _Main_Label1"),
        "endpoint member still declared:\n{endpoint}"
    );
}

#[test]
fn all_filtered_factory_content_materializes_empty_factory() {
    let doc = parse(
        "<s:Application xmlns:fx=\"http://ns.adobe.com/mxml/2009\" \
         xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:Panel><s:Button includeIn=\"a\"/></s:Panel>\
         </s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "Main");
    opts.component_model = Some(std::sync::Arc::new(PanelModel));
    let code = generate(&doc, &opts).unwrap().code;
    assert!(
        code.contains("temp.mxmlContentFactory = new mx.core.DeferredInstanceFromFunction("),
        "all-filtered factory content keeps its factory:\n{code}"
    );
    assert!(
        code.contains("var temp : Array = [];"),
        "factory body is the empty array:\n{code}"
    );
}
