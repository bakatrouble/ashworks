//! Recursion depth-guard regression tests (Slice B audit): the
//! XFL lowering walks (folder layers, group members, symbol
//! chains, frame-script collection) must gate/truncate beyond
//! the nesting cap, never stack-overflow. Pre-fix measured
//! overflows: sprite group walk at depth 1000, symbol chains
//! at depth ~500 (debug test thread). Shallow nesting lowers.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, symbol_with,
    timeline_with,
};
use flex_xfl::Matrix2d;

const DEEP: usize = 1000;

fn deep_folder_layers(depth: usize, frame: flex_xfl::Frame) -> Vec<flex_xfl::Layer> {
    let mut layer = layer_with("leaf", flex_xfl::LayerType::Normal, vec![frame]);
    for i in 0..depth {
        let mut folder = layer_with(&format!("f{i}"), flex_xfl::LayerType::Folder, vec![]);
        folder.children = vec![layer];
        layer = folder;
    }
    vec![layer]
}

fn deep_group_element(depth: usize) -> flex_xfl::TimelineElement {
    let mut el = shape_element(rect_interior());
    for _ in 0..depth {
        let mut group = shape_element(rect_interior());
        group.kind = flex_xfl::ElementKind::Group;
        group.shape = None;
        group.members = vec![el];
        el = group;
    }
    el
}

fn symbol_with_layers(
    name: &str,
    layers: Vec<flex_xfl::Layer>,
    button: bool,
) -> flex_xfl::SymbolItem {
    let mut sym = symbol_with(name, timeline_with(layers));
    if button {
        sym.symbol_type = flex_xfl::SymbolType::Button;
    }
    sym
}

#[test]
fn deep_folder_layers_gate_sprite_and_button() {
    let frame = || frame_with(vec![shape_element(rect_interior())], 0, None);

    let deep = symbol_with_layers("S", deep_folder_layers(DEEP, frame()), false);
    let symbols = vec![deep];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let deep_button = symbol_with_layers("B", deep_folder_layers(DEEP, frame()), true);
    let symbols = vec![deep_button];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    // Shallow folder nesting still lowers (sprite path).
    let shallow = symbol_with_layers("S2", deep_folder_layers(2, frame()), false);
    let symbols = vec![shallow];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
}

#[test]
fn deep_groups_gate_sprite_and_button() {
    let group_symbol = |name: &str, depth: usize, button: bool| {
        symbol_with_layers(
            name,
            vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![deep_group_element(depth)], 0, None)],
            )],
            button,
        )
    };

    let symbols = vec![group_symbol("G", DEEP, false)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![group_symbol("BG", DEEP, true)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![group_symbol("G2", 2, false)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_some());
}

#[test]
fn deep_symbol_chain_gates_and_cycle_gates() {
    // Chain S0 -> S1 -> ... -> S{DEEP} (shape leaf): the depth
    // cap gates long before stack limits.
    let mut symbols: Vec<flex_xfl::SymbolItem> = Vec::new();
    for i in 0..DEEP {
        let el = instance_element(&format!("S{}", i + 1), Matrix2d::default());
        symbols.push(symbol_with(
            &format!("S{i}"),
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![el], 0, None)],
            )]),
        ));
    }
    symbols.push(symbol_with(
        &format!("S{DEEP}"),
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    ));
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    // Shallow chain still lowers.
    let leaf = symbol_with(
        "Leaf",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
        )]),
    );
    let mid_el = instance_element("Leaf", Matrix2d::default());
    let mid = symbol_with(
        "Mid",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![mid_el], 0, None)],
        )]),
    );
    let symbols = vec![leaf, mid];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[1]).is_some());

    // Self-instance cycle: pinned by the pre-existing
    // in-progress guard (xfl_sprite symbol_sprite).
    let self_el = instance_element("Self", Matrix2d::default());
    let selfish = symbol_with(
        "Self",
        timeline_with(vec![layer_with(
            "L",
            flex_xfl::LayerType::Normal,
            vec![frame_with(vec![self_el], 0, None)],
        )]),
    );
    let symbols = vec![selfish];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}

#[test]
fn deep_folder_frame_scripts_truncate() {
    let scripted = |depth: usize| {
        let mut frame = frame_with(vec![], 0, None);
        frame.script = Some("stop();".to_string());
        flex_xfl::DomDocument {
            stage: flex_xfl::Stage::default(),
            raw_attrs: std::collections::BTreeMap::new(),
            folders: vec![],
            media: vec![],
            fonts: vec![],
            symbol_includes: vec![],
            timelines: vec![timeline_with(deep_folder_layers(depth, frame))],
        }
    };
    // Beyond the cap the walk truncates (no error channel on
    // this read-only surface): the deep leaf script is absent.
    let doc = scripted(DEEP);
    assert!(flex_media::document_frame_scripts(&doc).is_empty());
    // Shallow folder nesting still surfaces the script.
    let doc = scripted(2);
    let scripts = flex_media::document_frame_scripts(&doc);
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].source, "stop();");
}

#[test]
fn absurd_frame_counts_gate_without_hanging() {
    // Mutation-audit regressions: huge duration/index values
    // previously spun the per-frame loops (hang) or overflowed
    // `index + duration` (debug panic at xfl_sprite total).
    // SWF num_frames is u16, so >65535 total frames gate early.
    let symbol_with_frame = |mutate: &dyn Fn(&mut flex_xfl::Frame)| {
        let mut frame = frame_with(vec![shape_element(rect_interior())], 0, None);
        mutate(&mut frame);
        symbol_with(
            "S",
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame],
            )]),
        )
    };

    let symbols = vec![symbol_with_frame(&|f| f.duration = u32::MAX)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![symbol_with_frame(&|f| f.index = 999_999_999_999)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![symbol_with_frame(&|f| f.index = usize::MAX)];
    let mut lowerer = flex_media::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}
