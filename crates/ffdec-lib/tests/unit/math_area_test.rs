//! Slice-4 tests: `flash/math/area`
//! (`BezierArea` CAG ops, fill rules, iterator)
//! (FLEX-157 lane=shapefix).

use ffdec_lib::flash::math::area::{AffineTransform, BezierArea, WindingRule};
use ffdec_lib::flash::math::point2d::Point2d;
use ffdec_lib::flash::xfl::shapefixer::path_area::PathSegment;

fn pt(x: f64, y: f64) -> Point2d {
    Point2d::new(x, y)
}

fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<PathSegment> {
    vec![
        PathSegment::MoveTo(pt(x0, y0)),
        PathSegment::LineTo(pt(x1, y0)),
        PathSegment::LineTo(pt(x1, y1)),
        PathSegment::LineTo(pt(x0, y1)),
        PathSegment::Close,
    ]
}

#[test]
fn bezier_area_square_basics() {
    let area = BezierArea::from_path(&square(0.0, 0.0, 10.0, 10.0), WindingRule::EvenOdd);
    assert!(!area.is_empty());
    assert!(area.is_singular());
    assert!(area.is_polygonal());
    let bounds = area.get_bounds2d();
    assert_eq!(
        (bounds.x, bounds.y, bounds.width, bounds.height),
        (0.0, 0.0, 10.0, 10.0)
    );
    assert!(area.contains(5.0, 5.0));
    assert!(!area.contains(15.0, 5.0));
    assert!(area.contains_rect(2.0, 2.0, 5.0, 5.0));
    assert!(!area.contains_rect(2.0, 2.0, 20.0, 5.0));
    assert!(area.intersects_rect(9.0, 9.0, 5.0, 5.0));
    assert!(!area.intersects_rect(20.0, 20.0, 5.0, 5.0));
    let segments = area.path_segments();
    assert!(segments.iter().any(|s| matches!(s, PathSegment::MoveTo(_))));
    assert!(segments.iter().any(|s| matches!(s, PathSegment::Close)));
}

#[test]
fn bezier_area_cag_ops() {
    let a = BezierArea::from_path(&square(0.0, 0.0, 10.0, 10.0), WindingRule::EvenOdd);
    let b = BezierArea::from_path(&square(5.0, 5.0, 15.0, 15.0), WindingRule::EvenOdd);
    let far = BezierArea::from_path(&square(30.0, 30.0, 40.0, 40.0), WindingRule::EvenOdd);

    let mut intersection = a.clone();
    intersection.intersect(&b);
    assert!(!intersection.is_empty());
    assert!(intersection.contains(7.5, 7.5));
    assert!(!intersection.contains(2.5, 2.5));

    let mut disjoint = a.clone();
    disjoint.intersect(&far);
    assert!(disjoint.is_empty());

    let mut difference = a.clone();
    difference.subtract(&a);
    assert!(difference.is_empty());

    let mut difference2 = b.clone();
    difference2.subtract(&a);
    assert!(!difference2.is_empty());
    assert!(difference2.contains(12.5, 12.5));
    assert!(!difference2.contains(7.5, 7.5));

    let mut union = a.clone();
    union.add(&far);
    assert!(!union.is_singular());
    assert!(union.contains(35.0, 35.0));

    let mut xor = a.clone();
    xor.exclusive_or(&a);
    assert!(xor.is_empty());

    assert!(a.equals_area(&a.clone()));
    assert!(!a.equals_area(&b));
}

#[test]
fn bezier_area_fill_rules_and_bowtie() {
    // Donut: outer + inner square, same winding.
    let mut donut = square(0.0, 0.0, 20.0, 20.0);
    donut.extend(square(5.0, 5.0, 15.0, 15.0));
    let even_odd = BezierArea::from_path(&donut, WindingRule::EvenOdd);
    assert!(even_odd.contains(2.5, 10.0), "ring is filled");
    assert!(!even_odd.contains(10.0, 10.0), "even-odd hole");
    let nonzero = BezierArea::from_path(&donut, WindingRule::NonZero);
    assert!(nonzero.contains(10.0, 10.0), "non-zero same-winding fills");

    // Bowtie self-intersection splits into two lobes.
    let bowtie = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::LineTo(pt(10.0, 10.0)),
        PathSegment::LineTo(pt(10.0, 0.0)),
        PathSegment::LineTo(pt(0.0, 10.0)),
        PathSegment::Close,
    ];
    let area = BezierArea::from_path(&bowtie, WindingRule::EvenOdd);
    assert!(area.contains(2.0, 5.0), "left lobe");
    assert!(area.contains(8.0, 5.0), "right lobe");
}

#[test]
fn bezier_area_curves_and_transform() {
    // Arch: line up, quad over, line down.
    let arch = vec![
        PathSegment::MoveTo(pt(0.0, 10.0)),
        PathSegment::LineTo(pt(0.0, 0.0)),
        PathSegment::QuadTo(pt(10.0, -10.0), pt(20.0, 0.0)),
        PathSegment::LineTo(pt(20.0, 10.0)),
        PathSegment::Close,
    ];
    let area = BezierArea::from_path(&arch, WindingRule::EvenOdd);
    assert!(!area.is_empty());
    assert!(!area.is_polygonal());
    assert!(area.contains(10.0, 5.0));

    // Cubic blob.
    let blob = vec![
        PathSegment::MoveTo(pt(0.0, 0.0)),
        PathSegment::CubicTo(pt(0.0, 10.0), pt(10.0, 10.0), pt(10.0, 0.0)),
        PathSegment::Close,
    ];
    let blob_area = BezierArea::from_path(&blob, WindingRule::EvenOdd);
    assert!(!blob_area.is_empty());
    assert!(blob_area.contains(5.0, 3.0));

    let square_area = BezierArea::from_path(&square(0.0, 0.0, 10.0, 10.0), WindingRule::EvenOdd);
    let moved = square_area.create_transformed_area(&AffineTransform::translate(100.0, 50.0));
    let bounds = moved.get_bounds2d();
    assert_eq!((bounds.x, bounds.y), (100.0, 50.0));
    assert!(moved.contains(105.0, 55.0));
    assert!(!moved.contains(5.0, 5.0));
}
