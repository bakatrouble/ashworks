// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.tags.DefineScalingGridTag`:
//! parse/write plus the `getSlices` export-matrix
//! helper (:189-224, on the commonshape
//! `ExportRectangle`/`Matrix` surface).
//! `getOutline`/`getRect` rendering is deferred
//! to FLEX-225.

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::exporters::commonshape::export_rectangle::ExportRectangle;
use crate::flash::exporters::commonshape::matrix::Matrix;
use crate::flash::helpers::byte_array_range::ByteArrayRange;
use crate::flash::swf_input_stream::SwfInputStream;
use crate::flash::types::has_character_id::HasCharacterId;
use crate::flash::types::rect::Rect;

use super::base::character_id_tag::CharacterIdTag;
use super::base::character_modifier::CharacterModifier;
use super::tag::Tag;

/// DefineScalingGrid tag (Java
/// `DefineScalingGridTag`).
#[derive(Debug, Clone)]
pub struct DefineScalingGridTag {
    /// Base tag state (Java superclass).
    pub tag: Tag,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Splitter rect (Java `splitter`).
    pub splitter: Rect,
}

impl DefineScalingGridTag {
    /// Tag id (Java `ID`).
    pub const ID: i32 = 78;
    /// Tag name (Java `NAME`).
    pub const NAME: &str = "DefineScalingGrid";

    /// Fresh tag (Java `(SWF)` constructor:
    /// `splitter = new RECT()`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            tag: Tag::new(Self::ID, Self::NAME, None),
            character_id: 0,
            splitter: Rect::default(),
        }
    }

    /// From parsed bytes (Java `(sis, data)`
    /// constructor).
    pub fn from_data(
        sis: &mut SwfInputStream<'_>,
        data: ByteArrayRange,
    ) -> Result<Self, EndOfStreamException> {
        let character_id = sis.read_ui16()?;
        let splitter = sis.read_rect()?;
        Ok(Self {
            tag: Tag::new(Self::ID, Self::NAME, Some(data)),
            character_id,
            splitter,
        })
    }

    /// Nine-slice decomposition (Java static
    /// `getSlices` :189-224): splits `bounds_rect`
    /// by `scaling_grid` into 3x3 source/target
    /// rects for the transformed `target_bounds`,
    /// each with the `rectToRectMatrix` transform
    /// (:111-118). Java fills caller arrays; the
    /// port returns them. `roundPixels` is the
    /// identity upstream (:103-105, rounding
    /// commented out).
    #[must_use]
    pub fn get_slices(
        target_bounds: &ExportRectangle,
        bounds_rect: &ExportRectangle,
        scaling_grid: &ExportRectangle,
    ) -> ([ExportRectangle; 9], [ExportRectangle; 9], [Matrix; 9]) {
        let src_x = [
            bounds_rect.x_min,
            scaling_grid.x_min,
            scaling_grid.x_max,
            bounds_rect.x_max,
        ];
        let dst_x = [
            target_bounds.x_min,
            target_bounds.x_min + scaling_grid.x_min - bounds_rect.x_min,
            target_bounds.x_max - (bounds_rect.x_max - scaling_grid.x_max),
            target_bounds.x_max,
        ];
        let src_y = [
            bounds_rect.y_min,
            scaling_grid.y_min,
            scaling_grid.y_max,
            bounds_rect.y_max,
        ];
        let dst_y = [
            target_bounds.y_min,
            target_bounds.y_min + scaling_grid.y_min - bounds_rect.y_min,
            target_bounds.y_max - (bounds_rect.y_max - scaling_grid.y_max),
            target_bounds.y_max,
        ];

        let mut source_rect = [ExportRectangle::new(0.0, 0.0, 0.0, 0.0); 9];
        let mut target_rect = [ExportRectangle::new(0.0, 0.0, 0.0, 0.0); 9];
        let mut pos = 0;
        for sy in 0..3 {
            for sx in 0..3 {
                source_rect[pos] =
                    ExportRectangle::new(src_x[sx], src_y[sy], src_x[sx + 1], src_y[sy + 1]);
                target_rect[pos] =
                    ExportRectangle::new(dst_x[sx], dst_y[sy], dst_x[sx + 1], dst_y[sy + 1]);
                pos += 1;
            }
        }

        let mut transforms = [Matrix::new(); 9];
        for i in 0..9 {
            transforms[i] = rect_to_rect_matrix(&source_rect[i], &target_rect[i]);
        }
        (source_rect, target_rect, transforms)
    }
}

/// Java `roundPixels` (DefineScalingGridTag.java:103-105):
/// identity (the rounding expression is commented out).
fn round_pixels(v: f64) -> f64 {
    v
}

/// Java `rectToRectMatrix` (:111-118): translate to the
/// source origin, scale by the width/height ratios, then
/// translate to the target origin.
fn rect_to_rect_matrix(from_rect: &ExportRectangle, to_rect: &ExportRectangle) -> Matrix {
    let to_origin = Matrix::get_translate_instance(
        round_pixels(-from_rect.x_min),
        round_pixels(-from_rect.y_min),
    );
    let mut scale = Matrix::new();
    scale.scale_x = round_pixels(to_rect.get_width()) / round_pixels(from_rect.get_width());
    scale.scale_y = round_pixels(to_rect.get_height()) / round_pixels(from_rect.get_height());
    let to_dest =
        Matrix::get_translate_instance(round_pixels(to_rect.x_min), round_pixels(to_rect.y_min));
    to_origin.pre_concatenate(&scale).pre_concatenate(&to_dest)
}

impl Default for DefineScalingGridTag {
    fn default() -> Self {
        Self::new()
    }
}

impl HasCharacterId for DefineScalingGridTag {
    fn get_character_id(&self) -> i32 {
        self.character_id
    }

    fn set_character_id(&mut self, character_id: i32) {
        self.character_id = character_id;
    }
}

impl CharacterIdTag for DefineScalingGridTag {}

impl CharacterModifier for DefineScalingGridTag {}
