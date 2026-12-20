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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let deep_button = symbol_with_layers("B", deep_folder_layers(DEEP, frame()), true);
    let symbols = vec![deep_button];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    // Shallow folder nesting still lowers (sprite path).
    let shallow = symbol_with_layers("S2", deep_folder_layers(2, frame()), false);
    let symbols = vec![shallow];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![group_symbol("BG", DEEP, true)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![group_symbol("G2", 2, false)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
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
    assert!(flex_xfl_compile::document_frame_scripts(&doc).is_empty());
    // Shallow folder nesting still surfaces the script.
    let doc = scripted(2);
    let scripts = flex_xfl_compile::document_frame_scripts(&doc);
    assert_eq!(scripts.len(), 1);
    assert_eq!(scripts[0].source, "stop();");
}

#[test]
fn boundary_folder_layers_at_cap() {
    // Flatten walks start at nesting 0 (`> 128` gates): F folders
    // put the leaf at nesting F — 128 lower, 129 gate (parse parity).
    let frame = || frame_with(vec![shape_element(rect_interior())], 0, None);
    for (folders, lowers) in [(127usize, true), (128, true), (129, false)] {
        let sym = symbol_with_layers("S", deep_folder_layers(folders, frame()), false);
        let symbols = vec![sym];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "sprite folders={folders}"
        );
        let sym = symbol_with_layers("B", deep_folder_layers(folders, frame()), true);
        let symbols = vec![sym];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "button folders={folders}"
        );
    }
}

#[test]
fn boundary_groups_at_cap() {
    // Group walks start at nesting 0: G groups put the leaf at
    // nesting G — 128 lower, 129 gate (parse parity).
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
    for (groups, lowers) in [(127usize, true), (128, true), (129, false)] {
        let symbols = vec![group_symbol("G", groups, false)];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "sprite groups={groups}"
        );
        let symbols = vec![group_symbol("BG", groups, true)];
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "button groups={groups}"
        );
    }
}

#[test]
fn boundary_symbol_chain_at_cap() {
    // Chains: S_k lowers at nesting k — 129 symbols put the leaf
    // at 128 (lowers), the 130th gates. Walk-only cap (symbols
    // live in separate XML files; no parse counterpart).
    let chain = |n: usize| {
        let mut symbols: Vec<flex_xfl::SymbolItem> = Vec::new();
        for i in 0..n.saturating_sub(1) {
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
            &format!("S{}", n - 1),
            timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame_with(vec![shape_element(rect_interior())], 0, None)],
            )]),
        ));
        symbols
    };
    for (n, lowers) in [(128usize, true), (129, true), (130, false)] {
        let symbols = chain(n);
        let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
        assert_eq!(
            lowerer.symbol_sprite(&symbols[0]).is_some(),
            lowers,
            "chain symbols={n}"
        );
    }
}

#[test]
fn boundary_frame_script_truncation_at_cap() {
    // Frame-script walk truncates (read-only surface, no error
    // channel): 128 folders surface the script, 129 truncate it.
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
    for (folders, present) in [(127usize, true), (128, true), (129, false)] {
        let doc = scripted(folders);
        assert_eq!(
            !flex_xfl_compile::document_frame_scripts(&doc).is_empty(),
            present,
            "folders={folders}"
        );
    }
}

#[test]
fn boundary_instance_slot_walk_at_cap() {
    // Slot walk truncates like frame scripts: named leaf inside
    // G groups records at nesting G — 128 present, 129 truncated.
    use std::cell::RefCell;
    use std::rc::Rc;
    let named_leaf_in_groups = |groups: usize| {
        let mut leaf = shape_element(rect_interior());
        leaf.name = Some("hero".to_string());
        let mut el = leaf;
        for _ in 0..groups {
            let mut group = shape_element(rect_interior());
            group.kind = flex_xfl::ElementKind::Group;
            group.shape = None;
            group.members = vec![el];
            el = group;
        }
        let mut frame = frame_with(vec![el], 0, None);
        frame.script = Some("stop();".to_string());
        flex_xfl::DomDocument {
            stage: flex_xfl::Stage::default(),
            raw_attrs: std::collections::BTreeMap::new(),
            folders: vec![],
            media: vec![],
            fonts: vec![],
            symbol_includes: vec![],
            timelines: vec![timeline_with(vec![layer_with(
                "L",
                flex_xfl::LayerType::Normal,
                vec![frame],
            )])],
        }
    };
    for (groups, present) in [(127usize, true), (128, true), (129, false)] {
        let doc = named_leaf_in_groups(groups);
        let captured: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let cap = captured.clone();
        let generator: flex_xfl_compile::TimelineGenerator<'_> = Box::new(move |req| {
            *cap.borrow_mut() = req.instance_slots.iter().map(|s| s.name.clone()).collect();
            Some(vec![1])
        });
        let _ = flex_xfl_compile::lower_document_with_generator(&doc, &[], generator, "Pkg_fla");
        assert_eq!(
            captured.borrow().iter().any(|n| n == "hero"),
            present,
            "groups={groups}"
        );
    }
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
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![symbol_with_frame(&|f| f.index = 999_999_999_999)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());

    let symbols = vec![symbol_with_frame(&|f| f.index = usize::MAX)];
    let mut lowerer = flex_xfl_compile::Lowerer::new(&symbols);
    assert!(lowerer.symbol_sprite(&symbols[0]).is_none());
}
