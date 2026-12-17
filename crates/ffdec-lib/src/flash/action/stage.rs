// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `flash/action/Stage.java`: the stage
//! runtime object (extends `DisplayObject` —
//! embedded as the first field `display`).
//!
//! Documented deviations: Java holds live
//! `Timelined`/`Timeline`/`Frame` references; the
//! port takes an owned `Timeline` (cloned
//! `Option` at construction; `None` mirrors
//! Java's `null` timelined) and resolves the
//! current frame by `DisplayObject.current_frame`
//! index. `enumerate` iterates the port's
//! depth-ordered layer map (Java iterates a
//! `HashMap`, order unspecified).

use std::time::Instant;

use crate::flash::timeline::builder::Timeline;
use crate::flash::timeline::frame::Frame;

use super::depth_state_object_adapter::DepthStateObjectAdapter;
use super::display_object::DisplayObject;
use super::local_data_area::ScriptValue;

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
    pub timeline: Option<Timeline>,
}

impl Stage {
    /// Constructs a stage (Java `(timelined)`
    /// constructor; port takes the owned timeline
    /// or `None`).
    #[must_use]
    pub fn new(timeline: Option<Timeline>) -> Self {
        Self {
            display: DisplayObject::new(),
            start_time: Instant::now(),
            timeline,
        }
    }

    /// Current frame state via the display
    /// current-frame index (Java `frame` field).
    #[must_use]
    pub fn current_frame_state(&self) -> Option<&Frame> {
        let index = usize::try_from(self.display.current_frame.saturating_sub(1)).ok()?;
        self.timeline.as_ref().and_then(|tl| tl.frames.get(index))
    }

    /// Instance names on the current frame (Java
    /// `enumerate` override).
    #[must_use]
    pub fn enumerate(&self) -> Vec<String> {
        let mut ret = Vec::new();
        if let Some(frame) = self.current_frame_state() {
            for ds in frame.layers.values() {
                if let Some(name) = &ds.instance_name {
                    ret.push(name.clone());
                }
            }
        }
        ret
    }

    /// Member by instance name on the current
    /// frame (Java `getThisMember` override;
    /// `None` where Java returns `null`).
    #[must_use]
    pub fn get_this_member(&self, name: &str) -> Option<ScriptValue> {
        if let Some(frame) = self.current_frame_state() {
            for ds in frame.layers.values() {
                if ds.instance_name.as_deref() == Some(name) {
                    return Some(ScriptValue::depth_adapter(DepthStateObjectAdapter::new(
                        ds.clone(),
                    )));
                }
            }
        }
        None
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
            Some(timeline) => timeline.get_frame_count(),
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
        let frame = timeline.get_frame_with_label(label);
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
