#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "SWF paint lowering: alpha ratios clamped to 0..1, weights canvas-bounded; the u8/i32 casts cannot overflow"
)]
use super::classify::{parse_f32, parse_fxg_color};
use super::emit::Transform;
use super::path::Seg;
use super::tree::FxgNode;
use crate::font::flatten_cubic_adaptive;

// ---------------------------------------------------------------------------
// Paint: FXG fill/stroke nodes → SWF fills
// ---------------------------------------------------------------------------

pub(crate) struct SwfPaint {
    pub(crate) fill: Option<swf::FillStyle>,
    pub(crate) line_styles: Vec<swf::LineStyle>,
}

/// Paint of one leaf. `bitmap` is the raster slot of the leaf's
/// `BitmapFill` (the emitter defined the image), when it has one.
pub(crate) fn paint_for(node: &FxgNode, bitmap: Option<u16>) -> Result<SwfPaint, String> {
    let mut fill = None;
    let mut line_styles = Vec::new();
    for child in &node.children {
        match child.name.as_str() {
            "fill" => {
                for paint in &child.children {
                    fill = fill_node(paint, bitmap)?;
                    if fill.is_some() {
                        break;
                    }
                }
            }
            "stroke" => {
                for paint in &child.children {
                    if let Some(style) = stroke_node(paint) {
                        line_styles.push(style);
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(SwfPaint { fill, line_styles })
}

fn gradient_stops(node: &FxgNode) -> Vec<swf::GradientRecord> {
    const MAX: usize = 8;
    node.children
        .iter()
        .filter(|c| c.name == "GradientEntry")
        .take(MAX)
        .map(|e| {
            let (r, g, b) =
                parse_fxg_color(e.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            swf::GradientRecord {
                ratio: (parse_f32(e.attr("ratio"), 0.0).clamp(0.0, 1.0) * 255.0).round() as u8,
                color: swf::Color {
                    r,
                    g,
                    b,
                    a: (parse_f32(e.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8,
                },
            }
        })
        .collect()
}

/// Gradient-space matrix: the gradient's own transform ×20 (same documented
/// approximation as the SVG port; objectBoundingBox already resolved by the
/// FXG authoring tool into user units).
fn gradient_matrix(node: &FxgNode) -> swf::Matrix {
    Transform::from_attrs(&node.attrs).matrix()
}

/// Bitmap fill of a defined image slot at the 20x pixel-to-twip scale
/// (`bitmap_fill_shape`); `repeating` tiles it.
pub(crate) fn bitmap_fill(slot: u16, repeating: bool) -> swf::FillStyle {
    swf::FillStyle::Bitmap {
        id: slot,
        matrix: swf::Matrix {
            a: swf::Fixed16::from_f32(20.0),
            d: swf::Fixed16::from_f32(20.0),
            ..swf::Matrix::default()
        },
        is_smoothed: true,
        is_repeating: repeating,
    }
}

fn fill_node(node: &FxgNode, bitmap: Option<u16>) -> Result<Option<swf::FillStyle>, String> {
    match node.name.as_str() {
        "SolidColor" => {
            let (r, g, b) =
                parse_fxg_color(node.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            let a = (parse_f32(node.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            Ok(Some(swf::FillStyle::Color(swf::Color { r, g, b, a })))
        }
        "LinearGradient" => Ok(Some(swf::FillStyle::LinearGradient(swf::Gradient {
            matrix: gradient_matrix(node),
            spread: swf::GradientSpread::Pad,
            interpolation: swf::GradientInterpolation::Rgb,
            records: gradient_stops(node),
        }))),
        "RadialGradient" => {
            let focal = parse_f32(node.attr("focalPointRatio"), 0.0).clamp(-1.0, 1.0);
            let gradient = swf::Gradient {
                matrix: gradient_matrix(node),
                spread: swf::GradientSpread::Pad,
                interpolation: swf::GradientInterpolation::Rgb,
                records: gradient_stops(node),
            };
            if focal.abs() > 0.01 {
                Ok(Some(swf::FillStyle::FocalGradient {
                    gradient,
                    focal_point: swf::Fixed8::from_f32(focal),
                }))
            } else {
                Ok(Some(swf::FillStyle::RadialGradient(gradient)))
            }
        }
        // Pixels map 1:1 onto twips at 20x (`bitmap_fill_shape`); the slot is
        // the image index the linker remaps to a character id.
        "BitmapFill" => match bitmap {
            Some(slot) => Ok(Some(bitmap_fill(
                slot,
                node.attr("fillMode") == Some("repeat"),
            ))),
            None => Err("BitmapFill needs the embed pipeline (source= + mime)".to_string()),
        },
        _ => Ok(None),
    }
}

fn stroke_node(node: &FxgNode) -> Option<swf::LineStyle> {
    let weight = parse_f32(node.attr("weight"), 1.0);
    let width = swf::Twips::new((weight * 20.0).round() as i32);
    match node.name.as_str() {
        "SolidColorStroke" => {
            let (r, g, b) =
                parse_fxg_color(node.attr("color").unwrap_or("#000000")).unwrap_or((0, 0, 0));
            let a = (parse_f32(node.attr("alpha"), 1.0).clamp(0.0, 1.0) * 255.0).round() as u8;
            Some(
                swf::LineStyle::new()
                    .with_width(width)
                    .with_fill_style(swf::FillStyle::Color(swf::Color { r, g, b, a })),
            )
        }
        "LinearGradientStroke" => Some(swf::LineStyle::new().with_width(width).with_fill_style(
            swf::FillStyle::LinearGradient(swf::Gradient {
                matrix: gradient_matrix(node),
                spread: swf::GradientSpread::Pad,
                interpolation: swf::GradientInterpolation::Rgb,
                records: gradient_stops(node),
            }),
        )),
        "RadialGradientStroke" => Some(swf::LineStyle::new().with_width(width).with_fill_style(
            swf::FillStyle::RadialGradient(swf::Gradient {
                matrix: gradient_matrix(node),
                spread: swf::GradientSpread::Pad,
                interpolation: swf::GradientInterpolation::Rgb,
                records: gradient_stops(node),
            }),
        )),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Lowering: segments → DefineShape (element transform baked into points)
// ---------------------------------------------------------------------------

/// Segment-stream cursor for [`lower_segments`]: pen position, bounds,
/// and the fill/linestyle assignment for the first `MoveTo` of a contour.
struct SegLower<'a> {
    transform: &'a Transform,
    paint: SwfPaint,
    shape_id: u16,
    records: Vec<swf::ShapeRecord>,
    bounds: Option<(i32, i32, i32, i32)>,
    pen: (f32, f32),
    contour_start: Option<(f32, f32)>,
    filled_first: bool,
}

impl SegLower<'_> {
    fn map(&self, x: f32, y: f32) -> swf::Point<swf::Twips> {
        let (px, py) = self.transform.apply(x, y);
        swf::Point::new(
            swf::Twips::new((px * 20.0).round() as i32),
            swf::Twips::new((py * 20.0).round() as i32),
        )
    }

    fn touch(&mut self, x: f32, y: f32) {
        let (px, py) = self.transform.apply(x, y);
        let (ix, iy) = ((px * 20.0).round() as i32, (py * 20.0).round() as i32);
        self.bounds = Some(match self.bounds {
            None => (ix, iy, ix, iy),
            Some((x0, y0, x1, y1)) => (x0.min(ix), y0.min(iy), x1.max(ix), y1.max(iy)),
        });
    }

    fn edge_to(&mut self, to: (f32, f32)) {
        let from_pt = self.map(self.pen.0, self.pen.1);
        let to_pt = self.map(to.0, to.1);
        let dx = to_pt.x.get() - from_pt.x.get();
        let dy = to_pt.y.get() - from_pt.y.get();
        if dx != 0 || dy != 0 {
            self.records.push(swf::ShapeRecord::StraightEdge {
                delta: swf::PointDelta::new(swf::Twips::new(dx), swf::Twips::new(dy)),
            });
        }
        self.pen = to;
    }

    fn lower_move(&mut self, x: f32, y: f32) {
        self.touch(x, y);
        // Java `ShapeWithStyleBuilder` selects the paint through the
        // fill-style-0 slot (`setCurrentFillStyle0`), never style 1.
        let (fill_0, line) = match (&self.paint.fill, self.paint.line_styles.is_empty()) {
            (Some(_), _) if !self.filled_first => (Some(1), None),
            (None, false) => (None, Some(1)),
            _ => (None, None),
        };
        self.filled_first = true;
        self.records.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(self.map(x, y)),
                fill_style_0: fill_0,
                fill_style_1: None,
                line_style: line,
                new_styles: None,
            },
        )));
        self.pen = (x, y);
        self.contour_start = Some((x, y));
    }

    fn lower_quad(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.touch(cx, cy);
        self.touch(x, y);
        let from_pt = self.map(self.pen.0, self.pen.1);
        let ctrl_pt = self.map(cx, cy);
        let to_pt = self.map(x, y);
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
        self.pen = (x, y);
    }

    fn lower_cubic(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        let mut pts = Vec::new();
        flatten_cubic_adaptive(self.pen, (c1x, c1y), (c2x, c2y), (x, y), 0.5, &mut pts, 0);
        for pt in pts {
            self.touch(pt.0, pt.1);
            self.edge_to(pt);
        }
    }

    fn lower_seg(&mut self, seg: &Seg) {
        match *seg {
            Seg::Move(x, y) => self.lower_move(x, y),
            Seg::Line(x, y) => {
                self.touch(x, y);
                self.edge_to((x, y));
            }
            Seg::Quad(cx, cy, x, y) => self.lower_quad(cx, cy, x, y),
            Seg::Cubic(c1x, c1y, c2x, c2y, x, y) => self.lower_cubic(c1x, c1y, c2x, c2y, x, y),
            Seg::Close => {
                if let Some(start) = self.contour_start {
                    self.edge_to(start);
                }
                self.contour_start = None;
            }
        }
    }

    fn finish(self) -> swf::Shape {
        // An unfilled, unstroked leaf still defines its (empty) shape: the
        // reference emits a `DefineShape4` for `<Rect/>` with no paint.
        let SegLower {
            records,
            bounds,
            paint,
            shape_id,
            ..
        } = self;
        let (x0, y0, x1, y1) = bounds.unwrap_or((0, 0, 0, 0));
        let rect = swf::Rectangle {
            x_min: swf::Twips::new(x0),
            x_max: swf::Twips::new(x1),
            y_min: swf::Twips::new(y0),
            y_max: swf::Twips::new(y1),
        };
        // Style arrays belong to the `ShapeWithStyle` header; the first
        // `StyleChange` only selects them (`fill_style_0 = 1`), it never
        // redeclares them.
        swf::Shape {
            version: 4,
            id: shape_id,
            shape_bounds: rect,
            edge_bounds: rect,
            flags: swf::ShapeFlag::empty(),
            styles: swf::ShapeStyles {
                fill_styles: paint.fill.into_iter().collect(),
                line_styles: paint.line_styles,
            },
            shape: records,
        }
    }
}

pub(crate) fn lower_segments(
    segs: &[Seg],
    t: &Transform,
    paint: SwfPaint,
    shape_id: u16,
) -> swf::Shape {
    let mut lower = SegLower {
        transform: t,
        paint,
        shape_id,
        records: Vec::new(),
        bounds: None,
        pen: (0.0, 0.0),
        contour_start: None,
        filled_first: false,
    };
    for seg in segs {
        lower.lower_seg(seg);
    }
    lower.finish()
}
