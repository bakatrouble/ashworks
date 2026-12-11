#![allow(
    clippy::cast_possible_truncation,
    reason = "SWF shape fields: guarded u16 dims, ratios clamped to 0..1, twips canvas-bounded; the casts cannot overflow"
)]
use super::api::SVG_FLATTEN_TOLERANCE_PX;
use super::emit::{
    emit_group, flatten_cubic_px, swf_color, swf_gradient, usvg_to_swf_matrix, EmitCx,
    SvgPlacement, SvgRaster, SvgSwfSprite,
};
use usvg::{Node, Paint};

pub(crate) fn emit_node(node: &Node, opacity: f32, cx: &mut EmitCx, out: &mut SvgSwfSprite) {
    match node {
        Node::Group(g) => emit_group(g, opacity, cx, out),
        Node::Path(p) => {
            if let Some(shape) = path_to_shape(p, cx.shape_id) {
                let matrix = usvg_to_swf_matrix(p.abs_transform());
                let alpha = if opacity < 1.0 { Some(opacity) } else { None };
                out.shapes.push(shape);
                out.placements.push(SvgPlacement {
                    shape_id: cx.shape_id,
                    depth: cx.depth,
                    matrix,
                    alpha,
                    clip_depth: None,
                });
                cx.shape_id += 1;
                cx.depth += 1;
            }
        }
        Node::Image(img) => {
            let (bytes, is_jpeg) = match img.kind() {
                usvg::ImageKind::JPEG(b) => (b.to_vec(), true),
                usvg::ImageKind::PNG(b) | usvg::ImageKind::GIF(b) => (b.to_vec(), false),
                _ => return, // gated at classification; nothing to emit
            };
            let (width, height, argb) = match image::load_from_memory(&bytes) {
                Ok(dynamic) => {
                    let rgba = dynamic.to_rgba8();
                    let (width, height) = (rgba.width(), rgba.height());
                    if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
                        return;
                    }
                    let mut argb = Vec::with_capacity((width * height * 4) as usize);
                    for px in rgba.pixels() {
                        let [r, g, b, a] = px.0;
                        if a == 0 {
                            argb.extend_from_slice(&[0, 0, 0, 0]);
                        } else {
                            let al = u16::from(a);
                            argb.push(a);
                            argb.push(((u16::from(r) * al) / 255) as u8);
                            argb.push(((u16::from(g) * al) / 255) as u8);
                            argb.push(((u16::from(b) * al) / 255) as u8);
                        }
                    }
                    (width as u16, height as u16, argb)
                }
                Err(_) => return,
            };
            let raster_id = cx.raster_base + out.rasters.len() as u16;
            out.rasters.push(SvgRaster {
                bytes,
                is_jpeg,
                width,
                height,
                argb,
            });
            let shape = crate::image::bitmap_fill_shape(
                cx.shape_id,
                raster_id,
                u32::from(width),
                u32::from(height),
                true,
                3,
            );
            let matrix = usvg_to_swf_matrix(img.abs_transform());
            let alpha = if opacity < 1.0 { Some(opacity) } else { None };
            out.shapes.push(shape);
            out.placements.push(SvgPlacement {
                shape_id: cx.shape_id,
                depth: cx.depth,
                matrix,
                alpha,
                clip_depth: None,
            });
            cx.shape_id += 1;
            cx.depth += 1;
        }
        Node::Text(t) => {
            // Flattened glyph outlines (≈ drawStringAsShape); reached only
            // when a font resolver is wired. Children already carry
            // absolute glyph positioning.
            if !t.flattened().children().is_empty() {
                for child in t.flattened().children() {
                    // Re-root the flattened paths under the text opacity.
                    emit_node(child, opacity, cx, out);
                }
            }
        }
    }
}

/// Lower one `usvg` path to a `DefineShape3` body. `None` when the node
/// has no SWF paint equivalent (pattern fill, pattern-on-stroke) — the
/// caller records the gate via the classification walk.
///
/// Gradient-on-stroke lowers to a gradient `LineStyle` fill (SWF supports
/// it; the old gate was over-conservative).
fn path_to_shape(p: &usvg::Path, shape_id: u16) -> Option<swf::Shape> {
    path_to_shape_impl(p, shape_id, false)
}

/// Geometry-only lowering for clip-path/mask layers: paint is ignored (clip
/// layers are never rendered) and a dummy solid fill stands in.
pub(crate) fn clip_shape_for(p: &usvg::Path, shape_id: u16) -> Option<swf::Shape> {
    path_to_shape_impl(p, shape_id, true)
}

/// Shared paint mapping: `usvg` fill paint → SWF `FillStyle` (`None` for
/// pattern tiling, which SWF cannot express).
fn swf_fill_from_paint(paint: &Paint, opacity: f32) -> Option<swf::FillStyle> {
    match paint {
        Paint::Color(c) => Some(swf::FillStyle::Color(swf_color(
            c.red, c.green, c.blue, opacity,
        ))),
        Paint::LinearGradient(g) => Some(swf::FillStyle::LinearGradient(swf_gradient(
            g.stops(),
            opacity,
        ))),
        Paint::RadialGradient(g) => {
            let dx = (g.fx() - g.cx()).abs();
            let dy = (g.fy() - g.cy()).abs();
            if dx > 0.01 || dy > 0.01 {
                Some(swf::FillStyle::FocalGradient {
                    gradient: swf_gradient(g.stops(), opacity),
                    focal_point: swf::Fixed8::from_f32(0.0),
                })
            } else {
                Some(swf::FillStyle::RadialGradient(swf_gradient(
                    g.stops(),
                    opacity,
                )))
            }
        }
        Paint::Pattern(_) => None,
    }
}

/// SWF `LineStyle` for a `usvg` stroke (`None` for pattern-on-stroke).
/// Dashed strokes fall back to solid (Java parity: the SWF `LineStyle`
/// has no dash array and Batik's builder dropped them).
fn line_style_for(stroke: &usvg::Stroke) -> Option<swf::LineStyle> {
    let fill = swf_fill_from_paint(stroke.paint(), stroke.opacity().get())?;
    Some(
        swf::LineStyle::new()
            .with_width(swf::Twips::new((stroke.width().get() * 20.0).round() as i32))
            .with_fill_style(fill),
    )
}

/// Per-segment lowering cursor for [`path_to_shape_impl`].
struct PathLower<'a> {
    path: &'a usvg::Path,
    force_fill: bool,
    records: Vec<swf::ShapeRecord>,
    bounds: Option<(i32, i32, i32, i32)>,
    pen: (f32, f32),
    contour_start: Option<(f32, f32)>,
    filled_first: bool,
}

fn to_twips(x: f32, y: f32) -> swf::Point<swf::Twips> {
    swf::Point::new(
        swf::Twips::new((x * 20.0).round() as i32),
        swf::Twips::new((y * 20.0).round() as i32),
    )
}

impl PathLower<'_> {
    fn touch(&mut self, x: f32, y: f32) {
        let px = (x * 20.0).round() as i32;
        let py = (y * 20.0).round() as i32;
        self.bounds = Some(match self.bounds {
            None => (px, py, px, py),
            Some((x0, y0, x1, y1)) => (x0.min(px), y0.min(py), x1.max(px), y1.max(py)),
        });
    }

    fn lower_move(&mut self, pt: (f32, f32)) {
        let fill = self.path.fill();
        let stroke = self.path.stroke();
        self.touch(pt.0, pt.1);
        let move_to = to_twips(pt.0, pt.1);
        let (fill_1, line) = match (&fill, &stroke) {
            (Some(_), _) if !self.filled_first => (Some(1), None),
            (None, Some(_)) => (None, Some(1)),
            _ => (None, None),
        };
        self.filled_first = true;
        self.records.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(move_to),
                fill_style_0: None,
                fill_style_1: fill_1,
                line_style: line,
                new_styles: None,
            },
        )));
        self.pen = pt;
        self.contour_start = Some(pt);
    }

    fn lower_quad(&mut self, ctrl: (f32, f32), pt: (f32, f32)) {
        self.touch(ctrl.0, ctrl.1);
        self.touch(pt.0, pt.1);
        let from_pt = to_twips(self.pen.0, self.pen.1);
        let ctrl_pt = to_twips(ctrl.0, ctrl.1);
        let to_pt = to_twips(pt.0, pt.1);
        let cd = swf::PointDelta::new(
            swf::Twips::new(ctrl_pt.x.get() - from_pt.x.get()),
            swf::Twips::new(ctrl_pt.y.get() - from_pt.y.get()),
        );
        let ad = swf::PointDelta::new(
            swf::Twips::new(to_pt.x.get() - ctrl_pt.x.get()),
            swf::Twips::new(to_pt.y.get() - ctrl_pt.y.get()),
        );
        if cd.dx.get() != 0 || cd.dy.get() != 0 || ad.dx.get() != 0 || ad.dy.get() != 0 {
            self.records.push(swf::ShapeRecord::CurvedEdge {
                control_delta: cd,
                anchor_delta: ad,
            });
        }
        self.pen = pt;
    }

    fn lower_cubic(&mut self, c1: (f32, f32), c2: (f32, f32), pt: (f32, f32)) {
        let mut pts = Vec::new();
        flatten_cubic_px(self.pen, c1, c2, pt, SVG_FLATTEN_TOLERANCE_PX, &mut pts, 0);
        for edge_pt in pts {
            self.touch(edge_pt.0, edge_pt.1);
            push_edge(&mut self.records, self.pen, edge_pt);
            self.pen = edge_pt;
        }
    }

    fn lower_seg(&mut self, seg: &tiny_skia_path::PathSegment) {
        match *seg {
            tiny_skia_path::PathSegment::MoveTo(pt) => self.lower_move((pt.x, pt.y)),
            tiny_skia_path::PathSegment::LineTo(pt) => {
                self.touch(pt.x, pt.y);
                push_edge(&mut self.records, self.pen, (pt.x, pt.y));
                self.pen = (pt.x, pt.y);
            }
            tiny_skia_path::PathSegment::QuadTo(ctrl, pt) => {
                self.lower_quad((ctrl.x, ctrl.y), (pt.x, pt.y));
            }
            tiny_skia_path::PathSegment::CubicTo(c1, c2, pt) => {
                self.lower_cubic((c1.x, c1.y), (c2.x, c2.y), (pt.x, pt.y));
            }
            tiny_skia_path::PathSegment::Close => {
                if let Some(start) = self.contour_start {
                    push_edge(&mut self.records, self.pen, start);
                    self.pen = start;
                }
                self.contour_start = None;
            }
        }
    }

    fn finish(self, shape_id: u16) -> Option<swf::Shape> {
        if self.records.is_empty() {
            return None;
        }
        let PathLower {
            path,
            force_fill,
            mut records,
            bounds,
            ..
        } = self;
        let (x0, y0, x1, y1) = bounds.unwrap_or((0, 0, 0, 0));
        let rect = swf::Rectangle {
            x_min: swf::Twips::new(x0),
            x_max: swf::Twips::new(x1),
            y_min: swf::Twips::new(y0),
            y_max: swf::Twips::new(y1),
        };
        let fill_style = if force_fill {
            Some(swf::FillStyle::Color(swf::Color {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            }))
        } else {
            path.fill()
                .and_then(|f| swf_fill_from_paint(f.paint(), f.opacity().get()))
        };
        let line_styles: Vec<swf::LineStyle> = if force_fill {
            Vec::new()
        } else {
            path.stroke().and_then(line_style_for).into_iter().collect()
        };
        let mut flags = swf::ShapeFlag::empty();
        if path
            .fill()
            .is_some_and(|f| f.rule() == usvg::FillRule::NonZero)
        {
            flags |= swf::ShapeFlag::NON_ZERO_WINDING_RULE;
        }
        // Styles ride the first record (single fill + single line per shape).
        if let Some(swf::ShapeRecord::StyleChange(first)) = records.first_mut() {
            first.new_styles = Some(swf::ShapeStyles {
                fill_styles: fill_style.into_iter().collect(),
                line_styles,
            });
        }
        Some(swf::Shape {
            version: 3,
            id: shape_id,
            shape_bounds: rect,
            edge_bounds: rect,
            flags,
            styles: swf::ShapeStyles {
                fill_styles: vec![],
                line_styles: vec![],
            },
            shape: records,
        })
    }
}

fn path_to_shape_impl(p: &usvg::Path, shape_id: u16, force_fill: bool) -> Option<swf::Shape> {
    let fill = p.fill();
    let stroke = p.stroke();
    if !force_fill {
        if fill.is_none() && stroke.is_none() {
            return None;
        }
        if matches!(fill.map(usvg::Fill::paint), Some(Paint::Pattern(_))) {
            return None; // gated: no SWF tiling fill
        }
        if stroke.is_some_and(|st| matches!(st.paint(), Paint::Pattern(_))) {
            return None; // gated: no SWF tiling stroke
        }
    }
    // Geometry is lowered in *local* path units; placement carries the
    // absolute transform (mirrors one DefineShape + PlaceObject2 per
    // SpriteGraphics2D shape).
    let mut lower = PathLower {
        path: p,
        force_fill,
        records: Vec::new(),
        bounds: None,
        pen: (0.0, 0.0),
        contour_start: None,
        filled_first: false,
    };
    for seg in p.data().segments() {
        lower.lower_seg(&seg);
    }
    lower.finish(shape_id)
}

fn push_edge(records: &mut Vec<swf::ShapeRecord>, from: (f32, f32), to: (f32, f32)) {
    let dx = ((to.0 - from.0) * 20.0).round() as i32;
    let dy = ((to.1 - from.1) * 20.0).round() as i32;
    if dx != 0 || dy != 0 {
        records.push(swf::ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(dx), swf::Twips::new(dy)),
        });
    }
}
