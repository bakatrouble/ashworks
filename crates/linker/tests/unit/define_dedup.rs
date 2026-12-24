//! Content-dedup walk tests.
use std::collections::HashMap;

use ash_linker::{
    dedup_defines, dedup_defines_by_frame, dedup_defines_by_frame_from, dedup_defines_with_grids,
};

fn red_shape(id: u16) -> swf::Tag<'static> {
    swf::Tag::DefineShape(Box::new(swf::Shape {
        version: 4,
        id,
        shape_bounds: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::new(20),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::new(20),
        },
        edge_bounds: swf::Rectangle {
            x_min: swf::Twips::ZERO,
            x_max: swf::Twips::new(20),
            y_min: swf::Twips::ZERO,
            y_max: swf::Twips::new(20),
        },
        flags: swf::ShapeFlag::empty(),
        styles: swf::ShapeStyles {
            fill_styles: vec![swf::FillStyle::Color(swf::Color {
                r: 255,
                g: 0,
                b: 0,
                a: 255,
            })],
            line_styles: vec![],
        },
        shape: vec![swf::ShapeRecord::StraightEdge {
            delta: swf::PointDelta::new(swf::Twips::new(20), swf::Twips::ZERO),
        }],
    }))
}

fn wrap(id: u16, target: u16) -> swf::Tag<'static> {
    swf::Tag::DefineSprite(swf::Sprite {
        id,
        num_frames: 1,
        tags: vec![swf::Tag::PlaceObject(Box::new(swf::PlaceObject {
            version: 2,
            action: swf::PlaceObjectAction::Place(target),
            depth: 1,
            matrix: Some(swf::Matrix::default()),
            color_transform: None,
            ratio: None,
            name: None,
            clip_depth: None,
            class_name: None,
            filters: None,
            background_color: None,
            blend_mode: None,
            clip_actions: None,
            has_image: false,
            is_bitmap_cached: None,
            is_visible: None,
            amf_data: None,
        }))],
    })
}

#[test]
fn identical_shapes_share_one_id() {
    let (tags, map) = dedup_defines(&[red_shape(1), red_shape(2)], &[1, 2], &[]).expect("dedup");
    assert_eq!(tags.len(), 1, "content-equal shapes share one id");
    assert_eq!(map[&1u16], 1);
    assert_eq!(map[&2u16], 1);
}

#[test]
fn sprite_references_rewrite_to_shared_ids() {
    // Temp ids: shape 1, spriteA 2 (→1), shape-copy 3, spriteB 4 (→3).
    let (tags, map) = dedup_defines(
        &[red_shape(1), wrap(2, 1), red_shape(3), wrap(4, 3)],
        &[2, 4],
        &[],
    )
    .expect("dedup");
    // Shapes share id 1; both sprites share id 2 (identical content
    // after ref resolution).
    assert_eq!(map[&1u16], 1);
    assert_eq!(map[&3u16], 1);
    assert_eq!(map[&2u16], 2);
    assert_eq!(map[&4u16], 2);
    assert_eq!(tags.len(), 2);
    match &tags[1] {
        swf::Tag::DefineSprite(sprite) => {
            assert_eq!(sprite.id, 2);
            match &sprite.tags[0] {
                swf::Tag::PlaceObject(place) => {
                    assert_eq!(place.action, swf::PlaceObjectAction::Place(1));
                }
                other => panic!("expected PlaceObject, got {other:?}"),
            }
        }
        other => panic!("expected DefineSprite, got {other:?}"),
    }
}

#[test]
fn distinct_shapes_keep_distinct_ids() {
    let mut other = red_shape(2);
    if let swf::Tag::DefineShape(s) = &mut other {
        s.shape_bounds.x_max = swf::Twips::new(40);
        s.edge_bounds.x_max = swf::Twips::new(40);
    }
    let (tags, map) = dedup_defines(&[red_shape(1), other], &[1, 2], &[]).expect("dedup");
    assert_eq!(tags.len(), 2);
    assert_eq!(map[&1u16], 1);
    assert_eq!(map[&2u16], 2);
}

#[test]
fn partitioned_dedup_defines_shared_content_on_first_frame() {
    // Java `MovieEncoder.define`: the `done` set spans the movie, so
    // content first reached from frame 1's tops emits there even when
    // frame 2 tops reference an identical copy (frame 2 binds the
    // shared final id). Distinct frame-2 content keeps its own id.
    let mut other = red_shape(3);
    if let swf::Tag::DefineShape(s) = &mut other {
        s.shape_bounds.x_max = swf::Twips::new(40);
        s.edge_bounds.x_max = swf::Twips::new(40);
    }
    let (frames, map) = dedup_defines_by_frame(
        &[red_shape(1), red_shape(2), other],
        &[vec![1], vec![2, 3]],
        &[],
        &HashMap::new(),
    )
    .expect("partitioned dedup");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].len(), 1, "shared shape defines on frame 1 only");
    assert_eq!(
        frames[1].len(),
        1,
        "only the distinct shape defines on frame 2"
    );
    assert_eq!(map[&1u16], 1);
    assert_eq!(map[&2u16], 1, "frame-2 copy binds the frame-1 id");
    assert_eq!(map[&3u16], 2);
}

#[test]
fn seeded_dedup_starts_final_ids_at_seed() {
    // Pre-staged frame defines (XFL `defs()`) already own low ids;
    // the seeded walk must not reissue them to asset defines.
    let mut other = red_shape(2);
    if let swf::Tag::DefineShape(s) = &mut other {
        s.shape_bounds.x_max = swf::Twips::new(40);
        s.edge_bounds.x_max = swf::Twips::new(40);
    }
    let (frames, map) = dedup_defines_by_frame_from(
        &[red_shape(1), other],
        &[vec![1, 2]],
        &[],
        &HashMap::new(),
        101,
    )
    .expect("seeded dedup");
    assert_eq!(map[&1u16], 101);
    assert_eq!(map[&2u16], 102);
    let ids: Vec<u16> = frames[0]
        .iter()
        .filter_map(|tag| match tag {
            swf::Tag::DefineShape(s) => Some(s.id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, vec![101, 102]);
}

#[test]
fn different_grids_keep_identical_sprites_distinct() {
    // Java `DefineSprite.equals` compares `scalingGrid`
    // (`DefineSprite.java:107`): payload-identical sprites whose
    // source `DefineScalingGrid` rects differ (SWF-embed scrollbar
    // pieces) must not merge onto one final id.
    let grids: HashMap<u16, [i32; 4]> =
        HashMap::from([(2u16, [0, 20, 0, 20]), (4u16, [0, 40, 0, 40])]);
    let (tags, map) = dedup_defines_with_grids(
        &[red_shape(1), wrap(2, 1), red_shape(3), wrap(4, 3)],
        &[2, 4],
        &[],
        &grids,
    )
    .expect("dedup");
    assert_eq!(map[&1u16], map[&3u16], "inner shapes still share");
    assert_ne!(
        map[&2u16], map[&4u16],
        "grids differ: sprites stay distinct"
    );
    assert_eq!(tags.len(), 3);
}

#[test]
fn identical_grids_still_keep_sprites_distinct() {
    // Java `DefineScalingGrid.equals` compares the scaling target
    // by identity: two distinct grid-bearing sprites never merge,
    // even with identical payloads AND identical grid rects
    // (flex_skins ScrollTrack_Skin vs ScrollTrack_disabledSkin).
    let grids: HashMap<u16, [i32; 4]> =
        HashMap::from([(2u16, [0, 20, 0, 20]), (4u16, [0, 20, 0, 20])]);
    let (tags, map) = dedup_defines_with_grids(
        &[red_shape(1), wrap(2, 1), red_shape(3), wrap(4, 3)],
        &[2, 4],
        &[],
        &grids,
    )
    .expect("dedup");
    assert_eq!(map[&1u16], map[&3u16], "gridless inner shapes still share");
    assert_ne!(
        map[&2u16], map[&4u16],
        "grid identity keeps sprites distinct"
    );
    assert_eq!(tags.len(), 3);
}

#[test]
fn exempt_tops_keep_duplicate_shapes_distinct() {
    // FXG-origin subtrees bypass the content map: identical shapes under
    // an exempt top keep separate final ids (reference FXG emission),
    // while the same shapes non-exempt share one id (covered above).
    let (tags, map) = dedup_defines(
        &[red_shape(1), wrap(2, 1), red_shape(3), wrap(4, 3)],
        &[2, 4],
        &[2, 4],
    )
    .expect("dedup");
    assert_eq!(tags.len(), 4, "exempt duplicates stay distinct");
    assert_ne!(map[&1u16], map[&3u16]);
    assert_ne!(map[&2u16], map[&4u16]);
}
