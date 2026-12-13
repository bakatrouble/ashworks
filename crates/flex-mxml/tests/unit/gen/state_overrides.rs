//! State-specific initializers (`name.state`) become `mx.states`
//! override objects rather than base-instance assignments.
//!
//! Rules: `TextParser.analyzeScopedName` (TextParser.java:1141),
//! `ComponentBuilder.java:387-410`, `StatesModel.generatePropertyOverrides`
//! (StatesModel.java:767) and `registerStateSpecificEventHandler`
//! (StatesModel.java:808), `StandardDefs.java:272-274`.

use std::sync::Arc;

use flex_mxml::r#gen::{ComponentInfo, ComponentModel, PropertyInfo};
use flex_mxml::{GenOptions, generate, parse};

#[derive(Debug)]
struct OverrideModel;

impl ComponentModel for OverrideModel {
    fn class_exists(&self, q: &str) -> bool {
        q == "spark.components.Button"
    }

    fn component_info(&self, q: &str) -> Option<ComponentInfo> {
        if q != "spark.components.Button" {
            return None;
        }
        let mut info = ComponentInfo::default();
        info.properties.insert(
            "width".into(),
            PropertyInfo {
                type_name: Some("Number".into()),
                writable: true,
                ..Default::default()
            },
        );
        info.styles.insert("color".into(), Some("uint".into()));
        info.style_formats
            .insert("color".into(), Some("Color".into()));
        info.event_types
            .insert("click".into(), "flash.events.MouseEvent".into());
        Some(info)
    }
}

#[allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]
fn generated(body: &str, class: &str) -> String {
    let doc = parse(&format!(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>{body}\
         </s:Application>"
    ))
    .unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(OverrideModel));
    generate(&doc, &opts).unwrap().code
}

#[test]
fn scoped_property_and_style_become_state_overrides() {
    let code = generated(
        "<s:Button id=\"b1\" width.a=\"80\" color.b=\"#ff0000\"/>",
        "ScopedProps",
    );
    assert!(
        code.contains(
            "new mx.states.SetProperty().initializeFromObject({target: \"b1\", name: \"width\", value: 80})"
        ),
        "property override missing:\n{code}"
    );
    assert!(
        code.contains(
            "new mx.states.SetStyle().initializeFromObject({target: \"b1\", name: \"color\", value: 16711680})"
        ),
        "style override missing:\n{code}"
    );
    assert!(!code.contains("temp.width.a"), "no scoped inline:\n{code}");
    assert!(!code.contains("temp.color.b"), "no scoped inline:\n{code}");
}

#[test]
fn scoped_event_becomes_seteventhandler_override() {
    let code = generated(
        "<s:Button id=\"b1\" click=\"go(event)\" click.b=\"go(event)\"/>",
        "ScopedEvent",
    );
    assert!(
        code.contains("new mx.states.SetEventHandler().initializeFromObject("),
        "event override missing:\n{code}"
    );
    assert!(
        code.contains("originalHandlerFunction: __b1_click"),
        "base handler missing:\n{code}"
    );
    assert!(
        code.contains("handlerFunction: __b1_click_b"),
        "state handler missing:\n{code}"
    );
    assert!(
        code.contains("public function __b1_click_b(event:flash.events.MouseEvent):void"),
        "state handler method missing:\n{code}"
    );
    assert!(
        !code.contains("addEventListener(\"click.b\""),
        "no scoped listener:\n{code}"
    );
}

#[test]
fn scoped_name_outside_declared_states_stays_a_property() {
    // Java `ComponentBuilder.java:394` validates the state before
    // registering an override; an unknown state is not state-specific.
    let code = generated("<s:Button id=\"b1\" width.z=\"7\"/>", "UnknownState");
    assert!(
        !code.contains("SetProperty"),
        "unknown state override:\n{code}"
    );
    assert!(
        code.contains("temp.width.z = 7;"),
        "plain assignment:\n{code}"
    );
}
