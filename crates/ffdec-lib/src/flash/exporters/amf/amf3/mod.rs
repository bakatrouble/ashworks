// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters.amf.amf3`
//! (AMF3 exporter; see the file map in
//!).

pub mod amf3_exporter;
pub mod render;
pub mod render_container_inputs;
pub mod render_containers;
pub mod render_object_branches;
pub mod render_vector_inputs;
pub mod render_vectors;

pub use amf3_exporter::{amf_map_to_string, amf_to_string, amf_to_string_with, populate_objects};
