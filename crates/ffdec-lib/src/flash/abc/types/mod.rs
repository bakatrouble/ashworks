// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.abc.types`
//! (conversion data types used by the AVM2Code
//! pipeline).

/// Assigned-value IR payload (defined in
/// `graph::assigned_value` with the conversion data);
/// re-exported here for the existing `types::` paths.
pub use crate::graph::assigned_value;
pub use crate::graph::convert_data;
/// Decimal128 value (defined in `graph::decimal128` beside
/// `EcmaValue`, which wraps it); re-exported here for the
/// existing `types::decimal128` path.
pub use crate::graph::decimal128;
/// DPD decode table for [`decimal128`] (defined in
/// `graph::decimal128_dpd_table`); re-exported here for the
/// existing `types::decimal128_dpd_table` path.
pub use crate::graph::decimal128_dpd_table;
/// Float4 value (defined in `graph::float4` beside
/// `EcmaValue`, which wraps it); re-exported here for the
/// existing `types::float4` path.
pub use crate::graph::float4;
pub mod method_body;
pub use crate::graph::method_cache;
pub mod traits;
