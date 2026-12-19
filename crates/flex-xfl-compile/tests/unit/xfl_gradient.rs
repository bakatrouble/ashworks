//! XFL gradient fill lowering tests (slice M): paired
//! CellRenderer/BreastExpPlus datapoints pinned (matrix tx/ty
//! px->twips, ratio/alpha bytes, version rule).

use super::xfl::{rect_interior, solid};
use flex_xfl::{FillKind, GradientEntry, Matrix2d};
use flex_xfl_compile::lower_shape;

fn entry(color: &str, ratio: f64, alpha: Option<f64>) -> GradientEntry {
    GradientEntry {
        color: Some(color.to_string()),
        ratio: Some(ratio),
        alpha,
        raw_attrs: std::collections::BTreeMap::new(),
    }
}

fn plain_interior(fill: FillKind) -> flex_xfl::ShapeInterior {
    let mut interior = rect_interior();
    interior.matrix = None;
    interior.strokes.clear();
    interior.edges[0].stroke_style = 0;
    interior.fills[0].fill = fill;
    interior
}

#[test]
fn linear_gradient_matches_paired_record() {
    // CellRenderer border gradient (paired animtools id35/id112
    // markers): matrix linear part passes through, tx/ty x20.
    let interior = plain_interior(FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: Some(Matrix2d {
            a: 0.0,
            b: 0.007_873_535_156_25,
            c: -0.007_873_535_156_25,
            d: 0.0,
            tx: 143.5,
            ty: 7.55,
        }),
        entries: vec![entry("#5B5D5E", 0.0, None), entry("#B7BABC", 1.0, None)],
    });
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.version, 1);
    let swf::FillStyle::LinearGradient(g) = &shape.styles.fill_styles[0] else {
        panic!("expected linear gradient fill");
    };
    assert_eq!(g.spread, swf::GradientSpread::Pad);
    assert_eq!(g.interpolation, swf::GradientInterpolation::Rgb);
    assert_eq!(g.matrix.b.to_f64(), 0.007_873_535_156_25);
    assert_eq!(g.matrix.c.to_f64(), -0.007_873_535_156_25);
    assert_eq!((g.matrix.tx.get(), g.matrix.ty.get()), (2870, 151));
    assert_eq!(g.records.len(), 2);
    assert_eq!(g.records[0].ratio, 0);
    assert_eq!((g.records[0].color.r, g.records[0].color.a), (0x5B, 255));
    assert_eq!(g.records[1].ratio, 255);
    assert_eq!(
        (
            g.records[1].color.r,
            g.records[1].color.g,
            g.records[1].color.b
        ),
        (0xB7, 0xBA, 0xBC)
    );
    assert!(flex_xfl_compile::shape_payload(&shape).is_some());
}

#[test]
fn radial_alpha_stop_forces_version3() {
    // BreastExpPlus Glare radial (paired id15 ver3): alpha-0 stop
    // at ratio 70/255, matrix tx 235 ty 1432.
    let interior = plain_interior(FillKind::RadialGradient {
        spread_method: None,
        interpolation_method: None,
        focal_point_ratio: None,
        matrix: Some(Matrix2d {
            a: -0.301_010_131_835_938,
            b: 0.617_156_982_421_875,
            c: -0.154_281_616_210_938,
            d: -0.075_241_088_867_187_5,
            tx: 11.75,
            ty: 71.6,
        }),
        entries: vec![
            entry("#FFFFFF", 0.137_254_901_960_784, None),
            entry("#FFFFFF", 0.274_509_803_921_569, Some(0.0)),
        ],
    });
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.version, 3);
    let swf::FillStyle::RadialGradient(g) = &shape.styles.fill_styles[0] else {
        panic!("expected radial gradient fill");
    };
    assert_eq!((g.matrix.tx.get(), g.matrix.ty.get()), (235, 1432));
    assert_eq!((g.records[0].ratio, g.records[0].color.a), (35, 255));
    assert_eq!((g.records[1].ratio, g.records[1].color.a), (70, 0));
}

#[test]
fn focal_radial_emits_focal_fill() {
    // Paired pins: animtools lowerArm -114/255 -> -113/256;
    // EyeMakeup Her Mascara -246/255 (XFL string below) ->
    // -245/256; Her Lower Mascara 127/255 -> 127/256.
    for (ratio, want) in [
        (-0.447_058_823_529_412f64, -113f32 / 256.0),
        (-0.964_705_882_352_941f64, -245f32 / 256.0),
        (0.498_039_215_686_275f64, 127f32 / 256.0),
        (0.262_745_098_039_216f64, 67f32 / 256.0),
    ] {
        let interior = plain_interior(FillKind::RadialGradient {
            spread_method: None,
            interpolation_method: None,
            focal_point_ratio: Some(ratio),
            matrix: Some(Matrix2d::default()),
            entries: vec![
                entry("#E5C09D", 0.207_843_137_254_902, None),
                entry("#B58250", 1.0, None),
            ],
        });
        let shape = lower_shape(&interior).expect("lowered");
        let swf::FillStyle::FocalGradient { focal_point, .. } = &shape.styles.fill_styles[0] else {
            panic!("expected focal gradient fill");
        };
        assert_eq!(focal_point.to_f32(), want, "ratio {ratio}");
    }
}

#[test]
fn solid_alpha_forces_version3() {
    let mut interior = plain_interior(solid("#FFFFFF"));
    interior.fills[0].fill = FillKind::Solid {
        color: Some("#FFFFFF".to_string()),
        alpha: Some(0.298_039_215_686_275),
    };
    let shape = lower_shape(&interior).expect("lowered");
    assert_eq!(shape.version, 3);
    let swf::FillStyle::Color(c) = &shape.styles.fill_styles[0] else {
        panic!("expected solid fill");
    };
    assert_eq!(c.a, 76);
}

#[test]
fn empty_gradient_entries_gate() {
    let interior = plain_interior(FillKind::LinearGradient {
        spread_method: None,
        interpolation_method: None,
        matrix: None,
        entries: vec![],
    });
    assert!(lower_shape(&interior).is_none());
}
