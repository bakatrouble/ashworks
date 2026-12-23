// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DepthState.java` data core
//! (constructors + equals/hash +
//! `to_place_object_tag` synthesis,
//! ; rendering deferred — see
//! `super` module doc).

use crate::flash::tags::place_object2_tag::WithPartsInputs;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicI64, Ordering};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::color_transform::ColorTransform;
use crate::flash::types::filters::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::depth_state_synth::SynthesizedPlace;

static LAST_INSTANCE_ID: AtomicI64 = AtomicI64::new(0);

/// Next depth-state instance id (Java
/// `DepthState.getNewInstanceId`).
#[must_use]
pub fn new_instance_id() -> i64 {
    LAST_INSTANCE_ID.fetch_add(1, Ordering::SeqCst) + 1
}

/// Placed-object state at one depth (Java
/// `DepthState` core fields).
#[derive(Debug, Clone)]
pub struct DepthState {
    /// Depth (Java `depth`).
    pub depth: i32,
    /// Character id (Java `characterId`).
    pub character_id: i32,
    /// Transform matrix (Java `matrix`).
    pub matrix: Option<Matrix>,
    /// Temporary matrix (Java
    /// `temporaryMatrix`).
    pub temporary_matrix: Option<Matrix>,
    /// Instance name (Java `instanceName`).
    pub instance_name: Option<String>,
    /// Class name (Java `className`).
    pub class_name: Option<String>,
    /// Color transform (Java
    /// `colorTransForm`).
    pub color_trans_form: Option<ColorTransform>,
    /// Blend mode (Java `blendMode`).
    pub blend_mode: i32,
    /// Filters (Java `filters`).
    pub filters: Vec<Option<Filter>>,
    /// Background color (Java
    /// `backGroundColor`).
    pub back_ground_color: Option<Rgba>,
    /// Clip actions (Java `clipActions`).
    pub clip_actions: Option<ClipActions>,
    /// AMF data (Java `amfData`, PlaceObject4).
    pub amf_data: Option<Vec<u8>>,
    /// Ratio (Java `ratio`).
    pub ratio: i32,
    /// Clip depth (Java `clipDepth`).
    pub clip_depth: i32,
    /// Time within instance (Java `time`).
    pub time: i32,
    /// Owning frame index (Java `frame`).
    pub frame: i32,
    /// Place frame index (Java `placeFrame`).
    pub place_frame: i32,
    /// Placing tag clone (Java
    /// `placeObjectTag`).
    pub place_object_tag: Option<Box<ResolvedTag>>,
    /// Minimum place-object num (Java
    /// `minPlaceObjectNum`).
    pub min_place_object_num: i32,
    /// Instance id (Java `instanceId`).
    pub instance_id: i64,
    /// Manual character override (Java
    /// `manualCharacter`).
    pub manual_character: Option<Box<ResolvedTag>>,
    /// Flag bits: cache-as-bitmap / visible /
    /// keyframe / motion-tween / has-image (see the
    /// `*_FLAG` consts in the impl below).
    flags: u32,
}

impl Default for DepthState {
    fn default() -> Self {
        Self {
            depth: -1,
            character_id: -1,
            matrix: None,
            temporary_matrix: None,
            instance_name: None,
            class_name: None,
            color_trans_form: None,
            blend_mode: 0,
            filters: Vec::new(),
            back_ground_color: None,
            clip_actions: None,
            amf_data: None,
            ratio: -1,
            clip_depth: -1,
            time: 0,
            frame: -1,
            place_frame: -1,
            place_object_tag: None,
            min_place_object_num: 0,
            instance_id: 0,
            manual_character: None,
            flags: Self::IS_VISIBLE_FLAG,
        }
    }
}

impl DepthState {
    pub const CACHE_AS_BITMAP_FLAG: u32 = 1 << 0;
    pub const IS_VISIBLE_FLAG: u32 = 1 << 1;
    pub const KEY_FLAG: u32 = 1 << 2;
    pub const MOTION_TWEEN_FLAG: u32 = 1 << 3;
    pub const HAS_IMAGE_FLAG: u32 = 1 << 4;

    /// Cache-as-bitmap flag (Java `cacheAsBitmap`).
    #[must_use]
    pub const fn cache_as_bitmap_flag(&self) -> bool {
        self.flags & Self::CACHE_AS_BITMAP_FLAG != 0
    }

    /// Sets the cache-as-bitmap flag.
    pub fn set_cache_as_bitmap_flag(&mut self, on: bool) {
        if on {
            self.flags |= Self::CACHE_AS_BITMAP_FLAG;
        } else {
            self.flags &= !Self::CACHE_AS_BITMAP_FLAG;
        }
    }

    /// Visibility (Java `isVisible`).
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.flags & Self::IS_VISIBLE_FLAG != 0
    }

    /// Sets the visibility flag.
    pub fn set_is_visible(&mut self, on: bool) {
        if on {
            self.flags |= Self::IS_VISIBLE_FLAG;
        } else {
            self.flags &= !Self::IS_VISIBLE_FLAG;
        }
    }

    /// Keyframe marker (Java `key`).
    #[must_use]
    pub const fn key(&self) -> bool {
        self.flags & Self::KEY_FLAG != 0
    }

    /// Sets the keyframe marker.
    pub fn set_key(&mut self, on: bool) {
        if on {
            self.flags |= Self::KEY_FLAG;
        } else {
            self.flags &= !Self::KEY_FLAG;
        }
    }

    /// Motion tween marker (Java `motionTween`).
    #[must_use]
    pub const fn motion_tween(&self) -> bool {
        self.flags & Self::MOTION_TWEEN_FLAG != 0
    }

    /// Sets the motion tween marker.
    pub fn set_motion_tween(&mut self, on: bool) {
        if on {
            self.flags |= Self::MOTION_TWEEN_FLAG;
        } else {
            self.flags &= !Self::MOTION_TWEEN_FLAG;
        }
    }

    /// Has image (Java `hasImage`).
    #[must_use]
    pub const fn has_image(&self) -> bool {
        self.flags & Self::HAS_IMAGE_FLAG != 0
    }

    /// Sets the has-image flag.
    pub fn set_has_image(&mut self, on: bool) {
        if on {
            self.flags |= Self::HAS_IMAGE_FLAG;
        } else {
            self.flags &= !Self::HAS_IMAGE_FLAG;
        }
    }

    /// Fresh state (Java `(SWF, Frame,
    /// Frame)` ctor core).
    #[must_use]
    pub fn new(frame: i32, place_frame: i32) -> Self {
        Self {
            frame,
            place_frame,
            instance_id: new_instance_id(),
            ..Self::default()
        }
    }

    /// Copy constructor (Java `(DepthState,
    /// Frame, Frame, sameInstance)`).
    #[must_use]
    pub fn copy_from(obj: &DepthState, frame: i32, place_frame: i32, same_instance: bool) -> Self {
        let mut ret = obj.clone();
        ret.frame = frame;
        ret.place_frame = place_frame;
        if same_instance {
            ret.time += 1;
            // instanceId copied by clone.
        } else {
            ret.instance_id = new_instance_id();
        }
        ret
    }

    /// Whether bitmap caching applies (Java
    /// `cacheAsBitmap()` method).
    #[must_use]
    pub fn cache_as_bitmap(&self) -> bool {
        self.cache_as_bitmap_flag() || !self.filters.is_empty()
    }

    /// Synthesize a placement tag at `depth`
    /// (Java `toPlaceObjectTag`, DepthState.java:273-287):
    /// variant chosen by `min_place_object_num`;
    /// move flag always false. Java quirks kept:
    /// cache/visible flags always present (Integer
    /// autoboxed 0/1), PO4 synthesis drops
    /// `amfData` (null literal upstream), PO1
    /// matrix falls back to identity when unset.
    #[must_use]
    pub fn to_place_object_tag(&self, depth: i32) -> ResolvedTag {
        use crate::flash::tags::place_object_tag::PlaceObjectTag;
        use crate::flash::tags::place_object2_tag::PlaceObject2Tag;
        use crate::flash::tags::tag::Tag;
        use crate::flash::types::cxform::Cxform;
        use crate::flash::types::cxform_with_alpha::CxformWithAlpha;

        let cxfa = self
            .color_trans_form
            .as_ref()
            .map(CxformWithAlpha::from_color_transform);
        if self.min_place_object_num <= 1 {
            let cx0 = self
                .color_trans_form
                .as_ref()
                .map(Cxform::from_color_transform);
            return ResolvedTag::PlaceObject(PlaceObjectTag::with_parts(
                Tag::new(PlaceObjectTag::ID, PlaceObjectTag::NAME, None),
                self.character_id,
                depth,
                self.matrix.clone().unwrap_or_default(),
                cx0,
            ));
        }
        if self.min_place_object_num == 2 {
            return ResolvedTag::PlaceObject2(PlaceObject2Tag::with_parts(
                self.clip_depth,
                self.clip_actions.clone(),
                &WithPartsInputs {
                    tag: Tag::new(PlaceObject2Tag::ID, PlaceObject2Tag::NAME, None),
                    place_flag_move: false,
                    depth,
                    character_id: self.character_id,
                    matrix: self.matrix.clone(),
                    color_transform: cxfa,
                    ratio: self.ratio,
                    name: self.instance_name.clone(),
                },
            ));
        }
        let synth = SynthesizedPlace::from_state(self, cxfa);
        if self.min_place_object_num == 3 {
            return ResolvedTag::PlaceObject3(synth.into_place3(depth));
        }
        ResolvedTag::PlaceObject4(synth.into_place4(depth))
    }

    /// Character tag for this state (Java
    /// `getCharacter`).
    #[must_use]
    pub fn get_character<'a>(&self, swf: &'a Swf) -> Option<&'a ResolvedTag> {
        if let Some(manual) = &self.manual_character {
            // Manual tags are clones; the port
            // cannot return a reference into
            // `swf` for them (documented).
            let _ = manual;
        }
        if self.character_id == -1 {
            return self
                .class_name
                .as_deref()
                .and_then(|name| swf.get_character_by_class(name));
        }
        swf.get_character(self.character_id)
    }

    fn hash_fields<H: Hasher>(&self, state: &mut H) {
        // Java `hashCode` recurrence; only
        // Eq-consistency matters for the port.
        self.depth.hash(state);
        self.character_id.hash(state);
        format!("{:?}", self.matrix).hash(state);
        self.instance_name.hash(state);
        self.class_name.hash(state);
        format!("{:?}", self.color_trans_form).hash(state);
        self.cache_as_bitmap_flag().hash(state);
        self.blend_mode.hash(state);
        format!("{:?}", self.filters).hash(state);
        self.is_visible().hash(state);
        format!("{:?}", self.back_ground_color).hash(state);
        format!("{:?}", self.clip_actions).hash(state);
        self.amf_data.hash(state);
        self.ratio.hash(state);
        self.clip_depth.hash(state);
        self.time.hash(state);
        self.has_image().hash(state);
    }
}

impl PartialEq for DepthState {
    fn eq(&self, other: &Self) -> bool {
        self.depth == other.depth
            && self.character_id == other.character_id
            && self.cache_as_bitmap_flag() == other.cache_as_bitmap_flag()
            && self.blend_mode == other.blend_mode
            && self.is_visible() == other.is_visible()
            && self.ratio == other.ratio
            && self.clip_depth == other.clip_depth
            && self.has_image() == other.has_image()
            && self.instance_name == other.instance_name
            && self.class_name == other.class_name
            && self.matrix == other.matrix
            && self.color_trans_form == other.color_trans_form
            // Port `Filter` has no PartialEq; debug
            // forms compare equal for equal values.
            && format!("{:?}", self.filters) == format!("{:?}", other.filters)
            && self.back_ground_color == other.back_ground_color
            && self.clip_actions == other.clip_actions
            && self.amf_data == other.amf_data
            && self.time == other.time
    }
}

impl Eq for DepthState {}

impl Hash for DepthState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash_fields(state);
    }
}
