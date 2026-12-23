//! `MorphShapeFixer` hole
//! extraction, similar merging, opposite-fill
//! merging.

use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::types::fill_style_array::FillStyleArray;
use ffdec_lib::flash::types::line_style_array::LineStyleArray;
use ffdec_lib::flash::xfl::shapefixer::morph_shape_fixer::MorphShapeFixer;
use ffdec_lib::flash::xfl::shapefixer::shape_fixer::{BeforeHandleInputs, BeforeHandleOutputs};

fn square_edges(x0: f64, y0: f64, x1: f64, y1: f64, ccw: bool) -> Vec<BezierEdge> {
    // CW in screen coords (shoelace > 0): (x0,y0)->(x1,y0)->(x1,y1)->(x0,y1)
    // CCW: reverse order.
    let cw = vec![
        BezierEdge::line(x0, y0, x1, y0),
        BezierEdge::line(x1, y0, x1, y1),
        BezierEdge::line(x1, y1, x0, y1),
        BezierEdge::line(x0, y1, x0, y0),
    ];
    if ccw {
        cw.iter().rev().map(BezierEdge::reverse).collect()
    } else {
        cw
    }
}

#[test]
fn morph_hole_extracted_with_original_winding() {
    // One shape: outer CW square (fill0=1) plus inner CCW square.
    let mut outer = square_edges(0.0, 0.0, 40.0, 40.0, false);
    outer.extend(square_edges(15.0, 15.0, 25.0, 25.0, true));
    let mut shapes = vec![outer];
    let mut fill0 = vec![1_i32];
    let mut fill1 = vec![0_i32];
    let mut lines = vec![0_i32];
    let mut layers = vec![0_i32];
    MorphShapeFixer::before_handle(
        &BeforeHandleInputs {
            shape_num: 3,
            base_fill_styles: &FillStyleArray::default(),
            base_line_styles: &LineStyleArray::V1(Vec::new()),
        },
        &mut BeforeHandleOutputs {
            shapes: &mut shapes,
            fill_styles0: &mut fill0,
            fill_styles1: &mut fill1,
            line_styles: &mut lines,
            layers: &mut layers,
            fill_style_layers: &mut Vec::new(),
            line_style_layers: &mut Vec::new(),
        },
    );
    assert_eq!(shapes.len(), 2, "hole becomes its own shape");
    assert_eq!(shapes[0].len(), 4, "outer edges remain");
    assert_eq!(shapes[1].len(), 4, "hole edges moved");
    assert_eq!((fill0[1], fill1[1]), (0, 1));
    // Inserted hole keeps the ORIGINAL (pre-reversal) CCW edges:
    // CCW square_edges starts at (25,15) after reversal in the
    // helper (rev of CW), whose first edge begins at (25,15) and
    // ends at (15,15)... the batch stored the edges as collected.
    let first = &shapes[1][0];
    assert_eq!(
        (first.get_begin_point().x, first.get_begin_point().y),
        (15.0, 15.0),
        "hole first edge begin: {first:?}"
    );
}

#[test]
fn morph_similar_identical_paths_deduped() {
    let mut shapes = vec![
        square_edges(0.0, 0.0, 10.0, 10.0, false),
        square_edges(0.0, 0.0, 10.0, 10.0, false),
    ];
    let mut fill0 = vec![1_i32, 1];
    let mut fill1 = vec![0_i32, 0];
    let mut lines = vec![0_i32, 0];
    let mut layers = vec![0_i32, 0];
    MorphShapeFixer::before_handle(
        &BeforeHandleInputs {
            shape_num: 3,
            base_fill_styles: &FillStyleArray::default(),
            base_line_styles: &LineStyleArray::V1(Vec::new()),
        },
        &mut BeforeHandleOutputs {
            shapes: &mut shapes,
            fill_styles0: &mut fill0,
            fill_styles1: &mut fill1,
            line_styles: &mut lines,
            layers: &mut layers,
            fill_style_layers: &mut Vec::new(),
            line_style_layers: &mut Vec::new(),
        },
    );
    assert_eq!(shapes[0].len(), 4);
    assert!(
        shapes[1].is_empty(),
        "duplicate similar path removed: {:?}",
        shapes[1]
    );
}

#[test]
fn morph_opposite_fillstyles_merged_single_edge() {
    let mut shapes = vec![
        vec![BezierEdge::line(0.0, 0.0, 10.0, 0.0)],
        vec![BezierEdge::line(0.0, 0.0, 10.0, 0.0)],
    ];
    let mut fill0 = vec![1_i32, 0];
    let mut fill1 = vec![0_i32, 1];
    let mut lines = vec![0_i32, 0];
    let mut layers = vec![0_i32, 0];
    MorphShapeFixer::before_handle(
        &BeforeHandleInputs {
            shape_num: 3,
            base_fill_styles: &FillStyleArray::default(),
            base_line_styles: &LineStyleArray::V1(Vec::new()),
        },
        &mut BeforeHandleOutputs {
            shapes: &mut shapes,
            fill_styles0: &mut fill0,
            fill_styles1: &mut fill1,
            line_styles: &mut lines,
            layers: &mut layers,
            fill_style_layers: &mut Vec::new(),
            line_style_layers: &mut Vec::new(),
        },
    );
    assert_eq!(shapes.len(), 1, "opposite-fill duplicates merged");
    assert_eq!((fill0[0], fill1[0]), (1, 1));
}
