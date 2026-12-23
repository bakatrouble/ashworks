// SPDX-License-Identifier: LGPL-3.0-or-later
//! Shared AS1/2 action-graph registry cells (Java
//! `ActionGraphSource` `regNames`/`variables`/`functions`
//! maps): graph-layer data shared between the action graph
//! source and the container translation inputs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::item_arena::ItemId;

/// Shared register-name map cell (Java `regNames`).
pub type SharedRegNames = Rc<RefCell<HashMap<i32, String>>>;
/// Shared variable/function map cell (Java
/// `variables`/`functions`).
pub type SharedActionItems = Rc<RefCell<HashMap<String, ItemId>>>;
