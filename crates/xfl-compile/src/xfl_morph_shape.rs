//! SWF morph style/record contract checks: fill/line style
//! pair compatibility, radial/focal promotion, end-record
//! style stripping, and stroke scaling flags.

use crate::xfl_sprite::Lowerer;
use ash_xfl::ShapeInterior;
use swf::{FillStyle, LineCapStyle, LineJoinStyle, LineStyle, ShapeRecord};

/// Why a shape tween could not become a `DefineMorphShape` and
/// stayed on the per-frame baking path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MorphFallbackReason {
    /// Non-shape element (group/primitive-less/instance).
    UnsupportedElement,
    /// End frame or element missing for the tween span.
    MissingEnd,
    /// Start/end pairing (hints/leftover/resample) failed.
    PairingFailed,
    /// Styles, matrices or edges incompatible for a morph.
    StyleIncompatible,
    /// Lowering a paired start/end outline failed.
    ShapeLoweringFailed,
    /// Start/end shape-record layouts do not pair.
    RecordLayoutMismatch,
    /// SWF style pairs unsupported by a morph tag.
    MorphStyleIncompatible,
    /// The swf writer rejected the constructed morph tag.
    SerializationFailed,
}

/// One recorded fallback with its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphFallback {
    /// Why the span fell back to per-frame baking.
    pub reason: MorphFallbackReason,
}

fn fill_compatible(start: &FillStyle, end: &FillStyle) -> bool {
    match (start, end) {
        (FillStyle::Color(_), FillStyle::Color(_)) => true,
        (FillStyle::LinearGradient(a), FillStyle::LinearGradient(b))
        | (FillStyle::RadialGradient(a), FillStyle::RadialGradient(b)) => {
            a.records.len() == b.records.len()
        }
        (
            FillStyle::FocalGradient { gradient: a, .. },
            FillStyle::FocalGradient { gradient: b, .. },
        ) => a.records.len() == b.records.len(),
        (
            FillStyle::Bitmap {
                id: a_id,
                is_smoothed: a_smooth,
                is_repeating: a_repeat,
                ..
            },
            FillStyle::Bitmap {
                id: b_id,
                is_smoothed: b_smooth,
                is_repeating: b_repeat,
                ..
            },
        ) => a_id == b_id && a_smooth == b_smooth && a_repeat == b_repeat,
        _ => false,
    }
}

fn line_flags_equal(start: &LineStyle, end: &LineStyle) -> bool {
    start.start_cap() == end.start_cap()
        && start.end_cap() == end.end_cap()
        && start.join_style() == end.join_style()
        && start.allow_close() == end.allow_close()
        && start.allow_scale_x() == end.allow_scale_x()
        && start.allow_scale_y() == end.allow_scale_y()
        && start.is_pixel_hinted() == end.is_pixel_hinted()
}

fn line_simple(line: &LineStyle) -> bool {
    matches!(line.fill_style(), FillStyle::Color(_))
        && line.start_cap() == LineCapStyle::Round
        && line.end_cap() == LineCapStyle::Round
        && line.join_style() == LineJoinStyle::Round
        && line.allow_close()
        && line.allow_scale_x()
        && line.allow_scale_y()
        && !line.is_pixel_hinted()
}

fn line_compatible(start: &LineStyle, end: &LineStyle) -> bool {
    line_flags_equal(start, end) && fill_compatible(start.fill_style(), end.fill_style())
}

fn promote_radial_to_focal0(fill: &FillStyle) -> Option<FillStyle> {
    match fill {
        FillStyle::RadialGradient(gradient) => Some(FillStyle::FocalGradient {
            gradient: gradient.clone(),
            focal_point: swf::Fixed8::from_f32(0.0),
        }),
        _ => None,
    }
}

/// SWF morph tags pair each start/end fill style under one
/// variant. A focal gradient whose focal point is 0 arrives from
/// XFL as a radial (focalPointRatio="0"); when its paired side is
/// focal, promote the radial side back to focal 0.
pub(crate) fn promote_mixed_styles(start: &mut swf::Shape, end: &mut swf::Shape) {
    let count = start
        .styles
        .fill_styles
        .len()
        .min(end.styles.fill_styles.len());
    for i in 0..count {
        let start_fill = start.styles.fill_styles[i].clone();
        let end_fill = end.styles.fill_styles[i].clone();
        match (&start_fill, &end_fill) {
            (FillStyle::FocalGradient { .. }, FillStyle::RadialGradient(_)) => {
                if let Some(promoted) = promote_radial_to_focal0(&end_fill) {
                    end.styles.fill_styles[i] = promoted;
                }
            }
            (FillStyle::RadialGradient(_), FillStyle::FocalGradient { .. }) => {
                if let Some(promoted) = promote_radial_to_focal0(&start_fill) {
                    start.styles.fill_styles[i] = promoted;
                }
            }
            _ => {}
        }
    }
    let lines = start
        .styles
        .line_styles
        .len()
        .min(end.styles.line_styles.len());
    for i in 0..lines {
        let start_fill = start.styles.line_styles[i].fill_style().clone();
        let end_fill = end.styles.line_styles[i].fill_style().clone();
        match (&start_fill, &end_fill) {
            (FillStyle::FocalGradient { .. }, FillStyle::RadialGradient(_)) => {
                if let Some(promoted) = promote_radial_to_focal0(&end_fill) {
                    let line = end.styles.line_styles[i].clone().with_fill_style(promoted);
                    end.styles.line_styles[i] = line;
                }
            }
            (FillStyle::RadialGradient(_), FillStyle::FocalGradient { .. }) => {
                if let Some(promoted) = promote_radial_to_focal0(&start_fill) {
                    let line = start.styles.line_styles[i]
                        .clone()
                        .with_fill_style(promoted);
                    start.styles.line_styles[i] = line;
                }
            }
            _ => {}
        }
    }
}

/// Validate paired style tables; returns whether the tag needs
/// DefineMorphShape2 (focal gradients or complex line styles).
pub(crate) fn validate_styles(start: &swf::Shape, end: &swf::Shape) -> Option<bool> {
    if start.styles.fill_styles.len() != end.styles.fill_styles.len()
        || start.styles.line_styles.len() != end.styles.line_styles.len()
    {
        return None;
    }
    let mut need_v2 = false;
    for (a, b) in start.styles.fill_styles.iter().zip(&end.styles.fill_styles) {
        if !fill_compatible(a, b) {
            return None;
        }
        if matches!(a, FillStyle::FocalGradient { .. })
            || matches!(b, FillStyle::FocalGradient { .. })
        {
            need_v2 = true;
        }
    }
    for (a, b) in start.styles.line_styles.iter().zip(&end.styles.line_styles) {
        if !line_compatible(a, b) {
            return None;
        }
        if !line_simple(a) || !line_simple(b) {
            need_v2 = true;
        }
    }
    Some(need_v2)
}

/// Strip end-side style references (end edges carry no style
/// tables in SWF morph tags) and verify record kinds/positions
/// pair between the start and end shapes.
pub(crate) fn pair_morph_records(
    start: &[ShapeRecord],
    end: &[ShapeRecord],
) -> Option<Vec<ShapeRecord>> {
    if start.len() != end.len() {
        return None;
    }
    let mut out = Vec::with_capacity(end.len());
    for (a, b) in start.iter().zip(end) {
        match (a, b) {
            (ShapeRecord::StyleChange(start_sc), ShapeRecord::StyleChange(end_sc)) => {
                if start_sc.move_to.is_some() != end_sc.move_to.is_some() {
                    return None;
                }
                out.push(ShapeRecord::StyleChange(Box::new(swf::StyleChangeData {
                    move_to: end_sc.move_to,
                    fill_style_0: None,
                    fill_style_1: None,
                    line_style: None,
                    new_styles: None,
                })));
            }
            (ShapeRecord::StyleChange(_), _) | (_, ShapeRecord::StyleChange(_)) => {
                return None;
            }
            (_, ShapeRecord::StraightEdge { .. } | ShapeRecord::CurvedEdge { .. }) => {
                out.push(b.clone());
            }
        }
    }
    Some(out)
}

/// (has scaling stroke, has non-scaling stroke) from authored
/// stroke attributes.
pub(crate) fn stroke_scaling(interior: &ShapeInterior) -> (bool, bool) {
    let mut scaling = false;
    let mut non_scaling = false;
    for stroke in &interior.strokes {
        let no_scale = stroke
            .stroke_raw_attrs
            .get("scaleMode")
            .is_some_and(|mode| mode == "none")
            || stroke
                .stroke_raw_attrs
                .get("solidStyle")
                .is_some_and(|style| style == "hairline");
        if no_scale {
            non_scaling = true;
        } else {
            scaling = true;
        }
    }
    (scaling, non_scaling)
}

impl<'a> Lowerer<'a> {
    /// Definition tags allocated so far, in id order.
    #[must_use]
    pub fn defs(&self) -> &[swf::Tag<'a>] {
        &self.defs
    }

    /// Shape tweens that stayed on the per-frame baking path,
    /// with the reason each morph was not emitted.
    #[must_use]
    pub fn morph_fallbacks(&self) -> &[MorphFallback] {
        &self.morph_fallbacks
    }

    pub(crate) fn shape_char(&mut self, interior: &ShapeInterior, bake: bool) -> Option<u16> {
        let mut shape = self.lower_shape_resolved(interior, bake)?;
        let payload = crate::xfl::shape_payload(&shape)?;
        if let Some(id) = self.shape_ids.get(&payload) {
            return Some(*id);
        }
        let id = self.alloc()?;
        shape.id = id;
        self.shape_ids.insert(payload, id);
        self.defs.push(swf::Tag::DefineShape(Box::new(shape)));
        Some(id)
    }

    /// Shape lowering with bitmap-fill resolution via this lowerer's chars.
    pub(crate) fn lower_shape_resolved(
        &mut self,
        interior: &ShapeInterior,
        bake: bool,
    ) -> Option<swf::Shape> {
        crate::xfl::lower_shape_with(interior, bake, &mut |path: &str| {
            let is_smoothed = self
                .bitmap_media
                .get(path)
                .is_some_and(|choice| choice.allow_smoothing);
            self.bitmap_char(path).map(|id| (id, is_smoothed))
        })
    }
}
