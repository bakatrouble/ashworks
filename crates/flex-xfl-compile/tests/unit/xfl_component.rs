//! Component-symbol gate pins (escape hatch): FFDec
//! evidence shows a published component is a sprite +
//! `SymbolClass` class binding + PlaceObject instance
//! parameter initializers — none of which this lowering
//! owns — so `DOMComponentItem` symbols gate whole-symbol
//! before emission, with or without linkage attrs, and
//! documents instancing one gate too. Ordinary symbols
//! are unchanged.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};

fn component_symbol(name: &str, linked: bool) -> flex_xfl::SymbolItem {
    let mut symbol = symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    symbol.symbol_type = flex_xfl::SymbolType::Component;
    if linked {
        symbol.linkage_attrs.insert(
            "linkageClassName".to_string(),
            "fl.controls.Button".to_string(),
        );
        symbol.raw_attrs.insert(
            "actionscriptClass".to_string(),
            "fl.controls.Button".to_string(),
        );
    }
    symbol
}

#[test]
fn component_symbol_gates_before_emission() {
    let symbols = vec![
        component_symbol("CompPlain", false),
        component_symbol("CompLinked", true),
    ];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    for symbol in &symbols {
        assert!(
            lowerer.symbol_sprite(symbol).is_none(),
            "{} gates",
            symbol.name.as_deref().unwrap_or("?")
        );
    }
    assert!(lowerer.defs().is_empty(), "no orphan defs on gate");
}

#[test]
fn document_instancing_component_gates() {
    let doc = flex_xfl::DomDocument {
        stage: flex_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "Main",
            flex_xfl::LayerType::Normal,
            vec![frame_with(
                vec![instance_element(
                    "CompLinked",
                    flex_xfl::Matrix2d::default(),
                )],
                0,
                None,
            )],
        )])],
    };
    let symbols = vec![component_symbol("CompLinked", true)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.document_tags(&doc).is_none());
}

#[test]
fn ordinary_symbol_same_timeline_still_lowers() {
    // The gate is component-typed only: the identical
    // timeline as a graphic symbol lowers a sprite.
    let symbol = symbol_with(
        "PlainComp",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
    assert!(
        lowerer
            .defs()
            .iter()
            .any(|t| matches!(t, swf::Tag::DefineSprite(_))),
        "ordinary symbol emits its sprite"
    );
}

#[test]
fn component_definition_with_params_still_gates() {
    // Parse-and-preserve landed (follow-up 78): the
    // typed payload rides the symbol, but lowering
    // still gates whole-symbol (no class-binding /
    // initializer owner).
    let mut symbol = component_symbol("CompParams", true);
    symbol.component_params = vec![flex_xfl::ComponentParam {
        id: "label".to_string(),
        inspectable: [("defaultValue".to_string(), "OK".to_string())].into(),
    }];
    symbol.parameters_xml = Some("<property id=\"label\"/>".to_string());
    let symbols = vec![symbol];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
    assert!(lowerer.defs().is_empty());
}
