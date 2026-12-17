//! Slice-3 tests: `Distances` +
//! `SwitchedFillSidesFixerFloat` (FLEX-157
//! lane=shapefix).

use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::math::distances::Distances;
use ffdec_lib::flash::xfl::shapefixer::switched_fill_sides_fixer_float_fix::fix_switched_fills;

fn square(offset: f64) -> Vec<BezierEdge> {
    vec![
        BezierEdge::line(offset, 0.0, offset + 10.0, 0.0),
        BezierEdge::line(offset + 10.0, 0.0, offset + 10.0, 10.0),
        BezierEdge::line(offset + 10.0, 10.0, offset, 10.0),
        BezierEdge::line(offset, 10.0, offset, 0.0),
    ]
}

#[test]
fn distsances_batch_distance() {
    let a = square(0.0);
    let b = square(5.0);
    let distance = Distances::get_batch_distance(&a, &b);
    assert!((distance - 5.0).abs() < 1e-9, "distance={distance}");
    assert_eq!(Distances::get_batch_distance(&a, &a), 0.0);
    assert_eq!(Distances::get_batch_distance(&[], &a), f64::MAX);
    assert_eq!(Distances::get_batch_distance(&[], &[]), 0.0);
}

#[test]
fn switched_float_swaps_fill_sides() {
    // Square wound with positive shoelace area but
    // its fill recorded on side 0: the fixer moves
    // it to side 1 (first-edge write-back quirk).
    let mut shapes = vec![square(0.0)];
    let mut fill0 = vec![1_i64];
    let mut fill1 = vec![0_i64];
    let layers = vec![0_i64];
    fix_switched_fills(&mut shapes, &mut fill0, &mut fill1, &layers);
    assert_eq!((fill0[0], fill1[0]), (0, 1));

    // Stroke-only shape is untouched.
    let mut shapes2 = vec![square(20.0)];
    let mut fill0b = vec![0_i64];
    let mut fill1b = vec![0_i64];
    fix_switched_fills(&mut shapes2, &mut fill0b, &mut fill1b, &[0]);
    assert_eq!((fill0b[0], fill1b[0]), (0, 0));
}
