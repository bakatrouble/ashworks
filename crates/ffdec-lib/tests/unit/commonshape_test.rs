// SPDX-License-Identifier: LGPL-3.0-or-later
//! commonshape Point/ExportRectangle/Matrix
//! (FLEX-220 tags2 slice 14; Java
//! `exporters/commonshape/{Point,ExportRectangle,Matrix}.java`).

use ffdec_lib::flash::exporters::commonshape::export_rectangle::ExportRectangle;
use ffdec_lib::flash::exporters::commonshape::matrix::Matrix;
use ffdec_lib::flash::exporters::commonshape::point::Point;
use ffdec_lib::flash::types::matrix::Matrix as SwfMatrix;
use ffdec_lib::flash::types::rect::Rect;

#[test]
fn point_basics() {
    let point = Point::new(1.0, 2.0);
    assert_eq!(point.to_string(), "[1.0,2.0]");
    assert_eq!(point.distance_to(&Point::new(4.0, 6.0)), 5.0);
    assert_eq!(point, Point::new(1.0, 2.0));
    assert_ne!(point, Point::new(1.0, 3.0));
    // Java hashCode chain shape (stable for equal points).
    assert_eq!(point.hash_code(), Point::new(1.0, 2.0).hash_code());
}

#[test]
fn export_rectangle_basics() {
    let rect = ExportRectangle::from_rect(&Rect::new(10, 110, 20, 120));
    assert_eq!(rect.get_width(), 100.0);
    assert_eq!(rect.get_height(), 100.0);
    assert!(rect.contains_point(&Point::new(10.0, 20.0)));
    assert!(rect.contains_point(&Point::new(110.0, 120.0)));
    assert!(!rect.contains_point(&Point::new(111.0, 60.0)));
    assert_eq!(rect, ExportRectangle::new(10.0, 20.0, 110.0, 120.0));
}

#[test]
fn matrix_instances_and_transform() {
    let identity = Matrix::new();
    assert_eq!(identity.transform_xy(3.0, 4.0), Point::new(3.0, 4.0));

    let translated = Matrix::get_translate_instance(10.0, 20.0);
    assert_eq!(translated.transform_xy(1.0, 1.0), Point::new(11.0, 21.0));
    assert_eq!(
        translated.delta_transform_xy(1.0, 1.0),
        Point::new(1.0, 1.0)
    );

    let scaled = Matrix::get_scale_instance(2.0);
    assert_eq!(scaled.scale_x, 2.0);
    assert_eq!(scaled.transform_xy(1.0, 1.0), Point::new(2.0, 2.0));

    // translate ∘ scale (Java concatenate order).
    let combined = translated.concatenate(&scaled);
    assert_eq!(combined.transform_xy(1.0, 1.0), Point::new(12.0, 22.0));

    // Rotate by 90 degrees maps +X to +Y in the
    // Java sign convention (getRotateInstance).
    let rotated = Matrix::get_rotate_instance(90.0, 0.0, 0.0);
    let mapped = rotated.transform_xy(1.0, 0.0);
    assert!(mapped.x.abs() < 1e-9, "x ~ 0, got {mapped}");
    assert!((mapped.y - 1.0).abs() < 1e-9, "y ~ 1, got {mapped}");
    assert!((rotated.get_total_scale_x() - 1.0).abs() < 1e-9);
}

#[test]
fn matrix_from_swf_and_inverse() {
    let swf = SwfMatrix {
        has_scale: true,
        scale_x: 2.0,
        scale_y: 3.0,
        has_rotate: true,
        rotate_skew0: 0.5,
        rotate_skew1: -0.5,
        translate_x: 7,
        translate_y: 9,
        ..SwfMatrix::default()
    };
    let converted = Matrix::from_swf_matrix(Some(&swf));
    assert_eq!(converted.scale_x, 2.0);
    assert_eq!(converted.scale_y, 3.0);
    assert_eq!(converted.rotate_skew0, 0.5);
    assert_eq!(converted.rotate_skew1, -0.5);
    assert_eq!(converted.translate_x, 7.0);
    assert_eq!(Matrix::from_swf_matrix(None), Matrix::new());

    // Inverse round-trips a point.
    let forward = Matrix::get_translate_instance(10.0, 20.0)
        .concatenate(&Matrix::get_scale_instance_xy(2.0, 4.0));
    let point = forward.transform_xy(1.0, 1.0);
    let back = forward.inverse().transform_xy(point.x, point.y);
    assert!((back.x - 1.0).abs() < 1e-9 && (back.y - 1.0).abs() < 1e-9);

    // toMATRIX flags both scale and rotate present.
    let back_swf = converted.to_swf_matrix();
    assert!(back_swf.has_scale && back_swf.has_rotate);
    assert_eq!(back_swf.translate_x, 7);
    assert_eq!(back_swf.scale_x, 2.0);
}

#[test]
fn matrix_svg_string_and_parse() {
    let matrix = Matrix::from_components(2.0, 3.0, 0.0, 0.0, 10.0, 20.0);
    assert_eq!(
        matrix.get_svg_transformation_string(20.0, 1.0),
        "matrix(2.0, 0.0, 0.0, 3.0, 0.5, 1.0)"
    );
    assert_eq!(
        Matrix::parse_svg_number_list("1,  2 3"),
        vec!["1".to_string(), "2".to_string(), "3".to_string()]
    );

    let parsed = Matrix::parse_svg_matrix("translate(10 20) scale(2)", 20.0, 1.0);
    assert_eq!(parsed.scale_x, 2.0);
    assert_eq!(parsed.scale_y, 2.0);
    assert_eq!(parsed.translate_x, 200.0);
    assert_eq!(parsed.translate_y, 400.0);

    let rect = ExportRectangle::new(0.0, 0.0, 10.0, 20.0);
    let moved = Matrix::get_translate_instance(5.0, 7.0).transform_export_rectangle(&rect);
    assert_eq!(moved, ExportRectangle::new(5.0, 7.0, 15.0, 27.0));
}
