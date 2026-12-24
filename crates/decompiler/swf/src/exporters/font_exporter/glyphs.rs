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
use crate::swf::Swf;
use crate::types::shape::Shape;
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

/// Accumulating state for per-glyph compilation.
struct GlyphBuild {
    builder: GlyfLocaBuilder,
    metrics: Vec<LongMetric>,
    mappings: Vec<(char, GlyphId)>,
    overall: Option<Bbox>,
    max_points: u16,
    max_contours: u16,
    advance_max: u16,
    left_bearings: Vec<i16>,
    right_bearings: Vec<i32>,
}

impl GlyphBuild {
    fn new(capacity: usize) -> Self {
        Self {
            builder: GlyfLocaBuilder::new(),
            metrics: Vec::with_capacity(capacity),
            mappings: Vec::with_capacity(capacity),
            overall: None,
            max_points: 0,
            max_contours: 0,
            advance_max: 0,
            left_bearings: Vec::with_capacity(capacity),
            right_bearings: Vec::new(),
        }
    }

    fn push(
        &mut self,
        shape: &Shape,
        index: usize,
        code: u32,
        advances_table: Option<&[i32]>,
        divider: f64,
        gid_offset: u32,
    ) -> Option<()> {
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
                self.max_points = self
                    .max_points
                    .max(u16::try_from(total_points).unwrap_or(u16::MAX));
                self.max_contours = self
                    .max_contours
                    .max(u16::try_from(contours.len()).unwrap_or(u16::MAX));
                self.overall = Some(match self.overall {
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
        self.builder.add_glyph(&glyph).ok()?;
        let advance = if let Some(value) = advances_table.and_then(|table| table.get(index)) {
            clamp_u16(f64::from(*value) / divider)
        } else {
            let bounds = shape.get_bounds(1);
            let width = bounds.x_max - bounds.x_min;
            clamp_u16(f64::from(width) / divider + 100.0)
        };
        let lsb = bbox.map_or(0, |b| b.x_min);
        self.left_bearings.push(lsb);
        if let Some(b) = bbox {
            self.right_bearings
                .push(i32::from(advance) - i32::from(b.x_max));
        }
        self.advance_max = self.advance_max.max(advance);
        self.metrics.push(LongMetric {
            advance,
            side_bearing: lsb,
        });
        if let Some(ch) = char::from_u32(code) {
            self.mappings.push((
                ch,
                GlyphId::new(u32::try_from(index).unwrap_or(u32::MAX) + gid_offset),
            ));
        }
        Some(())
    }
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

    let mut build = GlyphBuild::new(shapes.len());

    // SWF fonts need not carry a `.notdef` at glyph 0 (the
    // Hiragino subset starts at U+30A4): cmap readers treat a
    // gid-0 mapping as missing, so shift every glyph by one
    // behind a synthetic empty `.notdef` when glyph 0's code
    // is a real character (Java's reversed addition avoids
    // gid-0 mappings the same way).
    let gid_offset = u32::from(!codes.is_empty() && codes[0] != 0);
    if gid_offset == 1 {
        build.builder.add_glyph(&Glyph::Empty).ok()?;
        build.metrics.push(LongMetric {
            advance: 0,
            side_bearing: 0,
        });
    }

    for (index, shape) in shapes.iter().enumerate() {
        build.push(
            shape,
            index,
            codes[index],
            advances_table,
            divider,
            gid_offset,
        )?;
    }

    let (glyf, loca, loca_format) = build.builder.build();
    let cmap = Cmap::from_mappings(build.mappings).ok()?;
    Some(BuiltGlyphs {
        glyf,
        loca,
        loca_format,
        cmap,
        metrics: build.metrics,
        num_glyphs: u16::try_from(shapes.len() + gid_offset as usize).unwrap_or(u16::MAX),
        overall: build.overall.unwrap_or(Bbox {
            x_min: 0,
            y_min: 0,
            x_max: 0,
            y_max: 0,
        }),
        max_points: build.max_points,
        max_contours: build.max_contours,
        advance_max: build.advance_max,
        min_lsb: build.left_bearings.iter().min().copied().unwrap_or(0),
        min_rsb: build.right_bearings.iter().min().copied().unwrap_or(0),
        codes,
    })
}
