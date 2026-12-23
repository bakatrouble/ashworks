// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/Stage.java`: the stage
//! runtime object (extends `DisplayObject` —
//! embedded as the first field `display`).
//!
//! The timeline is accessed through the erased
//! [`TimelineLike`] surface (implemented below for
//! the container `Timeline`); frame instance
//! members are depth-state adapters behind
//! [`DepthAdapterLike`]. Java resolves the
//! current frame by the `DisplayObject.current_frame`
//! index.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use crate::flash::timeline::builder::Timeline;

use super::depth_state_object_adapter::DepthStateObjectAdapter;
use super::display_object::DisplayObject;
use super::local_data_area::ScriptValue;

/// Depth-state object adapter surface used by
/// the execute model (Java
/// `DepthStateObjectAdapter extends
/// ActionScriptObject`): plain object member
/// dispatch over the wrapped object state.
pub trait DepthAdapterLike: std::fmt::Debug {
    /// Own members snapshot.
    fn adapter_own_members(&self) -> Vec<(String, ScriptValue)>;
    /// Member on this value only.
    fn adapter_this_member(&self, name: &str) -> Option<ScriptValue>;
    /// Sets an own member.
    fn adapter_set_own_member(&mut self, name: &str, member: ScriptValue);
    /// Removes an own member.
    fn adapter_remove_own_member(&mut self, name: &str);
    /// Member names.
    fn adapter_enumerate(&self) -> Vec<String>;
    /// Clears own members and properties.
    fn adapter_clear(&mut self);
}

/// Timeline surface used by the stage (Java
/// `Timeline` frame queries); implemented
/// flash-side over the concrete timeline.
pub trait TimelineLike: std::fmt::Debug {
    /// Total frames (Java `getFrameCount`).
    fn liked_frame_count(&self) -> i32;
    /// Frame index by label, `-1` on miss
    /// (Java `getFrameWithLabel`).
    fn liked_frame_with_label(&self, label: &str) -> i32;
    /// Instance names on one frame in layer
    /// order (Java `Stage.enumerate` walk).
    fn liked_instance_names(&self, frame_index: usize) -> Vec<String>;
    /// Depth-state adapter for the named
    /// instance on one frame (Java
    /// `Stage.getThisMember` walk).
    fn liked_member_at(
        &self,
        frame_index: usize,
        name: &str,
    ) -> Option<Rc<RefCell<dyn DepthAdapterLike>>>;
}

/// Stage object for ActionScript execution
/// (Java `Stage`).
#[derive(Debug, Clone)]
pub struct Stage {
    /// Base display state (Java superclass fields).
    pub display: DisplayObject,
    /// Start time of the movie (Java `startTime`).
    pub start_time: Instant,
    /// Timeline (Java `timeline`; `None` where
    /// Java passes a null timelined).
    pub timeline: Option<Rc<dyn TimelineLike>>,
}

impl Stage {
    /// Constructs a stage (Java `(timelined)`
    /// constructor; port takes the erased timeline
    /// or `None`).
    #[must_use]
    pub fn new(timeline: Option<Rc<dyn TimelineLike>>) -> Self {
        Self {
            display: DisplayObject::new(),
            start_time: Instant::now(),
            timeline,
        }
    }

    fn current_frame_index(&self) -> Option<usize> {
        usize::try_from(self.display.current_frame.saturating_sub(1)).ok()
    }

    /// Instance names on the current frame (Java
    /// `enumerate` override).
    #[must_use]
    pub fn enumerate(&self) -> Vec<String> {
        let Some(index) = self.current_frame_index() else {
            return Vec::new();
        };
        self.timeline
            .as_ref()
            .map_or_else(Vec::new, |tl| tl.liked_instance_names(index))
    }

    /// Member by instance name on the current
    /// frame (Java `getThisMember` override;
    /// `None` where Java returns `null`).
    #[must_use]
    pub fn get_this_member(&self, name: &str) -> Option<ScriptValue> {
        let index = self.current_frame_index()?;
        self.timeline
            .as_ref()
            .and_then(|tl| tl.liked_member_at(index, name))
            .map(ScriptValue::DepthAdapter)
    }

    /// Elapsed movie time in milliseconds (Java
    /// `getTime`).
    #[must_use]
    pub fn get_time(&self) -> i64 {
        i64::try_from(self.start_time.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    /// Total frames (Java `getTotalFrames`
    /// override).
    #[must_use]
    pub fn get_total_frames(&self) -> i32 {
        match &self.timeline {
            None => 1,
            Some(timeline) => timeline.liked_frame_count(),
        }
    }

    /// Goto frame (Java `gotoFrame` override:
    /// display clamp + frame follow; the port
    /// resolves the frame by index, so only the
    /// clamped current frame is stored).
    pub fn goto_frame(&mut self, frame_num: i32) {
        let total = self.get_total_frames();
        let clamped = frame_num.clamp(1, total.max(1));
        self.display.current_frame = clamped;
    }

    /// Goto label (Java `gotoLabel` override).
    pub fn goto_label(&mut self, label: &str) {
        let Some(timeline) = &self.timeline else {
            return;
        };
        let frame = timeline.liked_frame_with_label(label);
        if frame != -1 {
            self.goto_frame(frame + 1);
        }
    }

    /// Stops sounds (Java `stopSounds`; upstream
    /// no-op).
    pub fn stop_sounds(&mut self) {}

    /// Toggles quality (Java `toggleQuality`;
    /// upstream no-op).
    pub fn toggle_quality(&mut self) {}

    /// Gets a URL (Java `getURL`; upstream no-op).
    pub fn get_url(&mut self, _url: &str, _target: &str) {}

    /// Traces values (Java `trace`; upstream
    /// no-op).
    pub fn trace(&mut self, _values: &[ScriptValue]) {}
}

impl DepthAdapterLike for DepthStateObjectAdapter {
    fn adapter_own_members(&self) -> Vec<(String, ScriptValue)> {
        self.object.get_own_members()
    }

    fn adapter_this_member(&self, name: &str) -> Option<ScriptValue> {
        self.object.get_this_member(name)
    }

    fn adapter_set_own_member(&mut self, name: &str, member: ScriptValue) {
        self.object.set_own_member(name, member);
    }

    fn adapter_remove_own_member(&mut self, name: &str) {
        self.object.remove_own_member(name);
    }

    fn adapter_enumerate(&self) -> Vec<String> {
        self.object.enumerate()
    }

    fn adapter_clear(&mut self) {
        self.object.clear();
    }
}

impl TimelineLike for Timeline {
    fn liked_frame_count(&self) -> i32 {
        self.get_frame_count()
    }

    fn liked_frame_with_label(&self, label: &str) -> i32 {
        self.get_frame_with_label(label)
    }

    fn liked_instance_names(&self, frame_index: usize) -> Vec<String> {
        let mut ret = Vec::new();
        if let Some(frame) = self.frames.get(frame_index) {
            for ds in frame.layers.values() {
                if let Some(name) = &ds.instance_name {
                    ret.push(name.clone());
                }
            }
        }
        ret
    }

    fn liked_member_at(
        &self,
        frame_index: usize,
        name: &str,
    ) -> Option<Rc<RefCell<dyn DepthAdapterLike>>> {
        let frame = self.frames.get(frame_index)?;
        for ds in frame.layers.values() {
            if ds.instance_name.as_deref() == Some(name) {
                return Some(Rc::new(RefCell::new(DepthStateObjectAdapter::new(
                    ds.clone(),
                ))));
            }
        }
        None
    }
}
