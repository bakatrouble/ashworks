#![expect(
    clippy::cast_possible_truncation,
    reason = "SWF shape fields: guarded u16 dims, ratios clamped to 0..1, twips canvas-bounded; the casts cannot overflow"
)]
use super::api::SVG_FLATTEN_TOLERANCE_PX;
use super::emit::{
    EmitCx, SvgPlacement, SvgRaster, SvgSwfSprite, emit_group, flatten_cubic_px, usvg_to_swf_matrix,
};
use super::paint::{line_style_for, swf_fill_from_paint};
use usvg::{Node, Paint};

pub(crate) fn emit_node(node: &Node, opacity: f32, cx: &mut EmitCx, out: &mut SvgSwfSprite) {
    match node {
        Node::Group(g) => emit_group(g, opacity, cx, out),
        Node::Path(p) => {
            // Java's GVT renderer calls `fill(path)` then `stroke(path)`
            // on the graphics context, producing one shape per paint —
            // a path with both paints lands as two shapes/placements.
            let matrix = usvg_to_swf_matrix(p.abs_transform());
            let alpha = if opacity < 1.0 { Some(opacity) } else { None };
            // Pattern paints lower degenerately like Java rather than
            // dropping the node: a pattern fill emits a shape with no
            // fill style (`FillStyleBuilder.java:60-181` has no
            // `PatternPaint` branch) and a pattern stroke emits the
            // default transparent line style (`LineStyleBuilder.java:41-52`).
            for mode in [LowerMode::Fill, LowerMode::Stroke] {
                if let Some(shape) = path_to_shape_mode(p, cx.shape_id, mode) {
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
        }
        Node::Image(img) => {
            let (bytes, is_jpeg) = match img.kind() {
                usvg::ImageKind::JPEG(b) => (b.to_vec(), true),
                usvg::ImageKind::PNG(b) | usvg::ImageKind::GIF(b) => (b.to_vec(), false),
                // WebP never reaches here (`check_transcode_refs`
                // fails the transcode first); nested SVG is inlined
                // pre-parse — a survivor records a loud gate.
                usvg::ImageKind::WEBP(_) => return,
                usvg::ImageKind::SVG(_) => {
                    out.gates.push(super::api::Gate {
                        id: img.id().to_string(),
                        element: "nested svg image",
                        reason: "nested SVG image survived preprocessing \
                         (unresolvable href or depth cap); inline it at \
                         the image x/y with the viewBox fit rule",
                    });
                    return;
                }
            };
            let (width, height, data) = match image::load_from_memory(&bytes) {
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
                    // Java's tag encoder zlib-wraps lossless pixels at
                    // write time (`markComp()`, level 9); the SWF writer
                    // takes the payload pre-compressed.
                    let data = crate::zlib::zlib_compress_best(&argb);
                    (width as u16, height as u16, data)
                }
                Err(_) => return,
            };
            let raster_id = cx.raster_base + out.rasters.len() as u16;
            out.rasters.push(SvgRaster {
                bytes,
                is_jpeg,
                width,
                height,
                data,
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

/// Which paint a lowered shape carries (Java: one `DefineShape` per
/// `fill`/`stroke` call).
#[derive(Clone, Copy, PartialEq, Eq)]
enum LowerMode {
    Fill,
    Stroke,
}

/// Lower one `usvg` path to a `DefineShape3` body for one paint mode.
/// `None` when the path lacks that paint. Pattern paints still emit:
/// the fill shape carries no fill style and the stroke shape carries
/// the default transparent line style (Java fallthrough rules cited
/// at [`swf_fill_from_paint`] / [`line_style_for`]).
fn path_to_shape_mode(p: &usvg::Path, shape_id: u16, mode: LowerMode) -> Option<swf::Shape> {
    match mode {
        LowerMode::Fill if p.fill().is_none() => return None,
        LowerMode::Stroke if p.stroke().is_none() => return None,
        _ => {}
    }
    // Geometry is lowered in *local* path units; placement carries the
    // absolute transform (mirrors one DefineShape + PlaceObject2 per
    // SpriteGraphics2D shape).
    let mut lower = PathLower {
        path: p,
        mode,
        // Java selects a fill style only when one was built
        // (`ShapeWithStyleBuilder.java:68-72`): pattern fills build
        // none, so the style-change records select nothing.
        select_fill0: !(mode == LowerMode::Fill
            && matches!(p.fill().map(usvg::Fill::paint), Some(Paint::Pattern(_)))),
        records: Vec::new(),
        bounds: None,
        pen: (0.0, 0.0),
        contour_start: None,
    };
    for seg in p.data().segments() {
        lower.lower_seg(&seg);
    }
    lower.finish(shape_id)
}

/// Per-segment lowering cursor for [`path_to_shape_mode`].
struct PathLower<'a> {
    path: &'a usvg::Path,
    mode: LowerMode,
    select_fill0: bool,
    records: Vec<swf::ShapeRecord>,
    bounds: Option<(i32, i32, i32, i32)>,
    pen: (f32, f32),
    contour_start: Option<(f32, f32)>,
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
        self.touch(pt.0, pt.1);
        let move_to = to_twips(pt.0, pt.1);
        // Every contour selects the shape's single paint style (the
        // styles ride the first record's `new_styles`).
        // Java `ShapeWithStyleBuilder` selects the paint through the
        // fill-style-0 slot (`setCurrentFillStyle0`), never style 1.
        let (fill_0, line) = match self.mode {
            LowerMode::Stroke => (None, Some(1)),
            LowerMode::Fill => (self.select_fill0.then_some(1), None),
        };
        self.records.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(move_to),
                fill_style_0: fill_0,
                fill_style_1: None,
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
            mode,
            records,
            bounds,
            ..
        } = self;
        let (x0, y0, x1, y1) = bounds.unwrap_or((0, 0, 0, 0));
        // Stroke shapes carry bounds expanded by half the line width
        // (Java `ShapeBuilder` bounds include the stroke extent).
        let grow = if mode == LowerMode::Stroke {
            path.stroke()
                .map_or(0, |st| (st.width().get() * 10.0).round() as i32)
        } else {
            0
        };
        let rect = swf::Rectangle {
            x_min: swf::Twips::new(x0 - grow),
            x_max: swf::Twips::new(x1 + grow),
            y_min: swf::Twips::new(y0 - grow),
            y_max: swf::Twips::new(y1 + grow),
        };
        let (fill_style, line_styles): (Option<swf::FillStyle>, Vec<swf::LineStyle>) = match mode {
            LowerMode::Fill => (
                path.fill()
                    .and_then(|f| swf_fill_from_paint(f.paint(), f.opacity().get())),
                Vec::new(),
            ),
            LowerMode::Stroke => (
                None,
                path.stroke().map(line_style_for).into_iter().collect(),
            ),
        };
        // Complex (gradient) line styles require DefineShape4;
        // Java's transparent-stroke workaround kept everything at 3.
        let version = if line_styles
            .iter()
            .any(|ls| !matches!(ls.fill_style(), swf::FillStyle::Color(_)))
        {
            4
        } else {
            3
        };
        let mut flags = swf::ShapeFlag::empty();
        if path
            .fill()
            .is_some_and(|f| f.rule() == usvg::FillRule::NonZero)
        {
            flags |= swf::ShapeFlag::NON_ZERO_WINDING_RULE;
        }
        // Styles ride the shape header (Java `ShapeEncoder` writes the
        // style table there; the first record only selects indices).
        Some(swf::Shape {
            version,
            id: shape_id,
            shape_bounds: rect,
            edge_bounds: rect,
            flags,
            styles: swf::ShapeStyles {
                fill_styles: fill_style.into_iter().collect(),
                line_styles,
            },
            shape: records,
        })
    }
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
