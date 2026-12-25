//! Per-frame element placement: morph placement when the
//! element belongs to a morph-emitted shape tween, else the
//! normal element path (keeps `timeline_tags` small).

use crate::xfl_place::{Placement, span_start_index};
use crate::xfl_sprite::Lowerer;
use ash_xfl::{Frame, Layer, Matrix2d, TimelineElement};
use std::collections::HashMap;

/// One frame element's placement context.
pub(crate) struct FrameElementCtx<'a, 'b> {
    pub(crate) layer: &'a Layer,
    pub(crate) frame: &'a Frame,
    pub(crate) f: usize,
    pub(crate) fi: usize,
    pub(crate) ei: usize,
    pub(crate) element: &'a TimelineElement,
    pub(crate) slot: &'b str,
    pub(crate) depths: &'b HashMap<String, u16>,
    pub(crate) active: &'b mut HashMap<u16, Placement<'a>>,
    pub(crate) frame_shapes: &'b mut Vec<crate::xfl_merge::FrameShape>,
    pub(crate) merge_ok: bool,
    pub(crate) nesting: usize,
    pub(crate) morph_cache: &'b mut HashMap<(usize, usize, usize), Option<u16>>,
}

impl<'a> Lowerer<'a> {
    /// Place one element of a frame: morph placement when the
    /// element belongs to a morph-emitted shape tween, else the
    /// normal element path.
    pub(crate) fn place_frame_element(&mut self, ctx: &mut FrameElementCtx<'a, '_>) -> Option<()> {
        let is_tween = matches!(ctx.frame.tween_type.as_deref(), Some("shape" | "classic"));
        let character = if is_tween {
            let end_index = ctx.frame.index + ctx.frame.duration as usize;
            let end = ctx.layer.frames.iter().find(|x| x.index == end_index)?;
            crate::xfl_morph_emit::morph_for_span(
                self,
                ctx.morph_cache,
                ctx.fi,
                ctx.frame,
                end,
                ctx.ei,
            )
        } else if matches!(ctx.frame.tween_type.as_deref(), None | Some("none")) {
            ctx.layer
                .frames
                .iter()
                .rev()
                .find(|p| {
                    p.index + p.duration as usize == ctx.frame.index
                        && matches!(p.tween_type.as_deref(), Some("shape" | "classic"))
                })
                .and_then(|prev| {
                    crate::xfl_morph_emit::morph_for_span(
                        self,
                        ctx.morph_cache,
                        ctx.fi,
                        prev,
                        ctx.frame,
                        ctx.ei,
                    )
                })
        } else {
            None
        };
        if let Some(character) = character {
            let ratio = if is_tween {
                crate::xfl_morph_emit::morph_ratio(ctx.frame, ctx.f)?
            } else {
                65535
            };
            let depth = *ctx.depths.get(ctx.slot)?;
            Lowerer::place_morph_element(ctx.element, character, ratio, depth, ctx.active)?;
            return Some(());
        }
        let placed = crate::xfl_tween::placed_element(
            ctx.layer,
            ctx.frame,
            ctx.f,
            ctx.ei,
            ctx.element,
            self.frame_rate,
        )?;
        let loop_bake_ok = matches!(
            ctx.frame.tween_type.as_deref(),
            None | Some("none" | "motion" | "classic" | "shape" | "motion object")
        );
        let span_start = span_start_index(ctx.layer, ctx.frame);
        self.place_element(
            placed,
            &Matrix2d::default(),
            ctx.slot,
            ctx.depths,
            ctx.active,
            ctx.frame_shapes,
            ctx.merge_ok,
            ctx.nesting,
            span_start,
            ctx.f,
            loop_bake_ok,
        )
    }
}
