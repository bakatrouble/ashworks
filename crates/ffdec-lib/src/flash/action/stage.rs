// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flash-side stage surfaces: the erased
//! timeline/adapter implementations behind the
//! graph-layer stage (Java `Stage` frame walk
//! over `Timeline`/`Frame`/`DepthState`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::flash::timeline::builder::Timeline;
use crate::graph::local_data_area::ScriptValue;
use crate::graph::stage::{DepthAdapterLike, TimelineLike};

use super::depth_state_object_adapter::DepthStateObjectAdapter;

/// Stage object (defined in `graph::stage`, the
/// graph-layer runtime datum); re-exported here
/// for the existing path.
pub use crate::graph::stage::Stage;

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
