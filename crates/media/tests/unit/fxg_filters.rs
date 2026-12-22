//! FXG leaf `<filters>` lowering (Java `createFilters`,
//! `FXG2SWFTranscoder.java:1223-1414`): per-class records with
//! node defaults, `MaskFilter` deferral on clipped leaves,
//! loud gates for unsupported/malformed filters. Public API only.

use ash_media::fxg::*;
use std::f64::consts::FRAC_PI_4;

/// Encode a solid 2×2 RGBA PNG for the bitmap cases.
fn png_2x2() -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode png");
    out
}

fn images() -> Vec<(String, Vec<u8>)> {
    vec![("a.png".to_string(), png_2x2())]
}

fn doc(body: &str) -> String {
    format!("<Graphic xmlns=\"http://ns.adobe.com/fxg/2008\" version=\"2.0\">{body}</Graphic>")
}

/// One filtered rect leaf; returns its placement's filter list.
fn rect_filters(filters: &str) -> (Vec<swf::Filter>, Vec<FxgGate>) {
    let view = doc(&format!(
        "<Rect x=\"10\" y=\"10\" width=\"40\" height=\"30\"><fill><SolidColor color=\"#FF0000\"/></fill><filters>{filters}</filters></Rect>"
    ));
    let swf = fxg_to_swf_with_images(view.as_bytes(), 1, &images()).expect("filtered view");
    let list = swf.main.placements[0]
        .filters
        .clone()
        .expect("filter list present");
    (list, swf.main.gates)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "test helper: Fixed16 raw bits from small exact values"
)]
fn fixed(v: f32) -> i32 {
    (f64::from(v) * 65_536.0) as i32
}

#[test]
fn blur_defaults() {
    // `BlurFilterNode` defaults: blur 4/4, quality 1 -> passes 1<<3.
    let (list, gates) = rect_filters("<BlurFilter/>");
    assert!(gates.is_empty());
    match &list[0] {
        swf::Filter::BlurFilter(f) => {
            assert_eq!(f.blur_x.get(), fixed(4.0));
            assert_eq!(f.blur_y.get(), fixed(4.0));
            assert_eq!(f.flags.bits(), 1 << 3);
        }
        other => panic!("blur filter expected, got {other:?}"),
    }
}

#[test]
fn blur_explicit_quality_passes() {
    let (list, _) = rect_filters("<BlurFilter blurX=\"8\" blurY=\"2\" quality=\"3\"/>");
    match &list[0] {
        swf::Filter::BlurFilter(f) => {
            assert_eq!(f.blur_x.get(), fixed(8.0));
            assert_eq!(f.blur_y.get(), fixed(2.0));
            assert_eq!(f.flags.bits(), 3 << 3);
        }
        other => panic!("blur filter expected, got {other:?}"),
    }
}

#[test]
fn drop_shadow_defaults() {
    // Angle 45°, distance 4, strength 1, passes 1, composite on.
    let (list, gates) = rect_filters("<DropShadowFilter/>");
    assert!(gates.is_empty());
    match &list[0] {
        swf::Filter::DropShadowFilter(f) => {
            assert_eq!(
                f.color,
                swf::Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255
                }
            );
            assert_eq!(f.blur_x.get(), fixed(4.0));
            assert_eq!(f.distance.get(), fixed(4.0));
            assert_eq!(f.strength.get(), 256);
            assert_eq!(f.flags.bits(), 1 | (1 << 5));
            let angle = f64::from(f.angle.to_f32());
            assert!(
                (angle - FRAC_PI_4).abs() < 0.001,
                "angle rad ~pi/4, got {angle}"
            );
        }
        other => panic!("drop shadow expected, got {other:?}"),
    }
}

#[test]
fn drop_shadow_explicit_flags() {
    // hideObject clears composite; inner/knockout set; alpha 0.5 -> 128.
    let (list, _) = rect_filters(
        "<DropShadowFilter angle=\"90\" distance=\"10\" strength=\"2\" quality=\"2\" color=\"#00FF00\" alpha=\"0.5\" inner=\"true\" knockout=\"true\" hideObject=\"true\"/>",
    );
    match &list[0] {
        swf::Filter::DropShadowFilter(f) => {
            assert_eq!(
                f.color,
                swf::Color {
                    r: 0,
                    g: 255,
                    b: 0,
                    a: 128
                }
            );
            assert_eq!(f.flags.bits(), 2 | (1 << 7) | (1 << 6));
            assert_eq!(f.strength.get(), 512);
            assert_eq!(f.distance.get(), fixed(10.0));
        }
        other => panic!("drop shadow expected, got {other:?}"),
    }
}

#[test]
fn glow_defaults_red() {
    // `GlowFilterNode` default color is red (`:46`).
    let (list, _) = rect_filters("<GlowFilter/>");
    match &list[0] {
        swf::Filter::GlowFilter(f) => {
            assert_eq!(
                f.color,
                swf::Color {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255
                }
            );
            assert_eq!(f.flags.bits(), 1 | (1 << 5));
        }
        other => panic!("glow filter expected, got {other:?}"),
    }
}

#[test]
fn bevel_inner_default_and_full_type() {
    // Default type INNER sets the inner-shadow bit; FULL sets
    // on-top instead (`createBevelFilter`, `:1287-1294`).
    let (inner, _) = rect_filters("<BevelFilter/>");
    match &inner[0] {
        swf::Filter::BevelFilter(f) => {
            assert_ne!(f.flags.bits() & (1 << 7), 0, "inner bit set");
            assert_eq!(f.flags.bits() & (1 << 4), 0, "on-top clear");
            assert_eq!(
                f.highlight_color,
                swf::Color {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255
                }
            );
            assert_eq!(
                f.shadow_color,
                swf::Color {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255
                }
            );
        }
        other => panic!("bevel filter expected, got {other:?}"),
    }
    let (full, _) = rect_filters("<BevelFilter type=\"full\" knockout=\"true\"/>");
    match &full[0] {
        swf::Filter::BevelFilter(f) => {
            assert_ne!(f.flags.bits() & (1 << 4), 0, "on-top set");
            assert_eq!(f.flags.bits() & (1 << 7), 0, "inner clear");
            assert_ne!(f.flags.bits() & (1 << 6), 0, "knockout set");
        }
        other => panic!("bevel filter expected, got {other:?}"),
    }
}

#[test]
fn color_matrix_default_identity() {
    let (list, _) = rect_filters("<ColorMatrixFilter/>");
    match &list[0] {
        swf::Filter::ColorMatrixFilter(f) => {
            for i in [0, 6, 12, 18] {
                assert_eq!(f.matrix[i], 1.0, "diagonal {i}");
            }
            assert_eq!(f.matrix[1], 0.0);
            assert_eq!(f.matrix[19], 0.0);
        }
        other => panic!("color matrix expected, got {other:?}"),
    }
}

#[test]
fn color_matrix_partial_zero_fills() {
    // Explicit matrix zero-fills past its tokens
    // (`get4x5FloatMatrix`, `ColorMatrixFilterNode.java:100-118`).
    let (list, _) = rect_filters("<ColorMatrixFilter matrix=\"0.5,0,0,0\"/>");
    match &list[0] {
        swf::Filter::ColorMatrixFilter(f) => {
            assert_eq!(f.matrix[0], 0.5);
            assert!(f.matrix[1..].iter().all(|v| *v == 0.0), "rest zero-filled");
        }
        other => panic!("color matrix expected, got {other:?}"),
    }
}

#[test]
fn gradient_glow_entries() {
    // Records via `createGradRecords`: omitted last ratio is 1.
    let (list, _) = rect_filters(
        "<GradientGlowFilter angle=\"20\" distance=\"5\" strength=\"2\"><GradientEntry color=\"#FF0000\" ratio=\"0\"/><GradientEntry color=\"#0000FF\"/></GradientGlowFilter>",
    );
    match &list[0] {
        swf::Filter::GradientGlowFilter(f) => {
            assert_eq!(f.colors.len(), 2);
            assert_eq!(f.colors[0].ratio, 0);
            assert_eq!(
                f.colors[0].color,
                swf::Color {
                    r: 255,
                    g: 0,
                    b: 0,
                    a: 255
                }
            );
            assert_eq!(f.colors[1].ratio, 255);
            assert_eq!(
                f.colors[1].color,
                swf::Color {
                    r: 0,
                    g: 0,
                    b: 255,
                    a: 255
                }
            );
            assert_eq!(f.flags.bits(), 1 | (1 << 5));
            assert_eq!(f.distance.get(), fixed(5.0));
        }
        other => panic!("gradient glow expected, got {other:?}"),
    }
}

#[test]
fn gradient_bevel_ratio_interpolation() {
    // Middle omitted ratios interpolate (here explicit 0.5 then
    // omitted last -> 1.0).
    let (list, _) = rect_filters(
        "<GradientBevelFilter type=\"full\"><GradientEntry color=\"#FFFFFF\" ratio=\"0\"/><GradientEntry color=\"#000000\" ratio=\"0.5\"/><GradientEntry color=\"#888888\"/></GradientBevelFilter>",
    );
    match &list[0] {
        swf::Filter::GradientBevelFilter(f) => {
            let ratios: Vec<u8> = f.colors.iter().map(|c| c.ratio).collect();
            assert_eq!(ratios, vec![0, 128, 255]);
            assert_ne!(f.flags.bits() & (1 << 4), 0, "on-top set");
        }
        other => panic!("gradient bevel expected, got {other:?}"),
    }
}

#[test]
fn multiple_filters_preserve_order() {
    let (list, _) = rect_filters(
        "<BlurFilter blurX=\"2\"/><GlowFilter color=\"#00FF00\"/><DropShadowFilter distance=\"3\"/>",
    );
    assert_eq!(list.len(), 3);
    assert!(matches!(list[0], swf::Filter::BlurFilter(_)));
    assert!(matches!(list[1], swf::Filter::GlowFilter(_)));
    assert!(matches!(list[2], swf::Filter::DropShadowFilter(_)));
}
