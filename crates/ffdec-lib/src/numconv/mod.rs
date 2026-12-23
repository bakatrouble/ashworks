// SPDX-License-Identifier: LGPL-3.0-or-later
//! Central numeric conversion helpers: the handful of
//! cast/comparison shapes the port needs, each with its
//! own conversion semantics stated once here instead of
//! per-call-site attributes.

pub mod byte_array_range;
pub mod byte_hex;
pub mod fix_item_counter_stack;
pub mod float;
pub mod java_double;
pub mod utf8_codec;
pub mod wrap;

pub use float::*;
pub use wrap::*;
