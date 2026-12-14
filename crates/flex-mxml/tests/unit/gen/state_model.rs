//! `StatesModel` / `StatesGenerator` shapes: `basedOn` fields,
//! state-companion pseudo-attributes, and state-filtered children.
//!
//! Rules: `StatesModel.State.generateDefinitionBody`
//! (StatesModel.java:1180-1211), `AbstractBuilder.processStateAttributes`
//! (AbstractBuilder.java:440-506), `registerStateSpecificNode` /
//! `constructAddItems` (StatesModel.java:178-268, 838-873),
//! `AddItemsOverride.generateDefinitionBody` (StatesModel.java:1462-1586),
//! `genSharedFactoriesAST` (StatesGenerator.java:138-179).

#![allow(
    clippy::unwrap_used,
    reason = "test helper: parse/generate must succeed for synthetic input"
)]

use flex_mxml::{GenOptions, generate, parse};

fn generated(source: &str, class: &str) -> String {
    let doc = parse(source).unwrap();
    generate(&doc, &GenOptions::new("", class)).unwrap().code
}

#[test]
fn state_based_on_is_emitted_after_name() {
    // `State.generateDefinitionBody` (StatesModel.java:1194-1211) emits
    // the State model's other property initializers (e.g. `basedOn`)
    // between `name` and `overrides`.
    let code = generated(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"normal\"/><s:State name=\"wide\" basedOn=\"normal\"/></s:states>\
         <s:Button id=\"b1\" label=\"x\"/>\
         </s:Application>",
        "BasedOn",
    );
    assert!(
        code.contains("new State({name: \"wide\", basedOn: \"normal\", overrides:"),
        "basedOn field missing:\n{code}"
    );
    assert!(
        code.contains("new State({name: \"normal\", overrides:"),
        "plain state shape changed:\n{code}"
    );
}

#[test]
fn state_companion_attrs_are_consumed_not_emitted() {
    // `AbstractBuilder.processStateAttributes` (AbstractBuilder.java:
    // 440-506) consumes `itemCreationPolicy`/`itemDestructionPolicy`
    // as compiler pseudo-attributes of a state-specific node; neither
    // is ever a property assignment on the instance.
    let code = generated(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:Button id=\"b1\" label=\"x\" includeIn=\"b\" \
         itemDestructionPolicy=\"never\" itemCreationPolicy=\"deferred\"/>\
         </s:Application>",
        "Companions",
    );
    assert!(
        !code.contains(".itemDestructionPolicy"),
        "destruction policy emitted as property:\n{code}"
    );
    assert!(
        !code.contains(".itemCreationPolicy"),
        "creation policy emitted as property:\n{code}"
    );
    assert!(
        code.contains("temp.label = \"x\";"),
        "plain property lost:\n{code}"
    );
}

#[test]
fn nested_filtered_children_get_additems_wiring() {
    // `registerStateSpecificNode` (StatesModel.java:178-268) works for
    // array-element children at any depth: the filtered child leaves
    // the parent's default content and gains an `AddItems` override
    // (`constructAddItems`, StatesModel.java:838-873) whose
    // destination is the parent model, followed by the shared
    // factory variable (`genSharedFactoriesAST`,
    // StatesGenerator.java:138-179).
    let code = generated(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"normal\"/><s:State name=\"wide\" basedOn=\"normal\"/></s:states>\
         <s:Group id=\"box\">\
         <s:Button id=\"b1\" label=\"one\"/>\
         <s:Button id=\"b2\" label=\"two\" includeIn=\"wide\"/>\
         <s:Label id=\"lab\" text=\"t\" excludeFrom=\"wide\"/>\
         </s:Group></s:Application>",
        "NestedStates",
    );
    let content_line = code
        .lines()
        .find(|l| l.contains("temp.mxmlContent = ["))
        .expect("group content line");
    assert!(
        content_line.contains("_NestedStates_Button1_i()"),
        "persistent child missing from content:\n{code}"
    );
    assert!(
        !content_line.contains("Button2") && !content_line.contains("Label1"),
        "filtered children stay in unconditional content:\n{code}"
    );
    assert!(
        code.contains(
            "var _NestedStates_Button2_factory:mx.core.DeferredInstanceFromFunction = \
             new mx.core.DeferredInstanceFromFunction(_NestedStates_Button2_i);"
        ),
        "shared factory var (method ref, no closure) missing:\n{code}"
    );
    assert!(
        code.contains(
            "new mx.states.AddItems().initializeFromObject({itemsFactory: \
             _NestedStates_Button2_factory, destination: \"box\", \
             propertyName: \"mxmlContent\", position: \"after\", relativeTo: [\"b1\"]})"
        ),
        "wide AddItems wiring missing:\n{code}"
    );
    assert!(
        code.contains(
            "new mx.states.AddItems().initializeFromObject({itemsFactory: \
             _NestedStates_Label1_factory, destination: \"box\", \
             propertyName: \"mxmlContent\", position: \"after\", relativeTo: [\"b1\"]})"
        ),
        "normal AddItems wiring missing:\n{code}"
    );
    assert!(!code.contains("_factory0"), "closure factory remains:\n{code}");
}

#[test]
fn root_filtered_children_use_shared_factories_and_reverse_additems() {
    // Root-level filtered children take the same shared-factory shape
    // with `destination: null` and no `propertyName`
    // (StatesModel.java:249-259); `State.addOverride` inserts each
    // `AddItems` at index 0 (StatesModel.java:1108-1111), so a state's
    // AddItems overrides appear in reverse registration order.
    let code = generated(
        "<s:Application xmlns:s=\"library://ns.adobe.com/flex/spark\">\
         <s:states><s:State name=\"a\"/><s:State name=\"b\"/></s:states>\
         <s:Button id=\"always\" label=\"A\"/>\
         <s:Button id=\"go\" label=\"G\" includeIn=\"b\"/>\
         <s:Button id=\"back\" label=\"B\" includeIn=\"b\"/>\
         </s:Application>",
        "RootStates",
    );
    assert!(
        code.contains(
            "var _RootStates_Button2_factory:mx.core.DeferredInstanceFromFunction = \
             new mx.core.DeferredInstanceFromFunction(_RootStates_Button2_i);"
        ),
        "shared factory var missing:\n{code}"
    );
    assert!(
        code.contains(
            "{itemsFactory: _RootStates_Button2_factory, destination: null, \
             position: \"after\", relativeTo: [\"always\"]}"
        ),
        "root AddItems shape wrong:\n{code}"
    );
    let back = code
        .find("_RootStates_Button3_factory, destination: null")
        .expect("back AddItems");
    let go = code
        .find("_RootStates_Button2_factory, destination: null")
        .expect("go AddItems");
    assert!(
        back < go,
        "state AddItems must be in reverse registration order:\n{code}"
    );
}
