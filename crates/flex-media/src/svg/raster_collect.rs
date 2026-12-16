//! Opacity-group raster collection: which paths/clips are inside
//! the byte-identical raster slice (see `super::raster`).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "canvas dims guarded to u16; opacity ratios clamped 0..1 and origins canvas-bounded before conversion"
)]

use usvg::{Group, Node, Paint};

pub(crate) struct Entry<'a> {
    pub(crate) path: &'a usvg::Path,
    pub(crate) fill: Option<tiny_skia::Shader<'static>>,
    pub(crate) stroke: Option<(tiny_skia::Color, usvg::Stroke)>,
}

pub(crate) fn solid_color(color: usvg::Color, opacity: f32) -> tiny_skia::Color {
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    tiny_skia::Color::from_rgba8(color.red, color.green, color.blue, alpha)
}

pub(crate) fn fill_shader(paint: &Paint, opacity: f32) -> Option<tiny_skia::Shader<'static>> {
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
pub(crate) fn device_axis_aligned(path: &usvg::Path) -> bool {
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

pub(crate) fn path_entry(path: &usvg::Path) -> Option<Entry<'_>> {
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
/// nested groups must be plain (opacity 1). ClipPaths at any level
/// collect into `clips` (geometry only, axis-aligned slice); masks
/// reject (they fail the transcode before emission).
pub(crate) fn collect<'a>(
    group: &'a Group,
    top: bool,
    out: &mut Vec<Entry<'a>>,
    clips: &mut Vec<&'a usvg::Path>,
) -> bool {
    if group.mask().is_some() {
        return false;
    }
    if let Some(clip) = group.clip_path()
        && !collect_clip_paths(clip.root(), clips)
    {
        return false;
    }
    if !top && group.opacity().get() < 1.0 {
        return false;
    }
    for child in group.children() {
        match child {
            Node::Group(inner) => {
                if !collect(inner, false, out, clips) {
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

/// Collect axis-aligned clip geometry paths (paint ignored, like
/// Java's `GraphicContext.clip` area intersection).
pub(crate) fn collect_clip_paths<'a>(group: &'a Group, out: &mut Vec<&'a usvg::Path>) -> bool {
    for child in group.children() {
        match child {
            Node::Group(inner) => {
                if !collect_clip_paths(inner, out) {
                    return false;
                }
            }
            Node::Path(path) => {
                if !device_axis_aligned(path) {
                    return false;
                }
                out.push(path);
            }
            Node::Image(_) | Node::Text(_) => return false,
        }
    }
    true
}

/// Device-space bounds of one clip path (no stroke expansion).
pub(crate) fn clip_bounds(path: &usvg::Path) -> Option<(f32, f32, f32, f32)> {
    let local = path.bounding_box()?;
    let rect = (
        local.x(),
        local.y(),
        local.x() + local.width(),
        local.y() + local.height(),
    );
    let t = path.abs_transform();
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
