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
