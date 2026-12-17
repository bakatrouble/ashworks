// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.action` — AS2
//! pipeline. Slice 6e-59 lands the wire model: the
//! `Action` base (`action`), the container core
//! (`action_list`), special actions (`special`), the
//! SWF1-SWF4 concrete read classes (`swf1`, `swf2`,
//! `swf3`, `swf4`) and the minimal sequential reader
//! (`reader`, dispatch subset of
//! `SWFInputStream.readAction`).
//!
//! Documented deferrals (later slices, in dependency
//! order): SWF6/7 + flashlite read classes and their
//! dispatch, the full jump-queue/container reader
//! (`fixActionList`, constant-pool resolution,
//! `ActionStore` filling, boolean contexts,
//! deobfuscator), per-batch `translate` into the
//! action model items (`model`), `ActionGraphSource`/
//! `ActionLocalData`/dialect, `execute` interpreter,
//! ASM export and serialization.

#[allow(
    clippy::module_inception,
    reason = "Java Action -> action::action (file map path), as in graph::graph"
)]
pub mod action;
pub mod action_list;
pub mod model;
pub mod reader;
pub mod special;
pub mod swf1;
pub mod swf2;
pub mod swf3;
pub mod swf4;
pub mod swf5;

pub use action::{Action, ActionBase};
pub use action_list::ActionList;
pub use reader::{read_action, read_action_list, read_action_list_from_bytes};
