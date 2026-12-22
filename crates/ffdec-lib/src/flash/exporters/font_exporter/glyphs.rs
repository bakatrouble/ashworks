// SPDX-License-Identifier: LGPL-3.0-or-later
//! Glyph-table construction for the font
//! exporter (split of `super` for the layout
//! gate): per-glyph glyf compilation, cmap
//! mappings, advances, and aggregate metrics
//! (Java `FontExporter.java:224-290` loop).

use font_types::GlyphId;
use read_fonts::tables::glyf::CurvePoint;
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{Bbox, Contour, GlyfLocaBuilder, Glyph, SimpleGlyph};
use write_fonts::tables::hmtx::LongMetric;
use write_fonts::tables::loca::{Loca, LocaFormat};

use super::FontTagRef;
use super::outlines::{clamp_u16, mapped_codes, points_bbox, raw_contours, transform_point};
use crate::flash::swf::Swf;
use write_fonts::tables::glyf::Glyf;

/// Built glyph tables + aggregate metrics,
/// ready for `super` table assembly.
pub(super) struct BuiltGlyphs {
    /// Compiled `glyf` table.
    pub(super) glyf: Glyf,
    /// Compiled `loca` table.
    pub(super) loca: Loca,
    /// Loca format for the `head` table.
    pub(super) loca_format: LocaFormat,
    /// Unicode cmap.
    pub(super) cmap: Cmap,
    /// Per-glyph horizontal metrics.
    pub(super) metrics: Vec<LongMetric>,
    /// Glyph count.
    pub(super) num_glyphs: u16,
    /// Union bbox over nonempty glyphs.
    pub(super) overall: Bbox,
    /// Max points over all glyphs (`maxp`).
    pub(super) max_points: u16,
    /// Max contours over all glyphs (`maxp`).
    pub(super) max_contours: u16,
    /// Max advance width (`hhea`).
    pub(super) advance_max: u16,
    /// Min left side bearing (`hhea`).
    pub(super) min_lsb: i16,
    /// Min right side bearing (`hhea`).
    pub(super) min_rsb: i32,
    /// Mapped codepoints per glyph (`OS/2`
    /// first/last char indices).
    pub(super) codes: Vec<u32>,
}

/// Build glyf/loca/cmap/metrics for one font
/// tag (Java `FontExporter.java:224-290`):
/// advances from the layout table when present,
/// else `width/divider + 100` (Java fallback).
pub(super) fn build_glyphs(swf: &Swf, tag: &FontTagRef<'_>) -> Option<BuiltGlyphs> {
    let shapes = tag.glyph_shapes();
    if shapes.is_empty() {
        return None;
    }
    let divider = tag.divider();
    let codes = mapped_codes(&tag.code_table(swf), shapes.len());
    let advances_table = if tag.has_layout() {
        tag.advance_table()
    } else {
        None
    };

    let mut glyf_builder = GlyfLocaBuilder::new();
    let mut metrics: Vec<LongMetric> = Vec::with_capacity(shapes.len());
    let mut mappings: Vec<(char, GlyphId)> = Vec::with_capacity(shapes.len());
    let mut overall: Option<Bbox> = None;
    let mut max_points: u16 = 0;
    let mut max_contours: u16 = 0;
    let mut advance_max: u16 = 0;
    let mut left_bearings: Vec<i16> = Vec::with_capacity(shapes.len());
    let mut right_bearings: Vec<i32> = Vec::new();

    for (index, shape) in shapes.iter().enumerate() {
        let raw = raw_contours(shape);
        let flat: Vec<CurvePoint> = raw
            .iter()
            .flat_map(|contour| contour.iter().map(|p| transform_point(*p, divider)))
            .collect();
        let bbox = points_bbox(&flat);

        let glyph = match &bbox {
            Some(bbox) => {
                let contours: Vec<Contour> = raw
                    .iter()
                    .map(|contour| {
                        Contour::from(
                            contour
                                .iter()
                                .map(|p| transform_point(*p, divider))
                                .collect::<Vec<CurvePoint>>(),
                        )
                    })
                    .collect();
                let total_points: usize = contours.iter().map(Contour::len).sum();
                max_points = max_points.max(u16::try_from(total_points).unwrap_or(u16::MAX));
                max_contours = max_contours.max(u16::try_from(contours.len()).unwrap_or(u16::MAX));
                overall = Some(match overall {
                    Some(prev) => prev.union(*bbox),
                    None => *bbox,
                });
                Glyph::Simple(SimpleGlyph {
                    bbox: *bbox,
                    contours,
                    instructions: Vec::new(),
                    overlaps: false,
                })
            }
            None => Glyph::Empty,
        };
        glyf_builder.add_glyph(&glyph).ok()?;

        let advance = if let Some(value) = advances_table.and_then(|table| table.get(index)) {
            clamp_u16(f64::from(*value) / divider)
        } else {
            let bounds = shape.get_bounds(1);
            let width = bounds.x_max - bounds.x_min;
            clamp_u16(f64::from(width) / divider + 100.0)
        };
        let lsb = bbox.map_or(0, |b| b.x_min);
        left_bearings.push(lsb);
        if let Some(b) = bbox {
            right_bearings.push(i32::from(advance) - i32::from(b.x_max));
        }
        advance_max = advance_max.max(advance);
        metrics.push(LongMetric {
            advance,
            side_bearing: lsb,
        });

        if let Some(ch) = char::from_u32(codes[index]) {
            mappings.push((ch, GlyphId::new(u32::try_from(index).unwrap_or(u32::MAX))));
        }
    }

    let (glyf, loca, loca_format) = glyf_builder.build();
    let cmap = Cmap::from_mappings(mappings).ok()?;
    Some(BuiltGlyphs {
        glyf,
        loca,
        loca_format,
        cmap,
        metrics,
        num_glyphs: u16::try_from(shapes.len()).unwrap_or(u16::MAX),
        overall: overall.unwrap_or(Bbox {
            x_min: 0,
            y_min: 0,
            x_max: 0,
            y_max: 0,
        }),
        max_points,
        max_contours,
        advance_max,
        min_lsb: left_bearings.iter().min().copied().unwrap_or(0),
        min_rsb: right_bearings.iter().min().copied().unwrap_or(0),
        codes,
    })
}
