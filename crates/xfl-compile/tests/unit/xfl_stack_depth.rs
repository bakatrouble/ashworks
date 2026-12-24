//! Stack-position depth assignment and merge runs:
//! mask groups sit at their stack position (layers
//! below a group stay below its masked layers), slots
//! are assigned by layer position rather than first
//! appearance, and shapes only merge across a
//! stack-consecutive run with no placement between.

use super::xfl::{
    frame_with, instance_element, layer_with, shape_element, symbol_with, timeline_with,
};
use super::xfl_merge::{clip_placements, defined_shapes, masked_layer, plain_rect, sprite_places};
use super::xfl_span::placements_of;
use ash_xfl::Matrix2d;

#[test]
fn mask_group_with_layer_below_keeps_base_below_masked() {
    // A mask group above a base layer in the stack (the
    // sclera-below-iris pattern): the base shape keeps the
    // lowest depth, masked content sits above the mask,
    // and only layers above the group follow the clip.
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(plain_rect("#FF0000"))],
                0,
                None,
            )],
        )]),
    );
    let outline = layer_with(
        "Outline",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#000000"))],
            0,
            None,
        )],
    );
    let mask = layer_with(
        "Mask",
        ash_xfl::LayerType::Mask,
        vec![frame_with(
            vec![shape_element(plain_rect("#00FF00"))],
            0,
            None,
        )],
    );
    let fill = masked_layer("Fill", 1, instance_element("Inner", Matrix2d::default()));
    let base = layer_with(
        "Base",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#0000FF"))],
            0,
            None,
        )],
    );
    let outer = symbol_with("Outer", timeline_with(vec![outline, mask, fill, base]));
    let symbols = vec![inner, outer];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        clip_placements(&lowerer, id),
        vec![(1, None), (2, Some(5)), (3, None), (6, None)]
    );
}

#[test]
fn shapes_do_not_merge_across_instance_between_them() {
    // Shape below an instance and shape above it in the
    // stack must not merge into one char at the top shape's
    // depth (that would move the lower shape above the
    // instance).
    let inner = symbol_with(
        "Inner",
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame_with(
                vec![shape_element(plain_rect("#FF0000"))],
                0,
                None,
            )],
        )]),
    );
    let top = layer_with(
        "Top",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#00FF00"))],
            0,
            None,
        )],
    );
    let mid = layer_with(
        "Mid",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![instance_element("Inner", Matrix2d::default())],
            0,
            None,
        )],
    );
    let bottom = layer_with(
        "Bottom",
        ash_xfl::LayerType::Normal,
        vec![frame_with(
            vec![shape_element(plain_rect("#000000"))],
            0,
            None,
        )],
    );
    let outer = symbol_with("Outer", timeline_with(vec![top, mid, bottom]));
    let symbols = vec![inner, outer];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[1]).expect("sprite");
    assert_eq!(
        sprite_places(&lowerer, id),
        [(1, 2, None), (2, 2, None), (3, 2, None)]
    );
    // Bottom shape, instance art, top shape: three chars.
    assert_eq!(defined_shapes(&lowerer).len(), 3);
}

#[test]
fn late_bottom_layer_keeps_its_stack_depth() {
    // The bottom layer's first element lands on frame 1;
    // depth assignment follows stack position, so the top
    // layer keeps depth 2 on frame 0 (not depth 1 by
    // first-appearance).
    let mut top_frame = frame_with(vec![shape_element(plain_rect("#00FF00"))], 0, None);
    top_frame.duration = 2;
    let top = layer_with("Top", ash_xfl::LayerType::Normal, vec![top_frame]);
    let bottom = layer_with(
        "Bottom",
        ash_xfl::LayerType::Normal,
        vec![
            frame_with(vec![], 0, None),
            frame_with(vec![shape_element(plain_rect("#000000"))], 1, None),
        ],
    );
    let symbol = symbol_with("Late", timeline_with(vec![top, bottom]));
    let symbols = vec![symbol];
    let mut lowerer = ash_xfl_compile::Lowerer::new(&symbols);
    let id = lowerer.symbol_sprite(&symbols[0]).expect("sprite");
    assert_eq!(placements_of(&lowerer, id), [(2, 0, false), (2, 0, false)]);
}
