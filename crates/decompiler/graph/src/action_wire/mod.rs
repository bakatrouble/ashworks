// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS1/2 wire action types (SWF4–7 + flashlite action
//! definitions and their translate bodies): graph-layer
//! wire data shared by the action item model; the reader
//! and execute dispatch stay on the dialect side.

pub mod container_impls;
pub mod container_try;
pub mod flashlite;
pub mod swf1;
pub mod swf2;
pub mod swf3;
pub mod swf4;
pub mod swf5;
pub mod swf6;
pub mod swf7;
