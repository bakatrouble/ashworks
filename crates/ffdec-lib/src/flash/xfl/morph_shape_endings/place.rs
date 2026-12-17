// SPDX-License-Identifier: LGPL-3.0-or-later
//! Placement extraction for
//! `MorphShapeEndings` (split from the endings
//! module for the file-size cap): per-variant
//! place facts and the neutrality test (Java
//! `PlaceObjectTypeTag` getters,
//! MorphShapeEndings.java:101-124,235-237).

use crate::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::cxform::Cxform;
use crate::flash::types::cxform_with_alpha::CxformWithAlpha;
use crate::flash::types::matrix::Matrix;

/// Placement color transform snapshot for the
/// identity test (Java `ColorTransform`).
#[derive(Debug, Clone)]
pub(super) enum ColorKind {
    Cxform(Cxform),
    CxformWithAlpha(CxformWithAlpha),
}

impl ColorKind {
    pub(super) fn is_identity(&self) -> bool {
        match self {
            ColorKind::Cxform(cx) => {
                (!cx.has_mult_terms
                    || (cx.red_mult_term == 256
                        && cx.green_mult_term == 256
                        && cx.blue_mult_term == 256))
                    && (!cx.has_add_terms
                        || (cx.red_add_term == 0
                            && cx.green_add_term == 0
                            && cx.blue_add_term == 0))
            }
            ColorKind::CxformWithAlpha(cx) => {
                (!cx.has_mult_terms
                    || (cx.red_mult_term == 256
                        && cx.green_mult_term == 256
                        && cx.blue_mult_term == 256
                        && cx.alpha_mult_term == 256))
                    && (!cx.has_add_terms
                        || (cx.red_add_term == 0
                            && cx.green_add_term == 0
                            && cx.blue_add_term == 0
                            && cx.alpha_add_term == 0))
            }
        }
    }
}

/// Extracted placement facts (Java
/// `PlaceObjectTypeTag` getters).
pub(super) struct PlaceView {
    pub(super) depth: i32,
    pub(super) is_move: bool,
    pub(super) character_id: i32,
    pub(super) matrix: Option<Matrix>,
    pub(super) color: Option<ColorKind>,
    pub(super) neutral: bool,
}

pub(super) fn place_view(tag: &ResolvedTag) -> Option<PlaceView> {
    match tag {
        ResolvedTag::PlaceObject(po) => Some(PlaceView {
            depth: po.depth,
            is_move: false,
            character_id: po.character_id,
            matrix: Some(po.matrix.clone()),
            color: po.color_transform.clone().map(ColorKind::Cxform),
            neutral: true,
        }),
        ResolvedTag::PlaceObject2(po) => Some(PlaceView {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            matrix: if po.place_flag_has_matrix {
                po.matrix.clone()
            } else {
                None
            },
            color: if po.place_flag_has_color_transform {
                po.color_transform.clone().map(ColorKind::CxformWithAlpha)
            } else {
                None
            },
            neutral: po.name.is_none()
                && po.clip_actions.is_none()
                && po.get_clip_depth() <= 0
                && !po.cache_as_bitmap()
                && po.get_blend_mode() <= 1
                && po.is_visible()
                && po.get_filters().is_none_or(Vec::is_empty),
        }),
        ResolvedTag::PlaceObject3(po) => Some(PlaceView {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            matrix: if po.place_flag_has_matrix {
                po.matrix.clone()
            } else {
                None
            },
            color: if po.place_flag_has_color_transform {
                po.color_transform.clone().map(ColorKind::CxformWithAlpha)
            } else {
                None
            },
            neutral: po.name.is_none()
                && po.class_name.is_none()
                && po.clip_actions.is_none()
                && po.get_clip_depth() <= 0
                && !po.cache_as_bitmap()
                && po.get_blend_mode() <= 1
                && po.is_visible()
                && po.background_color.is_none()
                && po.get_filters().is_none_or(Vec::is_empty),
        }),
        ResolvedTag::PlaceObject4(po) => Some(PlaceView {
            depth: po.depth,
            is_move: po.place_flag_move,
            character_id: if po.place_flag_has_character {
                po.character_id
            } else {
                -1
            },
            matrix: if po.place_flag_has_matrix {
                po.matrix.clone()
            } else {
                None
            },
            color: if po.place_flag_has_color_transform {
                po.color_transform.clone().map(ColorKind::CxformWithAlpha)
            } else {
                None
            },
            neutral: po.name.is_none()
                && po.class_name.is_none()
                && po.clip_actions.is_none()
                && po.get_clip_depth() <= 0
                && !po.cache_as_bitmap()
                && po.get_blend_mode() <= 1
                && po.is_visible()
                && po.background_color.is_none()
                && po.amf_data.as_ref().is_none_or(|amf| amf.data().is_empty())
                && po.get_filters().is_none_or(Vec::is_empty),
        }),
        _ => None,
    }
}

pub(super) fn remove_depth(tag: &ResolvedTag) -> Option<i32> {
    match tag {
        ResolvedTag::RemoveObject(t) => Some(t.depth),
        ResolvedTag::RemoveObject2(t) => Some(t.depth),
        _ => None,
    }
}
