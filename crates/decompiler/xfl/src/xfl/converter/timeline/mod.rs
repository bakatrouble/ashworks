// SPDX-License-Identifier: LGPL-3.0-or-later
//! Timeline conversion (Java `convertTimelines` +
//! `convertFrames` + `convertLabelsLayers` +
//! `convertSoundLayer` + `writeLayer`,
//! `XFLConverter.java:2962-3300,4203-4438,4863-5474`)
//! ported onto the `flash::timeline` model and the
//! shared flex-xfl model.
//!
//! Deviations (documented): Java walks raw
//! tags per depth; the port walks the
//! equivalent `Timeline` DepthStates (move
//! semantics already applied by the timeline
//! builder). Mask spans are derived from
//! DepthState clip depths, not the Java
//! frame-splitter bookkeeping (multi-level
//! mask symbol extraction is a deferred
//! residual). Frame scripts and clip-action
//! scripts come from `super::script`
//! integration points (sibling lanes).
//! Morph-shape *symbols* (multi-usage
//! extraction) are deferred: morphs convert
//! as inline poses at their ratio.

use ash_xfl::{ElementKind, InstanceColor, Matrix2d, RawAttrs, TimelineElement};

use ffdec_swf::tags::resolved_tag::ResolvedTag;
use ffdec_swf::types::clip_actions::ClipActions;
use ffdec_swf::types::color_transform::ColorTransform;
use ffdec_swf::types::cxform_with_alpha::CxformWithAlpha;
use ffdec_swf::types::matrix::Matrix;

use super::context::Converter;
use super::shape::matrix_to_2d;

pub mod args;

mod depth;
mod depth_collapse;
mod morph;
mod morph_records;
mod scene;
mod scene_depth;
mod scene_depth_trim;
mod scene_depth_work;
mod scene_layers;

use depth::sprite_rect_wh;

pub(crate) use morph::morph_pose;

pub use args::{SymbolInstanceElementInputs, SymbolInstanceElementOutputs};

use crate::xfl::fla_version::FlaVersion;
use ffdec_swf::numconv::narrow_f32;
pub use scene::convert_scene;
pub use scene_layers::convert_timeline_scenes;

/// Key mode constants (Java `KEY_MODE_*`,
/// `XFLConverter.java:270-280`).
pub const KEY_MODE_NORMAL: i32 = 9728;
/// Classic tween key mode.
pub const KEY_MODE_CLASSIC_TWEEN: i32 = 22017;
/// Shape tween key mode.
pub const KEY_MODE_SHAPE_TWEEN: i32 = 17922;
/// Motion tween key mode.
pub const KEY_MODE_MOTION_TWEEN: i32 = 8195;
/// Shape layers key mode.
pub const KEY_MODE_SHAPE_LAYERS: i32 = 8192;

/// Blend mode names by index (Java
/// `BLENDMODES`, `XFLConverter.java:1519-1535`;
/// the upstream `hardligh` spelling at index
/// 14 is preserved literally).
pub const BLEND_MODES: [Option<&str>; 15] = [
    None,
    None,
    Some("layer"),
    Some("multiply"),
    Some("screen"),
    Some("lighten"),
    Some("darken"),
    Some("difference"),
    Some("add"),
    Some("subtract"),
    Some("invert"),
    Some("alpha"),
    Some("erase"),
    Some("overlay"),
    Some("hardligh"),
];

pub(super) fn instance_color_from_transform(ct: &ColorTransform) -> InstanceColor {
    let multi = |v: i32| -> Option<f64> {
        let f = f64::from(v) / 256.0;
        (v != 256).then_some(f)
    };
    let offset = |v: i32| -> Option<f64> { (v != 0).then_some(f64::from(v)) };
    InstanceColor {
        red_multiplier: multi(ct.get_red_multi()),
        green_multiplier: multi(ct.get_green_multi()),
        blue_multiplier: multi(ct.get_blue_multi()),
        alpha_multiplier: multi(ct.get_alpha_multi()),
        red_offset: offset(ct.get_red_add()),
        green_offset: offset(ct.get_green_add()),
        blue_offset: offset(ct.get_blue_add()),
        alpha_offset: offset(ct.get_alpha_add()),
        raw_attrs: RawAttrs::new(),
    }
}

fn instance_color_from_cxform(cx: &CxformWithAlpha) -> InstanceColor {
    // Java CXFORMWITHALPHA getters over terms.
    let multi = |has: bool, term: i32| -> Option<f64> {
        if has && term != 256 {
            Some(f64::from(term) / 256.0)
        } else {
            None
        }
    };
    let offset = |has: bool, term: i32| -> Option<f64> {
        if has && term != 0 {
            Some(f64::from(term))
        } else {
            None
        }
    };
    InstanceColor {
        red_multiplier: multi(cx.has_mult_terms, cx.red_mult_term),
        green_multiplier: multi(cx.has_mult_terms, cx.green_mult_term),
        blue_multiplier: multi(cx.has_mult_terms, cx.blue_mult_term),
        alpha_multiplier: multi(cx.has_mult_terms, cx.alpha_mult_term),
        red_offset: offset(cx.has_add_terms, cx.red_add_term),
        green_offset: offset(cx.has_add_terms, cx.green_add_term),
        blue_offset: offset(cx.has_add_terms, cx.blue_add_term),
        alpha_offset: offset(cx.has_add_terms, cx.alpha_add_term),
        raw_attrs: RawAttrs::new(),
    }
}

/// Symbol-instance element (Java
/// `convertSymbolInstance`,
/// `XFLConverter.java:1738-1934`, script and
/// matte-color children at integration/model
/// gaps documented in `super::script`).
pub fn symbol_instance_element(
    is_visible: bool,
    small: bool,
    clip_actions: Option<&ClipActions>,
    inputs: &SymbolInstanceElementInputs<'_>,
    outputs: &mut SymbolInstanceElementOutputs<'_, '_>,
) -> TimelineElement {
    let character_id = inputs.character_id;
    let tag = inputs.tag;
    let name = inputs.name;
    let matrix = inputs.matrix;
    let color = inputs.color.clone();
    let cache_as_bitmap = inputs.cache_as_bitmap;
    let blend_mode = inputs.blend_mode;
    let filters = inputs.filters.clone();
    let converter = &mut *outputs.converter;

    let mut raw_attrs = RawAttrs::new();
    if let Some(blend) = BLEND_MODES
        .get(usize::try_from(blend_mode).unwrap_or(usize::MAX))
        .copied()
        .flatten()
    {
        raw_attrs.insert("blendMode".to_string(), blend.to_string());
    }
    let mut resolved_id = character_id;
    if super::character::is_morph_shape(tag) {
        raw_attrs.insert("symbolType".to_string(), "graphic".to_string());
    } else if super::character::is_shape(tag) {
        raw_attrs.insert("symbolType".to_string(), "graphic".to_string());
        raw_attrs.insert("loop".to_string(), "loop".to_string());
    } else if super::character::is_sprite(tag) {
        if let Some(sprite) = match tag {
            ResolvedTag::DefineSprite(s) => Some(s),
            _ => None,
        } {
            let (w, h) = sprite_rect_wh(converter, sprite);
            let (tx, ty) = matrix.map_or((0.0, 0.0), |m| {
                (f64::from(m.translate_x), f64::from(m.translate_y))
            });
            raw_attrs.insert(
                "centerPoint3DX".to_string(),
                format!("{}", (tx + w / 2.0) / 20.0),
            );
            raw_attrs.insert(
                "centerPoint3DY".to_string(),
                format!("{}", (ty + h / 2.0) / 20.0),
            );
        }
        resolved_id = character_id;
    } else if super::character::is_button(tag) {
        raw_attrs.insert("symbolType".to_string(), "button".to_string());
    }
    if cache_as_bitmap {
        raw_attrs.insert("cacheAsBitmap".to_string(), "true".to_string());
    }
    if !is_visible && converter.fla_version.ordinal() >= FlaVersion::Cs55.ordinal() {
        raw_attrs.insert("isVisible".to_string(), "false".to_string());
    }
    let mut mat = matrix.cloned().unwrap_or_default();
    if small {
        // Java scales the instance matrix by
        // 1/SMALL_DIVISOR for small shapes
        // (XFLConverter.java:1742-1744).
        mat = scaled_matrix(&mat, 1.0 / 20.0);
    }
    let _ = resolved_id;
    super::component_payload::mark_component_instance(converter, character_id, &mut raw_attrs);
    // Button/clip instance scripts (Java
    // convertSymbolInstance <Actionscript>
    // children, XFLConverter.java:1847-1885).
    let (button_actionscript, clip_actionscript) = super::script_instance::instance_actionscripts(
        tag,
        clip_actions,
        converter.swf.version,
        converter.settings.action_deobfuscation_mode(),
    );
    TimelineElement {
        kind: ElementKind::SymbolInstance,
        library_item_ref: Some(converter.symbol_name(character_id, "Symbol")),
        name: name.map(str::to_string),
        color,
        bitmap_item_ref: None,
        matrix: Some(matrix_to_2d(&mat)),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: None,
        filters,
        button_actionscript,
        clip_actionscript,
        members: Vec::new(),
        raw_attrs,
    }
}

fn scaled_matrix(matrix: &Matrix, factor: f64) -> Matrix {
    // Matrix * scale(factor) (Java
    // Matrix.concatenate(scale)).
    let scale = Matrix {
        has_scale: true,
        scale_x: narrow_f32(factor),
        scale_y: narrow_f32(factor),
        ..Matrix::default()
    };
    let (a1, b1, c1, d1) = super::shape::matrix_abcd(matrix);
    let (a2, b2, c2, d2) = super::shape::matrix_abcd(&scale);
    Matrix {
        has_scale: true,
        scale_x: narrow_f32(a1 * a2 + c1 * b2),
        scale_y: narrow_f32(b1 * c2 + d1 * d2),
        has_rotate: true,
        rotate_skew0: narrow_f32(b1 * a2 + d1 * b2),
        rotate_skew1: narrow_f32(a1 * c2 + c1 * d2),
        translate_x: matrix.translate_x,
        translate_y: matrix.translate_y,
        ..Matrix::default()
    }
}

/// Bitmap instance element (Java
/// `convertImageInstance`, `XFLConverter.java:2946-2960`).
#[must_use]
pub fn image_instance_element(
    converter: &mut Converter<'_>,
    character_id: i32,
    name: Option<&str>,
    matrix: &Matrix,
) -> TimelineElement {
    let tag = converter.swf.get_character(character_id);
    let ext = tag.map_or(".jpg", super::image_data::image_extension);
    TimelineElement {
        kind: ElementKind::BitmapInstance,
        library_item_ref: Some(format!(
            "{}{ext}",
            converter.symbol_name(character_id, "Bitmap")
        )),
        name: name.map(str::to_string),
        color: None,
        bitmap_item_ref: None,
        matrix: Some(matrix_to_2d(matrix)),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: None,
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs: RawAttrs::new(),
    }
}

/// Video instance element (Java
/// `convertVideoInstance`, `XFLConverter.java:2928-2944`;
/// `DOMVideoInstance` is not a flex-xfl
/// ElementKind, preserved as Unknown).
#[must_use]
pub fn video_instance_element(
    converter: &Converter<'_>,
    character_id: i32,
    name: Option<&str>,
    matrix: &Matrix,
) -> Option<TimelineElement> {
    let tag = converter.swf.get_character(character_id)?;
    let ResolvedTag::DefineVideoStream(video) = tag else {
        return None;
    };
    let mut raw_attrs = RawAttrs::new();
    raw_attrs.insert(
        "frameRight".to_string(),
        (i64::from(video.width) * 20).to_string(),
    );
    raw_attrs.insert(
        "frameBottom".to_string(),
        (i64::from(video.height) * 20).to_string(),
    );
    Some(TimelineElement {
        kind: ElementKind::Unknown("DOMVideoInstance".to_string()),
        library_item_ref: Some(converter.video_name(character_id)),
        name: name.map(str::to_string),
        color: None,
        bitmap_item_ref: None,
        matrix: Some(matrix_to_2d(matrix)),
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: None,
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs,
    })
}

pub fn shape_elements_pub(
    converter: &mut Converter<'_>,
    character_id: i32,
    mat: &Matrix,
    small: bool,
) -> Vec<TimelineElement> {
    depth::shape_elements(converter, character_id, mat, small)
}

pub fn morph_elements_pub(
    converter: &mut Converter<'_>,
    character_id: i32,
    mat: &Matrix,
    ratio: i32,
) -> Vec<TimelineElement> {
    morph::morph_elements(converter, character_id, mat, ratio)
}

#[must_use]
pub fn shape_element_pub(interior: ash_xfl::ShapeInterior) -> TimelineElement {
    shape_element(interior)
}

fn shape_element(interior: ash_xfl::ShapeInterior) -> TimelineElement {
    TimelineElement {
        kind: ElementKind::Shape,
        library_item_ref: None,
        name: None,
        color: None,
        bitmap_item_ref: None,
        matrix: None,
        child_names: Vec::new(),
        text_content: None,
        text: None,
        shape: Some(Box::new(interior)),
        filters: Vec::new(),
        button_actionscript: None,
        clip_actionscript: None,
        members: Vec::new(),
        raw_attrs: RawAttrs::from([("isFloating".to_string(), "true".to_string())]),
    }
}

/// Instance color from a button-record color
/// transform (Java convertSymbolInstance
/// CXFORMWITHALPHA arm).
#[must_use]
pub fn button_color(cx: &CxformWithAlpha) -> InstanceColor {
    instance_color_from_cxform(cx)
}

/// Matrix2d re-export helper for library code.
#[must_use]
pub fn matrix_2d(matrix: &Matrix) -> Matrix2d {
    matrix_to_2d(matrix)
}
