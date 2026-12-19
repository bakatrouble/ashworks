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

/// Like [`generated`] but with a caller-supplied `<s:states>` block and
/// optional caller-supplied root attributes.
#[expect(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]
fn generated_states(states: &str, root_attrs: &str, body: &str, class: &str) -> String {
    let doc = parse(&format!(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\"{root_attrs}>\
         <s:states>{states}</s:states>{body}\
         </s:Application>"
    ))
    .unwrap();
    let mut opts = GenOptions::new("", class);
    opts.component_model = Some(Arc::new(OverrideModel));
    generate(&doc, &opts).unwrap().code
}

#[expect(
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
        code.contains("public function __b1_click_b(event: flash.events.MouseEvent): void"),
        "state handler method missing:\n{code}"
    );
    assert!(
        !code.contains("addEventListener(\"click.b\""),
        "no scoped listener:\n{code}"
    );
}

#[test]
fn scoped_name_outside_declared_states_is_rejected() {
    // Java `ComponentBuilder.java:394` validates the state before
    // dispatching the base name: an undeclared state logs
    // `StateResolutionError` (`MxmlDocument.java:1088-1096`) and the
    // attribute is never dispatched (`InvalidStateSpecificValue`
    // family, `compiler_en.properties:328`).
    let doc = parse(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:Button id=\"b1\" width.z=\"7\"/></s:Application>",
    )
    .unwrap();
    let mut opts = GenOptions::new("", "UnknownState");
    opts.component_model = Some(Arc::new(OverrideModel));
    let err = generate(&doc, &opts).unwrap_err();
    assert_eq!(
        err.to_string(),
        "State 'z' was referenced without being declared."
    );
}

#[test]
fn state_groups_field_expansion_and_extra_props() {
    // `getGroupsForState` / stateGroups field (StatesModel.java:977-992,
    // 1213-1227); group expansion in `generatePropertyOverrides`
    // (StatesModel.java:769) and `consolidateStateNames` (ibid.:582-586);
    // "other" State initializers (ibid.:1194-1211).
    let code = generated_states(
        "<s:State name=\"a\" stateGroups=\"grp\" custom=\"v\"/>\
         <s:State name=\"b\" stateGroups=\"grp\" basedOn=\"a\"/>\
         <s:State name=\"c\"/>",
        "",
        "<s:Button id=\"b1\" width.grp=\"80\"/><s:Button id=\"b2\" includeIn=\"grp\"/>",
        "Grouped",
    );
    assert!(
        code.contains("stateGroups: [\"grp\"]"),
        "stateGroups field missing:\n{code}"
    );
    // `width.grp` expands to one SetProperty per member state.
    let hits = code
        .matches(
            "new mx.states.SetProperty().initializeFromObject({target: \"b1\", \
                  name: \"width\", value: 80})",
        )
        .count();
    assert_eq!(hits, 2, "group-expanded overrides:\n{code}");
    // `includeIn='grp'` AddItems lands in a and b only: the shared
    // factory is wired once per targeted state.
    let factory_hits = code
        .matches("itemsFactory: _Grouped_Button2_factory")
        .count();
    assert_eq!(factory_hits, 2, "group includeIn:\n{code}");
    // Extra State property initializers ride between name and
    // stateGroups (StatesModel.java:1194-1227).
    assert!(code.contains("custom: \"v\""), "extra prop:\n{code}");
    assert!(code.contains("basedOn: \"a\""), "basedOn:\n{code}");
}

#[test]
fn base_value_data_bound_and_root_target_omission() {
    // `isBaseValueDataBound` when the base property carries a binding
    // (StatesModel.java:1659-1672; Model.java:392-399) and no `target`
    // when the context is the document root (StatesModel.java:1674-1677).
    let code = generated_states(
        "<s:State name=\"a\"/><s:State name=\"b\"/>",
        " width.a=\"80\"",
        "<s:Button id=\"b1\" width=\"{count}\" width.b=\"90\"/>",
        "BoundBase",
    );
    assert!(
        code.contains(
            "new mx.states.SetProperty().initializeFromObject({isBaseValueDataBound: true, \
             target: \"b1\", name: \"width\", value: 90})"
        ),
        "isBaseValueDataBound missing:\n{code}"
    );
    assert!(
        code.contains(
            "new mx.states.SetProperty().initializeFromObject({name: \"width\", value: 80})"
        ),
        "root target omission:\n{code}"
    );
}

#[test]
fn clear_directive_omits_value_and_handler() {
    // `@Clear()` (StatesModel.java:1650, 1845): SetProperty drops the
    // value field; SetEventHandler drops handlerFunction (the base
    // handler removal stays via originalHandlerFunction).
    let code = generated(
        "<s:Button id=\"b1\" color.a=\"@Clear()\" click=\"go(event)\" click.b=\"@Clear()\"/>",
        "Cleared",
    );
    assert!(
        code.contains(
            "new mx.states.SetStyle().initializeFromObject({target: \"b1\", name: \"color\"})"
        ),
        "clear style override:\n{code}"
    );
    assert!(
        code.contains(
            "new mx.states.SetEventHandler().initializeFromObject({target: \"b1\", \
             name: \"click\", originalHandlerFunction: __b1_click})"
        ),
        "clear event override:\n{code}"
    );
    assert!(
        !code.contains("handlerFunction: __b1_click_b"),
        "clear must not wire a handler:\n{code}"
    );
}

#[test]
fn bound_state_value_gets_declaration_and_binding_init() {
    // `postProcessBindingInstance` (StatesModel.java:880-920): a bound
    // state value becomes a declared override instance whose `value`
    // the binding drives; the generated value is `undefined`
    // (ibid.:1750-1755) behind the declaration cast (ibid.:1782-1792),
    // and `genBindingInitializersAST` executes its bindings after the
    // states array (StatesGenerator.java:197-233).
    let code = generated("<s:Button id=\"b1\" width.b=\"{count}\"/>", "BoundState");
    assert!(
        code.contains(
            "_BoundState_SetProperty1 = mx.states.SetProperty(new \
             mx.states.SetProperty().initializeFromObject({target: \"b1\", name: \"width\", \
             value: undefined}))"
        ),
        "declaration-cast override:\n{code}"
    );
    assert!(
        code.contains(
            "mx.binding.BindingManager.executeBindings(this, \
             \"_BoundState_SetProperty1\", _BoundState_SetProperty1);"
        ),
        "binding initializer:\n{code}"
    );
    assert!(
        code.contains("public var _BoundState_SetProperty1: mx.states.SetProperty;"),
        "declaration member:\n{code}"
    );
    assert!(
        code.contains("\"_BoundState_SetProperty1.value\""),
        "binding destination:\n{code}"
    );
}

#[test]
fn scoped_two_way_value_clones_one_way_without_reverse() {
    // `postProcessBindingInstance` clones the binding as a fresh
    // one-way `BindingExpression(source, xmlLineNumber, document)`
    // (`StatesModel.java:894-897`, `BindingExpression.java:97-104`):
    // a `@{…}` scoped value drives the override declaration's
    // `value` but generates no reverse store to the source (the
    // reference emits a single `Binding` for the clone — probed
    // against `mxmlc` 4.16.1 for getter-only and setter sources
    // alike, both exit 0).
    for source in ["count", "rw"] {
        let code = generated(
            &format!("<s:Button id=\"b1\" width.b=\"@{{{source}}}\"/>"),
            "ScopedTwoWay",
        );
        assert!(
            code.contains("\"_ScopedTwoWay_SetProperty1.value\""),
            "clone destination missing for {source}:\n{code}"
        );
        assert!(
            !code.contains("twoWayCounterpart"),
            "scoped clone must not link a counterpart for {source}:\n{code}"
        );
        assert!(
            !code.contains(&format!("{source} = _sourceFunctionReturnValue")),
            "scoped clone must not reverse-assign {source}:\n{code}"
        );
        assert!(
            !code.contains(&format!("{source} = _ScopedTwoWay_SetProperty1.value")),
            "scoped clone must not initialize from the declaration for {source}:\n{code}"
        );
    }
}

#[test]
fn transient_and_immediate_additems_fields() {
    // `itemDestructionPolicy="auto"` marks the model transient
    // (AbstractBuilder.java:476-484) -> `destructionPolicy: "auto"`
    // leads the AddItems object (StatesModel.java:1470-1477);
    // `itemCreationPolicy="immediate"` registers early init
    // (AbstractBuilder.java:468-474) -> `{symbol}_factory.getInstance()`
    // after the states array (StatesGenerator.java:255-281).
    let code = generated(
        "<s:Button id=\"b2\" includeIn=\"b\" itemDestructionPolicy=\"auto\" \
         itemCreationPolicy=\"immediate\"/>",
        "Transient",
    );
    assert!(
        code.contains("destructionPolicy: \"auto\", itemsFactory:"),
        "destructionPolicy entry:\n{code}"
    );
    assert!(
        code.contains("_Transient_Button1_factory.getInstance();"),
        "immediate init:\n{code}"
    );
}

#[test]
fn legacy_state_overrides_generate() {
    // `v05-mx-states-overrides` shape: a `State` whose children are all
    // legacy override elements (`AddChild`, `SetProperty`, …) is valid
    // and generates; only a visual child is the reference rejection
    // (covered by `nested_state_content_rejected`).
    let doc = parse(
        "<mx:Application xmlns:mx=\"http://www.adobe.com/2006/mxml\">\
         <mx:states><mx:State name=\"in\" basedOn=\"out\">\
         <mx:AddChild relativeTo=\"{p}\"><mx:Button id=\"extra\"/></mx:AddChild>\
         <mx:SetProperty target=\"{p}\" name=\"title\" value=\"hi\"/>\
         <mx:RemoveChild target=\"{bye}\"/>\
         </mx:State></mx:states>\
         <mx:Panel id=\"p\" title=\"t\"/>\
         </mx:Application>",
    )
    .unwrap();
    let code = generate(&doc, &GenOptions::new("", "LegacyStates"))
        .expect("legacy override states must generate")
        .code;
    // `StatesGenerator` emits state factories with `basedOn` plus the
    // `overrides` array, and one supporting factory per override element.
    assert!(code.contains("temp.basedOn = \"out\";"), "{code}");
    assert!(code.contains("temp.overrides = ["), "{code}");
    assert!(code.contains("new mx.states.AddChild();"), "{code}");
    assert!(
        code.contains("temp.targetFactory = new mx.core.DeferredInstanceFromFunction("),
        "{code}"
    );
    assert!(code.contains("temp.name = \"title\";"), "{code}");
    assert!(code.contains("temp.value = \"hi\";"), "{code}");
    assert!(code.contains("import mx.states.SetProperty;"), "{code}");
    // Autogenerated override members and their target bindings.
    assert!(
        code.contains("public var _LegacyStates_AddChild1"),
        "{code}"
    );
    assert!(
        code.contains("_LegacyStates_AddChild1.relativeTo"),
        "{code}"
    );
    assert!(code.contains("_LegacyStates_SetProperty1.target"), "{code}");
    assert!(
        code.contains("this.states = [_LegacyStates_State1_c()];"),
        "{code}"
    );
    // MXML 2006 does not implement `IStateClient2` (StatesModel.java:109).
    assert!(!code.contains("IStateClient2"), "{code}");
}
