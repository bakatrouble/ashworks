//! Graphic-loop baking pins: loop/play-once/single-frame
//! graphic instances bake per-parent-frame variant sprites
//! (single-frame chars showing the synced graphic frame);
//! plain loop+firstFrame=0 placements stay byte-identical.

use super::xfl::{
    frame_with, instance_element, layer_with, rect_interior, shape_element, solid, symbol_with,
    timeline_with,
};
use ash_xfl::Matrix2d;

pub(super) fn graphic_symbol(name: &str, colors: &[&str]) -> ash_xfl::SymbolItem {
    let frames = colors
        .iter()
        .enumerate()
        .map(|(i, color)| {
            let mut interior = rect_interior();
            interior.fills[0].fill = solid(color);
            frame_with(vec![shape_element(interior)], i, None)
        })
        .collect();
    let mut symbol = symbol_with(
        name,
        timeline_with(vec![layer_with("L", ash_xfl::LayerType::Normal, frames)]),
    );
    symbol.symbol_type = ash_xfl::SymbolType::Graphic;
    symbol
}

fn parent_with_instance(
    name: &str,
    reference: &str,
    span_frames: u32,
    loop_attrs: &[(&str, &str)],
) -> ash_xfl::SymbolItem {
    let mut instance = instance_element(reference, Matrix2d::default());
    for (k, v) in loop_attrs {
        instance
            .raw_attrs
            .insert((*k).to_string(), (*v).to_string());
    }
    let mut frame = frame_with(vec![instance], 0, None);
    frame.duration = span_frames;
    symbol_with(
        name,
        timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![frame],
        )]),
    )
}

/// Character placed at depth 1 on each parent frame
/// (simulating placement transitions).
pub(super) fn placed_characters_per_frame(
    lowerer: &ash_xfl_compile::Lowerer<'_>,
    sprite_id: u16,
) -> Vec<u16> {
    let sprite = lowerer
        .defs()
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
            _ => None,
        })
        .expect("parent sprite");
    let mut current = 0u16;
    let mut frames = Vec::new();
    for tag in &sprite.tags {
        match tag {
            swf::Tag::PlaceObject(place) => {
                if place.depth == 1 {
                    current = place.action.id().unwrap_or(current);
                }
            }
            swf::Tag::ShowFrame => frames.push(current),
            _ => {}
        }
    }
    frames
}

pub(super) trait PlaceActionId {
    fn id(&self) -> Option<u16>;
}

impl PlaceActionId for swf::PlaceObjectAction {
    fn id(&self) -> Option<u16> {
        match self {
            swf::PlaceObjectAction::Place(id) | swf::PlaceObjectAction::Replace(id) => Some(*id),
            swf::PlaceObjectAction::Modify | swf::PlaceObjectAction::None => None,
        }
    }
}

fn lower_parent(parent: ash_xfl::SymbolItem, graphic: ash_xfl::SymbolItem) -> Vec<u16> {
    let symbols = vec![graphic, parent];
    let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer.symbol_sprite(&leaked[1]).expect("parent lowers");
    placed_characters_per_frame(&lowerer, parent_id)
}

#[test]
fn graphic_loop_first_frame_offsets_bake_rotation() {
    // 3-frame graphic, loop from firstFrame=1 (0-based):
    // parent frames show graphic frames 1,2,0,1.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00", "#0000FF"]);
    let parent = parent_with_instance(
        "Parent",
        "GSym",
        4,
        &[("loop", "loop"), ("firstFrame", "1")],
    );
    let sequence = lower_parent(parent, graphic);
    assert_eq!(sequence.len(), 4);
    assert_ne!(sequence[0], sequence[1]);
    assert_ne!(sequence[1], sequence[2]);
    assert_ne!(sequence[0], sequence[2]);
    assert_eq!(sequence[3], sequence[0], "wraps back to first shown frame");
}

#[test]
fn graphic_play_once_holds_last_frame() {
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = parent_with_instance("Parent", "GSym", 4, &[("loop", "play once")]);
    let sequence = lower_parent(parent, graphic);
    assert_eq!(sequence.len(), 4);
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1], "holds last frame");
    assert_eq!(sequence[3], sequence[1]);
}

#[test]
fn graphic_single_frame_holds_first_frame() {
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00", "#0000FF"]);
    let parent = parent_with_instance(
        "Parent",
        "GSym",
        3,
        &[("loop", "single frame"), ("firstFrame", "2")],
    );
    let sequence = lower_parent(parent, graphic);
    assert_eq!(sequence.len(), 3);
    assert!(
        sequence.windows(2).all(|w| w[0] == w[1]),
        "one variant held"
    );
    assert_ne!(sequence[0], 0);
}

#[test]
fn graphic_loop_default_plain_placement_unchanged() {
    // Explicit defaults (loop + firstFrame=0) keep the
    // plain placement of the symbol sprite itself.
    let graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    let parent = parent_with_instance(
        "Parent",
        "GSym",
        3,
        &[("loop", "loop"), ("firstFrame", "0")],
    );
    let symbols = vec![graphic, parent];
    let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
    let parent_id = lowerer.symbol_sprite(&leaked[1]).expect("parent lowers");
    let sequence = placed_characters_per_frame(&lowerer, parent_id);
    let graphic_id = leaked[0]
        .name
        .as_deref()
        .and_then(|_| {
            lowerer.defs().iter().find_map(|t| match t {
                swf::Tag::DefineSprite(s) if s.num_frames == 2 => Some(s.id),
                _ => None,
            })
        })
        .expect("graphic sprite");
    assert!(
        sequence.iter().all(|id| *id == graphic_id),
        "plain sprite placed every frame: {sequence:?}"
    );
}

#[test]
fn graphic_loop_unevidenced_forms_gate() {
    // Reverse/ping-pong modes and lastFrame range attrs
    // have no in-tree authored evidence (// inventory): the pinned XSD loop enumeration is
    // exactly loop/play once/single frame with firstFrame
    // only (no lastFrame attribute), FFDec export emits
    // only loop/single frame + firstFrame, and FFDec has
    // no XFL import to pin reverse direction, ping-pong
    // endpoints, or lastFrame range semantics. Every such
    // spelling/form gates in authored_graphic_loop;
    // firstFrame beyond the symbol gates; loop attrs on
    // movie-clip symbols gate.
    let cases: Vec<(&[(&str, &str)], bool)> = vec![
        (&[("loop", "reverse")], true),
        (&[("loop", "reverse loop")], true),
        (&[("loop", "reverse play once")], true),
        (&[("loop", "ping-pong")], true),
        (&[("loop", "pingpong")], true),
        (&[("loop", "ping pong")], true),
        (&[("loopMode", "ping-pong")], true),
        (&[("loopType", "reverse loop")], true),
        (&[("loopMode", "reverse play once")], true),
        (&[("loop", "reverse loop"), ("firstFrame", "1")], true),
        (&[("loop", "play once"), ("lastFrame", "1")], true),
        (
            &[("loop", "loop"), ("firstFrame", "1"), ("lastFrame", "2")],
            true,
        ),
        (&[("loop", "single frame"), ("lastFrame", "1")], true),
        (
            &[
                ("loop", "play once"),
                ("firstFrame", "2"),
                ("lastFrame", "1"),
            ],
            true,
        ),
        (&[("loop", "loop"), ("lastFrame", "bogus")], true),
        (&[("loop", "loop"), ("firstFrame", "9")], true),
        (&[("loop", "bogus")], true),
    ];
    for (attrs, graphic_is_graphic) in cases {
        let mut graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
        if !graphic_is_graphic {
            graphic.symbol_type = ash_xfl::SymbolType::MovieClip;
        }
        let parent = parent_with_instance("Parent", "GSym", 3, attrs);
        let symbols = vec![graphic, parent];
        let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
        let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
        assert!(
            lowerer.symbol_sprite(&leaked[1]).is_none(),
            "{attrs:?} gates"
        );
    }
    // Loop attr on a movie-clip symbol gates too.
    let mut graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    graphic.symbol_type = ash_xfl::SymbolType::MovieClip;
    let parent = parent_with_instance("Parent", "GSym", 3, &[("loop", "play once")]);
    let symbols = vec![graphic, parent];
    let leaked: &'static [ash_xfl::SymbolItem] = Box::leak(symbols.into_boxed_slice());
    let mut lowerer = ash_xfl_compile::Lowerer::new(leaked);
    assert!(lowerer.symbol_sprite(&leaked[1]).is_none());
}

/// Looped-graphic document fixture: authored sounds
/// (`soundName=snd.wav` + attrs) on the given graphic
/// frames; returns the lowered tag stream (defs included).
pub(super) fn sound_doc_lower(
    sound_frames: &[(usize, &[(&str, &str)])],
    loop_attrs: &[(&str, &str)],
    mp3: bool,
) -> Option<Vec<swf::Tag<'static>>> {
    let mut graphic = graphic_symbol("GSym", &["#FF0000", "#00FF00"]);
    for (index, attrs) in sound_frames {
        let frame = &mut graphic.timeline.as_mut().unwrap().layers[0].frames[*index];
        for (k, v) in [("soundName", "snd.wav")]
            .into_iter()
            .chain(attrs.iter().copied())
        {
            frame.raw_attrs.insert(k.to_string(), v.to_string());
        }
    }
    let mut instance = instance_element("GSym", Matrix2d::default());
    for (k, v) in loop_attrs {
        instance
            .raw_attrs
            .insert((*k).to_string(), (*v).to_string());
    }
    let mut root_frame = frame_with(vec![instance], 0, None);
    root_frame.duration = 3;
    let sound = ash_xfl::MediaItem {
        kind: ash_xfl::MediaKind::Sound,
        name: Some("snd.wav".to_string()),
        href: Some("snd.wav".to_string()),
        compression_type: None,
        quality: None,
        raw_attrs: std::collections::BTreeMap::new(),
    };
    let doc: &'static ash_xfl::DomDocument = Box::leak(Box::new(ash_xfl::DomDocument {
        stage: ash_xfl::Stage::default(),
        raw_attrs: std::collections::BTreeMap::new(),
        folders: vec![],
        media: vec![sound],
        fonts: vec![],
        symbol_includes: vec![],
        timelines: vec![timeline_with(vec![layer_with(
            "L",
            ash_xfl::LayerType::Normal,
            vec![root_frame],
        )])],
    }));
    let symbols: &'static [ash_xfl::SymbolItem] = Box::leak(vec![graphic].into_boxed_slice());
    let wav = if mp3 {
        super::xfl_sound_pkg::mp3_frames(6)
    } else {
        super::xfl_sound_pkg::wav_pcm16_mono(22050, &[0; 800])
    };
    let resolver: ash_xfl_compile::FileResolver<'static> =
        Box::new(move |name| (name == "snd.wav").then(|| wav.clone()));
    ash_xfl_compile::Lowerer::new_with_resolver(symbols, Some(resolver)).document_tags(doc)
}

pub(super) fn root_sequence(tags: &[swf::Tag<'_>]) -> Vec<u16> {
    let mut current = 0u16;
    let mut frames = Vec::new();
    for tag in tags {
        match tag {
            swf::Tag::PlaceObject(place) if place.depth == 1 => {
                current = place.action.id().unwrap_or(current);
            }
            swf::Tag::ShowFrame => frames.push(current),
            _ => {}
        }
    }
    frames
}

/// (sound id, sync event, loops) of one sprite's StartSounds.
/// A silent single-shape variant flattens to its shape character
/// (`single_shape_in_snapshot`), which carries no sounds.
pub(super) fn sprite_sounds(
    tags: &[swf::Tag<'_>],
    sprite_id: u16,
) -> Vec<(u16, swf::SoundEvent, u16)> {
    let Some(sprite) = tags.iter().find_map(|t| match t {
        swf::Tag::DefineSprite(s) if s.id == sprite_id => Some(s),
        _ => None,
    }) else {
        return Vec::new();
    };
    sprite
        .tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::StartSound(start) => {
                Some((start.id, start.sound_info.event, start.sound_info.num_loops))
            }
            _ => None,
        })
        .collect()
}

pub(super) fn sound_char_id(tags: &[swf::Tag<'_>]) -> u16 {
    tags.iter()
        .find_map(|t| match t {
            swf::Tag::DefineSound(sound) => Some(sound.id),
            _ => None,
        })
        .expect("sound char")
}

#[test]
fn graphic_loop_over_event_sound_symbol_bakes() {
    // Event sound on graphic frame 0 (loop x3): carried
    // verbatim into the frame-0 variant only.
    let tags = sound_doc_lower(
        &[(0, &[("soundLoop", "3")])],
        &[("loop", "play once")],
        false,
    )
    .expect("event sound bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1]);
    let sound_id = sound_char_id(&tags);
    assert_eq!(
        sprite_sounds(&tags, sequence[0]),
        vec![(sound_id, swf::SoundEvent::Event, 3)]
    );
    assert!(sprite_sounds(&tags, sequence[1]).is_empty());
}

#[test]
fn graphic_loop_over_start_sound_on_later_frame_bakes() {
    // Start-sync sound on graphic frame 1: silent frame-0
    // variant, Start-mode sound in the frame-1 variant.
    let tags = sound_doc_lower(
        &[(1, &[("soundSync", "start")])],
        &[("loop", "play once")],
        false,
    )
    .expect("start sound bakes");
    let sequence = root_sequence(&tags);
    assert_eq!(sequence.len(), 3, "{sequence:?}");
    assert_ne!(sequence[0], sequence[1]);
    assert_eq!(sequence[2], sequence[1]);
    assert!(sprite_sounds(&tags, sequence[0]).is_empty());
    assert_eq!(
        sprite_sounds(&tags, sequence[1]),
        vec![(sound_char_id(&tags), swf::SoundEvent::Start, 1)]
    );
}
