use super::api::{FillMap, MappedShape, NodeMapping, SegmentCounts, StrokeMap, SvgSprite, gate};
use usvg::{Group, Node, Paint};

pub(crate) fn walk_group(group: &Group, sprite: &mut SvgSprite) {
    if group.opacity().get() < 1.0 {
        // Mappable with caveat: SWF carries per-object alpha in the
        // PlaceObject CXForm, which is where Batik's GraphicContext alpha
        // ended up. Recorded as a gate only when combined with blend modes.
    }
    // Blend modes are not gated: Java ignores them on the
    // `SpriteGraphics2D.defineShape` path (no composite/blend is ever
    // consulted, `SpriteGraphics2D.java:145-191`), and emission
    // ignores them identically (probed parity).
    if group.clip_path().is_some() {
        // Not gated: Java ignores vector clips (`defineShape` never
        // consults `GraphicContext.clip`); content emits unclipped.
        // The clip only applies inside opacity-group rasterization.
    }
    if group.mask().is_some() {
        // Java fails the whole transcode for a rendered mask
        // (`Invalid image layout`); the emission paths reproduce
        // that as an error. Classification keeps its gate as the
        // prototype signal.
        gate(
            sprite,
            group.id(),
            "mask",
            "rendered mask fails the transcode in Java (Invalid image layout)",
        );
    }
    if !group.filters().is_empty() {
        // Java rasterizes the subtree (probed); emission paths fail
        // loudly naming the missing rasterizer (see
        // `FILTER_RASTER_UNSUPPORTED` in `refs.rs`). Classification
        // keeps its gate as the prototype signal.
        gate(
            sprite,
            group.id(),
            "filter",
            "fe* filters rasterize in Java; port needs a subtree \
             rasterizer (resvg/tiny-skia filter pipeline), emission \
             paths gate loudly",
        );
    }
    for node in group.children() {
        walk_node(node, sprite);
    }
}

fn walk_node(node: &Node, sprite: &mut SvgSprite) {
    match node {
        Node::Group(g) => {
            // usvg strips non-rendering groups in preprocessing; survivors
            // carry opacity/clip/mask/filter state handled above.
            walk_group(g, sprite);
        }
        Node::Path(p) => walk_path(p, sprite),
        Node::Image(img) => walk_image(img, sprite),
        Node::Text(t) => walk_text(t, sprite),
    }
}

/// Classify one `Path` node: fill/stroke mapping plus notes for constructs
/// that need care at emission (cubics, even-odd, pattern fills).
fn walk_path(p: &usvg::Path, sprite: &mut SvgSprite) {
    let mut shape = MappedShape {
        id: p.id().to_string(),
        mapping: NodeMapping::Shape,
        segments: count_segments(p.data()),
        fill: p.fill().map(map_fill),
        stroke: p.stroke().map(map_stroke),
        note: None,
    };
    if shape.segments.cubics > 0 {
        shape.note = Some("cubic segments need flattening to SWF quadratic records");
    }
    if p.fill()
        .is_some_and(|f| f.rule() == usvg::FillRule::EvenOdd)
    {
        shape.note = Some("even-odd winding needs care in SWF fill-style 0/1 setup");
    }
    if let Some(Paint::Pattern(_)) = p.fill().map(usvg::Fill::paint) {
        // Java emits the shape with no fill style: Batik's
        // `PatternPaint` matches no branch in `FillStyleBuilder.build`
        // (`FillStyleBuilder.java:60-181`), so the shape still lands,
        // fill-less. Not a gate.
        shape.note = Some("pattern paint: no fill style (Java PatternPaint fallthrough)");
    }
    if shape.fill.is_none() && shape.stroke.is_none() {
        // Invisible paint: nothing to emit, keep the record.
        shape.note = Some("no fill and no stroke: emits nothing");
    }
    sprite.shapes.push(shape);
}

/// Classify one raster node: JPEG/PNG/GIF map to image shapes, the rest gate.
fn walk_image(img: &usvg::Image, sprite: &mut SvgSprite) {
    let kind = match img.kind() {
        usvg::ImageKind::JPEG(_) | usvg::ImageKind::PNG(_) | usvg::ImageKind::GIF(_) => {
            NodeMapping::Image
        }
        usvg::ImageKind::WEBP(_) => {
            // Java fails the whole transcode (no ImageIO WebP decoder,
            // `imgDocument is null`, probed exit 2); the emission paths
            // reproduce that as an error in `check_transcode_refs`.
            // Classification keeps its gate as the prototype signal.
            gate(
                sprite,
                img.id(),
                "image/webp",
                "WebP image fails the transcode in Java (imgDocument is null); \
                 gate behind a WebP decoder",
            );
            NodeMapping::Gated
        }
        usvg::ImageKind::SVG(_) => {
            // Resolvable nested documents inline pre-parse
            // (`nested.rs`); a survivor here exceeded the depth
            // cap. Emission records the same loud gate.
            gate(
                sprite,
                img.id(),
                "nested svg image",
                "nested SVG subtree survived inlining (depth cap); \
                 inline it at the image x/y with the viewBox fit rule",
            );
            NodeMapping::Gated
        }
    };
    sprite.shapes.push(MappedShape {
        id: img.id().to_string(),
        mapping: kind,
        segments: SegmentCounts::default(),
        fill: None,
        stroke: None,
        note: Some("raster payload rides DefineBitsLossless2/JPEG2 + ImageShapeBuilder"),
    });
}

/// Classify one text node: vectorized outlines when a font resolver wired
/// them up, otherwise a gate (mirrors `drawStringAsShape` vs the NoFonts
/// default — see `transcode_svg`).
fn walk_text(t: &usvg::Text, sprite: &mut SvgSprite) {
    // Reached only once a font resolver is wired (default Resolvers use
    // NoFonts, and usvg drops text subtrees in preprocessing).
    // Glyph outlines arrive as flattened paths.
    let resolved = !t.flattened().children().is_empty();
    if resolved {
        sprite.shapes.push(MappedShape {
            id: t.id().to_string(),
            mapping: NodeMapping::Text,
            segments: SegmentCounts::default(),
            fill: None,
            stroke: None,
            note: Some("glyph outlines from usvg flattened paths"),
        });
    } else {
        gate(
            sprite,
            t.id(),
            "text",
            "no font resolution with default Resolvers (NoFonts); \
             wire fontdb/system-fonts, then vectorize via flattened paths \
             like drawStringAsShape",
        );
        sprite.shapes.push(MappedShape {
            id: t.id().to_string(),
            mapping: NodeMapping::Gated,
            segments: SegmentCounts::default(),
            fill: None,
            stroke: None,
            note: Some("gated: text"),
        });
    }
}

fn count_segments(path: &tiny_skia_path::Path) -> SegmentCounts {
    let mut c = SegmentCounts::default();
    for seg in path.segments() {
        match seg {
            tiny_skia_path::PathSegment::MoveTo(_) => c.moves += 1,
            tiny_skia_path::PathSegment::LineTo(_) => c.lines += 1,
            tiny_skia_path::PathSegment::QuadTo(_, _) => c.quads += 1,
            tiny_skia_path::PathSegment::CubicTo(_, _, _) => c.cubics += 1,
            tiny_skia_path::PathSegment::Close => c.closes += 1,
        }
    }
    c
}

fn map_fill(fill: &usvg::Fill) -> FillMap {
    let opacity = fill.opacity().get();
    match fill.paint() {
        Paint::Color(c) => FillMap::Solid {
            r: c.red,
            g: c.green,
            b: c.blue,
            opacity,
        },
        Paint::LinearGradient(g) => FillMap::LinearGradient {
            stops: g.stops().len(),
            opacity,
        },
        Paint::RadialGradient(g) => FillMap::RadialGradient {
            stops: g.stops().len(),
            opacity,
        },
        Paint::Pattern(_) => FillMap::Pattern,
    }
}

fn map_stroke(stroke: &usvg::Stroke) -> StrokeMap {
    StrokeMap {
        width_px: stroke.width().get(),
        dashed: stroke.dasharray().is_some(),
        // Pattern strokes are not gradients: Java lowers them to the
        // default transparent linestyle (`LineStyleBuilder.java:41-52`).
        gradient: matches!(
            stroke.paint(),
            Paint::LinearGradient(_) | Paint::RadialGradient(_)
        ),
    }
}
