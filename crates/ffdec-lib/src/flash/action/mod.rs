// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action` — AS2
//! pipeline. Slices 6e-59..6e-61 land the wire model:
//! the `Action` base (`action`), the container core
//! (`action_list`), special actions (`special`), the
//! SWF1-SWF7 + flashlite concrete read classes
//! (`swf1`..`swf7`, `flashlite`) and the minimal
//! sequential reader (`reader`, dispatch subset of
//! `SWFInputStream.readAction`).
//!
//! Documented deferrals (later slices, in dependency
//! order): the full jump-queue/container reader
//! (`fixActionList`, constant-pool resolution,
//! `ActionStore` filling, boolean contexts,
//! deobfuscator), per-batch `translate` into the
//! action model items (`model`), `ActionGraphSource`/
//! `ActionLocalData`/dialect, `execute` interpreter,
//! ASM export and serialization.

pub use crate::graph::action;
pub use crate::graph::action_base;
pub mod action_graph;
pub mod action_graph_source;
pub use crate::graph::action_list;
pub use crate::graph::action_local_data;
/// Action graph dialect (defined in
/// `graph::action_model::action_graph_target_dialect` with
/// the action item model); re-exported here for the
/// existing `action::` path.
pub use crate::graph::action_model::action_graph_target_dialect;
pub mod action_register_usage;
pub use crate::graph::action_script_array;
pub use crate::graph::action_script_function;
pub use crate::graph::action_script_object;
pub use crate::graph::action_script_with;
pub use crate::graph::action_second_pass;
pub mod as2;
pub mod cleaners;
pub mod constant_pool_aware_action;
pub mod constant_pool_too_big_exception;
/// Graph-source container impls (defined in
/// `ffdec-graph::action_wire`); re-exported here for
/// the existing paths.
pub use ffdec_graph::action_wire::container_impls;
pub use ffdec_graph::action_wire::container_try;
pub mod deobfuscation;
pub use crate::graph::action_execute as execute;
/// Depth-state adapter (defined in
/// `graph::depth_state_object_adapter`); re-exported
/// here for the existing path.
pub use crate::graph::depth_state_object_adapter;
pub use crate::graph::display_object;
pub mod fastactionlist;
pub use crate::graph::action_wire::flashlite;
pub mod invalid_action_exception;
/// Action item model (defined in `graph::action_model`, the
/// graph-layer item data); re-exported here for the existing
/// `action::model` path.
pub use crate::graph::action_model as model;
pub use crate::graph::local_data_area;
pub mod parser;
pub mod profile;
pub mod reader;
pub use crate::graph::script_value;
pub mod skip_next_action;
pub use crate::graph::action_special as special;
pub mod stage;
pub mod store_type_action;
pub use crate::graph::action_wire::swf1;
pub use crate::graph::action_wire::swf2;
pub use crate::graph::action_wire::swf3;
pub use crate::graph::action_wire::swf4;
pub use crate::graph::action_wire::swf5;
pub use crate::graph::action_wire::swf6;
pub use crate::graph::action_wire::swf7;
pub mod unknown_action_exception;
pub mod unknown_jump_exception;

pub use action::{Action, ActionBase};
pub use action_list::ActionList;
pub use reader::{
    read_action, read_action_list, read_action_list_from_bytes,
    read_action_list_from_bytes_with_mode, read_action_list_with_mode,
};
