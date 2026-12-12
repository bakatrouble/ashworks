#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "canvas dims guarded to u16; opacity ratios clamped 0..1 before u8 conversion"
)]
//! Group-opacity rasterization slice: Java's Batik/SWF transcoder
//! renders an `opacity < 1` group to an offscreen ARGB bitmap and
//! fills a rect shape with it — dropping the group alpha entirely
//! (ref `cm-v-svg-06`: fully opaque pixels, no placement CXForm).
//! Reproduce that bug-compatibly for solid-fill-only subtrees;
//! anything else keeps the vector lowering.

use usvg::{Group, Node, Paint};

type FillEntry<'a> = (&'a usvg::Path, tiny_skia::Color);

enum SolidFill {
    /// Fill-less path: skipped by the rasterizer.
    None,
    /// Solid-color fill to render.
    Color(tiny_skia::Color),
    /// Outside this slice: the whole group falls back to vector.
    Ineligible,
}

fn solid_fill(path: &usvg::Path) -> SolidFill {
    if path.stroke().is_some() {
        return SolidFill::Ineligible;
    }
    let Some(fill) = path.fill() else {
        return SolidFill::None;
    };
    let Paint::Color(color) = fill.paint() else {
        return SolidFill::Ineligible;
    };
    let alpha = (fill.opacity().get().clamp(0.0, 1.0) * 255.0).round() as u8;
    SolidFill::Color(tiny_skia::Color::from_rgba8(
        color.red,
        color.green,
        color.blue,
        alpha,
    ))
}

/// Collect solid fills under `group`. The top group's own opacity is
/// the trigger Java drops; nested groups must be plain (opacity 1,
/// no clip/mask) — nested opacity rasterizes separately in Java and
/// stays on the vector path here.
fn collect<'a>(group: &'a Group, top: bool, out: &mut Vec<FillEntry<'a>>) -> bool {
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
            Node::Path(path) => match solid_fill(path) {
                SolidFill::Color(color) => out.push((path, color)),
                SolidFill::None => {}
                SolidFill::Ineligible => return false,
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

/// Rasterize an opacity group's solid-fill subtree onto a transparent
/// canvas of `width`×`height` px at 1:1 user-unit scale, group alpha
/// ignored (Java parity). Returns premultiplied ARGB rows (SWF
/// lossless2 order) ready for zlib wrapping, or `None` when the
/// subtree is outside this slice.
pub(crate) fn rasterize_opacity_group(group: &Group, width: u16, height: u16) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut fills = Vec::new();
    if !collect(group, true, &mut fills) || fills.is_empty() {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(u32::from(width), u32::from(height))?;
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    for (path, color) in fills {
        let built = convert_path(path)?;
        paint.shader = tiny_skia::Shader::SolidColor(color);
        let t = path.abs_transform();
        let transform = tiny_skia::Transform::from_row(t.sx, t.ky, t.kx, t.sy, t.tx, t.ty);
        let rule = match path.fill()?.rule() {
            usvg::FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
            usvg::FillRule::NonZero => tiny_skia::FillRule::Winding,
        };
        pixmap.fill_path(&built, &paint, rule, transform, None);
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
    Some(argb)
}
