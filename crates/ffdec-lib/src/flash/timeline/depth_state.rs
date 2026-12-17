// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `DepthState.java` data core
//! (constructors + equals/hash; rendering
//! and tag synthesis deferred — see `super`
//! module doc).

use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicI64, Ordering};

use crate::flash::swf::Swf;
use crate::flash::tags::resolved_tag::ResolvedTag;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::color_transform::ColorTransform;
use crate::flash::types::filters::Filter;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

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
#[allow(
    clippy::struct_excessive_bools,
    reason = "state flags mirror the Java DepthState fields"
)]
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
    /// Cache-as-bitmap flag (Java
    /// `cacheAsBitmap` field).
    pub cache_as_bitmap_flag: bool,
    /// Blend mode (Java `blendMode`).
    pub blend_mode: i32,
    /// Filters (Java `filters`).
    pub filters: Vec<Option<Filter>>,
    /// Visibility (Java `isVisible`).
    pub is_visible: bool,
    /// Background color (Java
    /// `backGroundColor`).
    pub back_ground_color: Option<Rgba>,
    /// Clip actions (Java `clipActions`).
    pub clip_actions: Option<ClipActions>,
    /// AMF data (Java `amfData`, PlaceObject4).
    pub amf_data: Option<Vec<u8>>,
    /// Ratio (Java `ratio`).
    pub ratio: i32,
    /// Keyframe marker (Java `key`).
    pub key: bool,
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
    /// Motion tween marker (Java
    /// `motionTween`).
    pub motion_tween: bool,
    /// Has image (Java `hasImage`).
    pub has_image: bool,
    /// Manual character override (Java
    /// `manualCharacter`).
    pub manual_character: Option<Box<ResolvedTag>>,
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
            cache_as_bitmap_flag: false,
            blend_mode: 0,
            filters: Vec::new(),
            is_visible: true,
            back_ground_color: None,
            clip_actions: None,
            amf_data: None,
            ratio: -1,
            key: false,
            clip_depth: -1,
            time: 0,
            frame: -1,
            place_frame: -1,
            place_object_tag: None,
            min_place_object_num: 0,
            instance_id: 0,
            motion_tween: false,
            has_image: false,
            manual_character: None,
        }
    }
}

impl DepthState {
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
        self.cache_as_bitmap_flag || !self.filters.is_empty()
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
        self.cache_as_bitmap_flag.hash(state);
        self.blend_mode.hash(state);
        format!("{:?}", self.filters).hash(state);
        self.is_visible.hash(state);
        format!("{:?}", self.back_ground_color).hash(state);
        format!("{:?}", self.clip_actions).hash(state);
        self.amf_data.hash(state);
        self.ratio.hash(state);
        self.clip_depth.hash(state);
        self.time.hash(state);
        self.has_image.hash(state);
    }
}

impl PartialEq for DepthState {
    fn eq(&self, other: &Self) -> bool {
        self.depth == other.depth
            && self.character_id == other.character_id
            && self.cache_as_bitmap_flag == other.cache_as_bitmap_flag
            && self.blend_mode == other.blend_mode
            && self.is_visible == other.is_visible
            && self.ratio == other.ratio
            && self.clip_depth == other.clip_depth
            && self.has_image == other.has_image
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
