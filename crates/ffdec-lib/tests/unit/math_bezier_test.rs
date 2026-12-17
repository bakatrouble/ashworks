//! Math port tests: `Polynomial`, `BezierUtils`,
//! `Intersections`, `BezierEdge` (FLEX-157
//! lane=shapefix prerequisites for shapefixer).

use ffdec_lib::flash::math::bezier_edge::BezierEdge;
use ffdec_lib::flash::math::bezier_utils::BezierUtils;
use ffdec_lib::flash::math::intersections::Intersections;
use ffdec_lib::flash::math::point2d::{Point2d, java_round};
use ffdec_lib::flash::math::polynomial::Polynomial;

fn p(x: f64, y: f64) -> Point2d {
    Point2d::new(x, y)
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn java_round_half_up_toward_positive_infinity() {
    assert_eq!(java_round(2.5), 3.0);
    assert_eq!(java_round(-2.5), -2.0);
    assert_eq!(java_round(-2.6), -3.0);
    assert_eq!(java_round(2.4), 2.0);
}

#[test]
fn polynomial_linear_quadratic_cubic_quartic_roots() {
    let mut linear = Polynomial::new(&[2.0, -5.0]);
    let roots = linear.get_roots();
    assert_eq!(roots.len(), 1);
    assert!(approx(roots[0], 2.5));

    let mut quad = Polynomial::new(&[1.0, -5.0, 6.0]);
    let mut roots = quad.get_roots();
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(roots.len(), 2);
    assert!(approx(roots[0], 2.0) && approx(roots[1], 3.0));

    let mut cubic = Polynomial::new(&[1.0, -6.0, 11.0, -6.0]);
    let mut roots = cubic.get_roots();
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(roots.len(), 3);
    assert!(approx(roots[0], 1.0) && approx(roots[1], 2.0) && approx(roots[2], 3.0));

    let mut quartic = Polynomial::new(&[1.0, -10.0, 35.0, -50.0, 24.0]);
    let mut roots = quartic.get_roots();
    roots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(roots.len(), 4, "roots: {roots:?}");
    for (root, expect) in roots.iter().zip([1.0, 2.0, 3.0, 4.0]) {
        assert!(approx(*root, expect), "root {root} != {expect}");
    }
}

#[test]
fn intersections_line_line_and_bezier_line() {
    let pts = Intersections::intersect_line_line(
        &p(0.0, 0.0),
        &p(10.0, 0.0),
        &p(5.0, -5.0),
        &p(5.0, 5.0),
        true,
    );
    assert_eq!(pts.len(), 1);
    assert!(approx(pts[0].x, 5.0) && approx(pts[0].y, 0.0));

    // Quad (0,0)(5,10)(10,0) meets y=5 at (5,5).
    let pts = Intersections::intersect_bezier2_line(
        &p(0.0, 0.0),
        &p(5.0, 10.0),
        &p(10.0, 0.0),
        &p(0.0, 5.0),
        &p(10.0, 5.0),
    );
    assert!(
        pts.iter().any(|q| approx(q.x, 5.0) && approx(q.y, 5.0)),
        "points: {pts:?}"
    );
}

#[test]
fn intersections_bezier_bezier_crossing() {
    let pts = Intersections::intersect_bezier2_bezier2(
        &p(0.0, 0.0),
        &p(10.0, 0.0),
        &p(10.0, 10.0),
        &p(0.0, 10.0),
        &p(10.0, 10.0),
        &p(10.0, 0.0),
    );
    assert!(
        pts.iter()
            .any(|q| (q.x - 9.142_135_6).abs() < 1e-3 && approx(q.y, 5.0)),
        "points: {pts:?}"
    );
}

#[test]
fn bezier_edge_split_reverse_round_shrink() {
    let line = BezierEdge::line(0.0, 0.0, 10.0, 0.0);
    let parts = line.split_list(&[0.25, 0.75]);
    assert_eq!(parts.len(), 3);
    assert!(approx(parts[0].get_end_point().x, 2.5));
    assert!(approx(parts[1].get_begin_point().x, 2.5));
    assert!(approx(parts[2].get_end_point().x, 10.0));

    let quad = BezierEdge::quad(0.0, 0.0, 5.0, 10.0, 10.0, 0.0);
    let rev = quad.reverse();
    assert!(quad.equals_reverse(&rev));
    assert!(approx(rev.get_begin_point().x, 10.0));
    assert_eq!(rev.points.len(), 3);

    let mut collinear = BezierEdge::quad(0.0, 0.0, 5.0, 0.0, 10.0, 0.0);
    collinear.shrink_to_line();
    assert_eq!(collinear.points.len(), 2);

    let mut overshoot = BezierEdge::quad(0.0, 0.0, 15.0, 0.0, 10.0, 0.0);
    overshoot.shrink_to_line();
    assert_eq!(overshoot.points.len(), 3);

    let mut rounded = BezierEdge::line(1.26, 2.24, 3.0, 4.0);
    rounded.round_n(2.0);
    assert!(approx(rounded.points[0].x, 1.5) && approx(rounded.points[0].y, 2.0));
    assert!(!rounded.is_empty());
    assert!(BezierEdge::line(1.0, 1.0, 1.0, 1.0).is_empty());
}

#[test]
fn bezier_edge_intersects_y_at_and_bbox() {
    let a = BezierEdge::line(0.0, 0.0, 10.0, 10.0);
    let b = BezierEdge::line(0.0, 10.0, 10.0, 0.0);
    let (mut t1, mut t2, mut pts) = (Vec::new(), Vec::new(), Vec::new());
    assert!(a.intersects(&b, &mut t1, &mut t2, &mut pts));
    assert!(
        pts.iter().any(|q| approx(q.x, 5.0) && approx(q.y, 5.0)),
        "{pts:?}"
    );
    assert!(t1.iter().any(|t| approx(*t, 0.5)), "{t1:?}");

    let quad = BezierEdge::quad(0.0, 0.0, 5.0, 10.0, 10.0, 0.0);
    assert!(approx(quad.y_at(5.0), 5.0));
    let bbox = quad.bbox();
    assert!(approx(bbox.x, 0.0) && approx(bbox.width(), 10.0));
    assert!(approx(bbox.y, 0.0) && approx(bbox.height(), 5.0));

    let t =
        BezierUtils::closest_point_to_bezier(p(5.0, 5.0), p(0.0, 0.0), p(5.0, 10.0), p(10.0, 0.0));
    assert!(approx(t, 0.5), "t={t}");
    let on = BezierUtils::point_at(0.5, p(0.0, 0.0), p(5.0, 10.0), p(10.0, 0.0));
    assert!(approx(on.x, 5.0) && approx(on.y, 5.0));
}
