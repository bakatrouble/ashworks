//! DOMShape merge construction (slice J) and the held-shape
//! record, extracted from `xfl_place` for the layout line cap.

/// One shape held from a frame walk until the frame finishes.
/// `reserved` = id reserved at the frame's first shape (+ defs
/// index then), preserving Flash's id/def order for the char.
pub(crate) struct FrameShape {
    pub depth: u16,
    pub matrix: swf::Matrix,
    pub filters: Option<Vec<swf::Filter>>,
    /// Authored `blendMode` on the shape element, carried to
    /// its placement (blended shapes never merge, like filtered
    /// ones: a merged placement composites once, per-shape
    /// blends must composite per shape).
    pub blend_mode: Option<swf::BlendMode>,
    /// Authored `cacheAsBitmap` on the shape element, carried
    /// to its placement (cached shapes never merge, like
    /// filtered/blended ones, so the flag stays per-shape).
    pub is_bitmap_cached: Option<bool>,
    pub lowered: swf::Shape,
    pub payload: Vec<u8>,
    pub reserved: Option<(u16, usize)>,
    /// Mask/masked-layer shapes never merge (slice M: paired
    /// mask shapes stay separate DefineShapes).
    pub no_merge: bool,
}

fn union_rect(
    a: &swf::Rectangle<swf::Twips>,
    b: &swf::Rectangle<swf::Twips>,
) -> swf::Rectangle<swf::Twips> {
    let tw = |v: i32| swf::Twips::new(v);
    swf::Rectangle {
        x_min: tw(a.x_min.get().min(b.x_min.get())),
        x_max: tw(a.x_max.get().max(b.x_max.get())),
        y_min: tw(a.y_min.get().min(b.y_min.get())),
        y_max: tw(a.y_max.get().max(b.y_max.get())),
    }
}

/// Merge lowered shapes into one publish shape (slice J pins:
/// FinishesCounter, thumbIcon): first styles lead, each later
/// shape follows a new-styles marker (move (0,0), slots reset 0)
/// with its full tables; bounds union; version at least 2.
pub(crate) fn merge_shapes(first: swf::Shape, rest: Vec<swf::Shape>) -> swf::Shape {
    let iter = rest.into_iter();
    let mut merged = swf::Shape {
        version: first.version.max(2),
        id: 0,
        shape_bounds: first.shape_bounds,
        edge_bounds: first.edge_bounds,
        flags: first.flags,
        styles: first.styles,
        shape: first.shape,
    };
    for part in iter {
        merged.version = merged.version.max(part.version);
        merged.shape_bounds = union_rect(&merged.shape_bounds, &part.shape_bounds);
        merged.edge_bounds = union_rect(&merged.edge_bounds, &part.edge_bounds);
        merged.flags |= part.flags;
        merged.shape.push(swf::ShapeRecord::StyleChange(Box::new(
            swf::StyleChangeData {
                move_to: Some(swf::Point {
                    x: swf::Twips::new(0),
                    y: swf::Twips::new(0),
                }),
                fill_style_0: Some(0),
                fill_style_1: Some(0),
                line_style: Some(0),
                new_styles: Some(part.styles),
            },
        )));
        merged.shape.extend(part.shape);
    }
    merged
}
