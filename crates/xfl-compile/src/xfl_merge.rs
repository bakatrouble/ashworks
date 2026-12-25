//! DOMShape merge construction and the held-shape
//! record, extracted from `xfl_place` for the layout line cap.

use crate::xfl::shape_payload;
use crate::xfl_place::Placement;
use crate::xfl_sprite::Lowerer;
use std::collections::HashMap;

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
    /// Mask/masked-layer shapes never merge (paired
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

/// Merge lowered shapes into one publish shape (pins:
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

impl<'a> Lowerer<'a> {
    /// Register a lowered shape (dedup by payload), honoring a
    /// reserved id/def slot when present; returns its char id.
    fn register_shape(
        &mut self,
        mut shape: swf::Shape,
        payload: Vec<u8>,
        reserved: Option<(u16, usize)>,
    ) -> Option<u16> {
        if let Some(id) = self.shape_ids.get(&payload).copied() {
            return Some(id);
        }
        let (id, at) = match reserved {
            Some((id, at)) => (id, Some(at)),
            None => (self.alloc()?, None),
        };
        shape.id = id;
        self.shape_ids.insert(payload, id);
        let tag = swf::Tag::DefineShape(Box::new(shape));
        match at {
            Some(at) => self.defs.insert(at, tag),
            None => self.defs.push(tag),
        }
        Some(id)
    }

    /// Finish one frame's held shapes. Runs of 2+ eligible
    /// shapes merge into one char at the run's last depth;
    /// an eligible shape is filterless, unblended, uncached
    /// and not in a mask group. Only stack-consecutive
    /// shapes merge: a run breaks at an ineligible shape, a
    /// shape with a different matrix, or an active placement
    /// at a depth between two shapes (an instance between
    /// shapes in the stack must stay between them; merging
    /// across it would move the lower shape above it).
    /// Separate shapes keep their own placement (carrying
    /// filters/blend/cache flag).
    pub(crate) fn finish_frame_shapes(
        &mut self,
        shapes: &mut Vec<FrameShape>,
        active: &mut HashMap<u16, Placement<'a>>,
    ) -> Option<()> {
        let eligible = |s: &FrameShape| {
            s.filters.is_none()
                && s.blend_mode.is_none()
                && s.is_bitmap_cached.is_none()
                && !s.no_merge
        };
        let mut runs: Vec<Vec<FrameShape>> = Vec::new();
        for entry in shapes.drain(..) {
            let joins = eligible(&entry)
                && runs.last().is_some_and(|run: &Vec<FrameShape>| {
                    run.last().is_some_and(|last: &FrameShape| {
                        eligible(last)
                            && entry.matrix == last.matrix
                            && entry.depth > last.depth
                            && !(last.depth + 1..entry.depth).any(|d| active.contains_key(&d))
                    })
                });
            match runs.last_mut() {
                Some(run) if joins => run.push(entry),
                _ => runs.push(vec![entry]),
            }
        }
        for run in runs {
            if run.len() > 1 {
                let reserved = run.first().and_then(|s| s.reserved);
                let Some(last) = run.last() else {
                    continue;
                };
                let (depth, matrix) = (last.depth, last.matrix);
                let mut parts = run.into_iter().map(|s| s.lowered);
                let Some(first) = parts.next() else {
                    continue;
                };
                let merged = merge_shapes(first, parts.collect());
                let payload = shape_payload(&merged)?;
                let character = self.register_shape(merged, payload, reserved)?;
                active.insert(
                    depth,
                    Placement {
                        character,
                        matrix,
                        color_transform: None,
                        name: None,
                        filters: None,
                        clip_depth: None,
                        blend_mode: None,
                        is_bitmap_cached: None,
                        ratio: None,
                    },
                );
                continue;
            }
            for entry in run {
                let FrameShape {
                    depth,
                    matrix,
                    filters,
                    blend_mode,
                    is_bitmap_cached,
                    lowered,
                    payload,
                    reserved,
                    no_merge: _,
                } = entry;
                let character = self.register_shape(lowered, payload, reserved)?;
                active.insert(
                    depth,
                    Placement {
                        character,
                        matrix,
                        color_transform: None,
                        name: None,
                        filters,
                        clip_depth: None,
                        blend_mode,
                        is_bitmap_cached,
                        ratio: None,
                    },
                );
            }
        }
        Some(())
    }
}
