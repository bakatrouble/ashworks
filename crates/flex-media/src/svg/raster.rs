#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "canvas dims guarded to u16; opacity ratios clamped 0..1 and origins canvas-bounded before conversion"
)]
//! Group-opacity rasterization: Java's Batik/SWF transcoder renders
//! an `opacity < 1` group to an offscreen ARGB bitmap at the group
//! bounding box and fills a rect shape with it — dropping the group
//! alpha entirely (the pixels are fully opaque, with no placement CXForm;
//! edges are hard, with no AA in the GraphicContext raster).
//! This slice rasterizes only what tiny-skia reproduces
//! byte-identically (probed): axis-aligned device-space geometry
//! with solid fills/strokes (dashes included). Gradients (Batik
//! samples at pixel origins, tiny-skia at centers), curves and
//! diagonals (Pisces vs tiny-skia scanline inclusion), patterns,
//! clips, masks, images, text, and nested opacity keep the vector
//! lowering.

use usvg::{Group, Node, Paint};

/// Rasterized opacity group ready for lossless2 wrapping.
pub(crate) struct RasterizedGroup {
    /// Premultiplied ARGB rows (SWF lossless2 order).
    pub argb: Vec<u8>,
    pub width: u16,
    pub height: u16,
    /// Bitmap origin in root user units (placement translate).
    pub origin_x: i32,
    pub origin_y: i32,
}

struct Entry<'a> {
    path: &'a usvg::Path,
    fill: Option<tiny_skia::Shader<'static>>,
    stroke: Option<(tiny_skia::Color, usvg::Stroke)>,
}

fn solid_color(color: usvg::Color, opacity: f32) -> tiny_skia::Color {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    tiny_skia::Color::from_rgba8(color.red, color.green, color.blue, alpha)
}

fn usvg_transform(t: usvg::Transform) -> tiny_skia::Transform {
    tiny_skia::Transform::from_row(t.sx, t.ky, t.kx, t.sy, t.tx, t.ty)
}

fn fill_shader(paint: &Paint, opacity: f32) -> Option<tiny_skia::Shader<'static>> {
    match paint {
        Paint::Color(color) => Some(tiny_skia::Shader::SolidColor(solid_color(*color, opacity))),
        // Gradients sample at pixel origins in Batik's rasterizer
        // (tiny-skia samples at centers) — never byte-identical.
        Paint::LinearGradient(_) | Paint::RadialGradient(_) | Paint::Pattern(_) => None,
    }
}

/// Device-space axis-aligned segments only: tiny-skia and Pisces
/// scanline inclusion agree on rectilinear edges but differ on
/// curves/diagonals (probed: circle, 45° rect). Curves are excluded
/// outright; lines must be horizontal/vertical after the absolute
/// transform (epsilon for float-exact 90° rotations).
fn device_axis_aligned(path: &usvg::Path) -> bool {
    let t = path.abs_transform();
    let map = |p: tiny_skia_path::Point| {
        (
            t.sx * p.x + t.kx * p.y + t.tx,
            t.ky * p.x + t.sy * p.y + t.ty,
        )
    };
    let axis =
        |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() <= 1e-4 || (a.1 - b.1).abs() <= 1e-4;
    let (mut cur, mut start) = ((0.0, 0.0), (0.0, 0.0));
    for seg in path.data().segments() {
        match seg {
            tiny_skia_path::PathSegment::MoveTo(p) => {
                cur = map(p);
                start = cur;
            }
            tiny_skia_path::PathSegment::LineTo(p) => {
                let next = map(p);
                if !axis(cur, next) {
                    return false;
                }
                cur = next;
            }
            tiny_skia_path::PathSegment::QuadTo(_, _)
            | tiny_skia_path::PathSegment::CubicTo(_, _, _) => {
                return false;
            }
            tiny_skia_path::PathSegment::Close => {
                if !axis(cur, start) {
                    return false;
                }
                cur = start;
            }
        }
    }
    true
}

fn path_entry(path: &usvg::Path) -> Option<Entry<'_>> {
    if !device_axis_aligned(path) {
        return None;
    }
    let fill = match path.fill() {
        Some(fill) => Some(fill_shader(fill.paint(), fill.opacity().get())?),
        None => None,
    };
    let stroke = match path.stroke() {
        Some(stroke) => {
            let Paint::Color(color) = stroke.paint() else {
                return None;
            };
            // Round caps/joins and miter-clips introduce curve or
            // diagonal boundary pixels where rasterizers disagree.
            if !matches!(
                stroke.linecap(),
                usvg::LineCap::Butt | usvg::LineCap::Square
            ) || !matches!(
                stroke.linejoin(),
                usvg::LineJoin::Miter | usvg::LineJoin::Bevel
            ) {
                return None;
            }
            Some((solid_color(*color, stroke.opacity().get()), stroke.clone()))
        }
        None => None,
    };
    if fill.is_none() && stroke.is_none() {
        return None;
    }
    Some(Entry { path, fill, stroke })
}

/// Collect renderable entries under `group`, or `None` outside this
/// slice. The top group's own opacity is the trigger Java drops;
/// nested groups must be plain (opacity 1, no clip/mask).
fn collect<'a>(group: &'a Group, top: bool, out: &mut Vec<Entry<'a>>) -> bool {
    if group.clip_path().is_some() || group.mask().is_some() {
        return false;
    }
    if !top && group.opacity().get() < 1.0 {
        return false;
    }
    for child in group.children() {
        match child {
            Node::Group(inner) => {
                if !collect(inner, false, out) {
                    return false;
                }
            }
            Node::Path(path) => match path_entry(path) {
                Some(entry) => out.push(entry),
                // Fill-less and stroke-less paths render nothing.
                None if path.fill().is_none() && path.stroke().is_none() => {}
                None => return false,
            },
            Node::Image(_) | Node::Text(_) => return false,
        }
    }
    true
}

fn convert_path(path: &usvg::Path) -> Option<tiny_skia::Path> {
    let mut builder = tiny_skia::PathBuilder::new();
    for segment in path.data().segments() {
        match segment {
            tiny_skia_path::PathSegment::MoveTo(p) => builder.move_to(p.x, p.y),
            tiny_skia_path::PathSegment::LineTo(p) => builder.line_to(p.x, p.y),
            tiny_skia_path::PathSegment::QuadTo(c, p) => builder.quad_to(c.x, c.y, p.x, p.y),
            tiny_skia_path::PathSegment::CubicTo(c1, c2, p) => {
                builder.cubic_to(c1.x, c1.y, c2.x, c2.y, p.x, p.y);
            }
            tiny_skia_path::PathSegment::Close => builder.close(),
        }
    }
    builder.finish()
}

/// Device-space bounds of one entry (fill geometry, stroke-expanded),
/// transformed to root coordinates.
fn entry_bounds(entry: &Entry<'_>) -> Option<(f32, f32, f32, f32)> {
    let local = entry.path.bounding_box()?;
    let expand = match &entry.stroke {
        Some((_, stroke)) => stroke.width().get() / 2.0,
        None => 0.0,
    };
    let rect = (
        local.x() - expand,
        local.y() - expand,
        local.x() + local.width() + expand,
        local.y() + local.height() + expand,
    );
    let t = entry.path.abs_transform();
    let corner = |x: f32, y: f32| (t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty);
    let corners = [
        corner(rect.0, rect.1),
        corner(rect.2, rect.1),
        corner(rect.0, rect.3),
        corner(rect.2, rect.3),
    ];
    let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
    let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
    let max_x = corners
        .iter()
        .map(|c| c.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let max_y = corners
        .iter()
        .map(|c| c.1)
        .fold(f32::NEG_INFINITY, f32::max);
    Some((min_x, min_y, max_x, max_y))
}

fn tiny_stroke(stroke: &usvg::Stroke) -> tiny_skia::Stroke {
    let dash = stroke.dasharray().and_then(|array| {
        // SVG repeats odd-length dash arrays to even length.
        let mut values: Vec<f32> = array.to_vec();
        if values.len() % 2 == 1 {
            let first = values[0];
            values.push(first);
        }
        tiny_skia::StrokeDash::new(values, stroke.dashoffset())
    });
    let line_cap = match stroke.linecap() {
        usvg::LineCap::Butt => tiny_skia::LineCap::Butt,
        usvg::LineCap::Round => tiny_skia::LineCap::Round,
        usvg::LineCap::Square => tiny_skia::LineCap::Square,
    };
    let line_join = match stroke.linejoin() {
        usvg::LineJoin::Miter => tiny_skia::LineJoin::Miter,
        usvg::LineJoin::Round => tiny_skia::LineJoin::Round,
        usvg::LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
        usvg::LineJoin::MiterClip => tiny_skia::LineJoin::MiterClip,
    };
    tiny_skia::Stroke {
        width: stroke.width().get(),
        miter_limit: stroke.miterlimit().get(),
        line_cap,
        line_join,
        dash,
    }
}

/// Rasterize an opacity group at its device bounding box, group
/// alpha ignored (Java parity). Returns premultiplied ARGB rows
/// (SWF lossless2 order), or `None` outside this slice.
pub(crate) fn rasterize_opacity_group(group: &Group) -> Option<RasterizedGroup> {
    let mut entries = Vec::new();
    if !collect(group, true, &mut entries) || entries.is_empty() {
        return None;
    }
    let mut bounds = (
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    );
    for entry in &entries {
        let b = entry_bounds(entry)?;
        bounds.0 = bounds.0.min(b.0);
        bounds.1 = bounds.1.min(b.1);
        bounds.2 = bounds.2.max(b.2);
        bounds.3 = bounds.3.max(b.3);
    }
    if !bounds.0.is_finite() || !bounds.2.is_finite() {
        return None;
    }
    let origin_x = bounds.0.floor() as i32;
    let origin_y = bounds.1.floor() as i32;
    let width = i64::from((bounds.2.ceil() as i32).saturating_sub(origin_x));
    let height = i64::from((bounds.3.ceil() as i32).saturating_sub(origin_y));
    if width <= 0 || height <= 0 || width > i64::from(u16::MAX) || height > i64::from(u16::MAX) {
        return None;
    }
    let (width, height) = (width as u16, height as u16);
    let mut pixmap = tiny_skia::Pixmap::new(u32::from(width), u32::from(height))?;
    let shift = tiny_skia::Transform::from_translate(-origin_x as f32, -origin_y as f32);
    for entry in &entries {
        let built = convert_path(entry.path)?;
        let abs = usvg_transform(entry.path.abs_transform());
        let transform = abs.post_concat(shift);
        let rule = match entry
            .path
            .fill()
            .map_or(usvg::FillRule::NonZero, usvg::Fill::rule)
        {
            usvg::FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
            usvg::FillRule::NonZero => tiny_skia::FillRule::Winding,
        };
        if let Some(shader) = &entry.fill {
            let paint = tiny_skia::Paint {
                shader: shader.clone(),
                anti_alias: false,
                ..tiny_skia::Paint::default()
            };
            pixmap.fill_path(&built, &paint, rule, transform, None);
        }
        if let Some((color, stroke)) = &entry.stroke {
            let paint = tiny_skia::Paint {
                shader: tiny_skia::Shader::SolidColor(*color),
                anti_alias: false,
                ..tiny_skia::Paint::default()
            };
            let mut ts = tiny_stroke(stroke);
            // tiny-skia strokes in device space after transforming the
            // path; scale the width by the transform's uniform factor.
            let scale = (abs.sx * abs.sx + abs.ky * abs.ky)
                .max(abs.kx * abs.kx + abs.sy * abs.sy)
                .sqrt();
            ts.width *= scale;
            pixmap.stroke_path(&built, &paint, &ts, transform, None);
        }
    }
    // tiny-skia pixels are premultiplied RGBA; SWF lossless2 wants
    // premultiplied ARGB (transparent pixels stay all-zero).
    let mut argb = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.data().as_chunks::<4>().0 {
        if px[3] == 0 {
            argb.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            argb.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
        }
    }
    Some(RasterizedGroup {
        argb,
        width,
        height,
        origin_x,
        origin_y,
    })
}
