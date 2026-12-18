// SPDX-License-Identifier: LGPL-3.0-or-later
//! Converted method-body cache (Java `MethodBody.convertedItems`
//! / `MethodBody.convert` -> `toString` reuse).
//!
//! The script exporter runs a conversion pre-pass (side effects
//! on `ConvertData.assignedValues`) and then prints the pack.
//! Converting each body twice is wasted work; this cache keeps
//! the converted items and the conversion's seen-methods set
//! per body/context so the print pass reuses them.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use abc::structured::Abc;

use crate::flash::abc::types::convert_data::ConvertData;
use crate::graph::graph_target_item::GraphTargetItem;

/// Cache key of one converted method body (method, owning class
/// and script, static flag, initializer kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MethodCacheKey {
    /// ABC method index.
    pub method: u32,
    /// Owning class index (-1 for script context).
    pub class_index: i32,
    /// Owning script index.
    pub script_index: i32,
    /// Static method flag.
    pub is_static: bool,
    /// Initializer type (0 for regular methods).
    pub initializer: i32,
}

/// Converted body items plus the conversion context the print
/// pass needs.
pub struct CachedMethod {
    /// Converted graph items.
    pub items: Vec<Box<dyn GraphTargetItem>>,
    /// Seen-methods set from conversion.
    pub seen_methods: HashSet<i32>,
    /// Used-deobfuscations set from conversion.
    pub used_deobfuscations: HashSet<String>,
    /// Local register names computed during conversion (reused
    /// by the print pass instead of decoding the code again).
    pub local_reg_names: HashMap<i32, String>,
}

/// Shared cache entry so callers can hold the items across
/// mutable borrows of `ConvertData` without deep-cloning boxes.
pub type CachedMethodRef = Rc<CachedMethod>;

/// Returns the cached conversion for `key`, converting once via
/// `convert` on a miss and storing the shared entry.
pub fn cached_or_convert(
    convert_data: &mut ConvertData,
    key: MethodCacheKey,
    convert: impl FnOnce(&mut ConvertData) -> CachedMethod,
) -> CachedMethodRef {
    if let Some(cached) = convert_data.cached_method(&key) {
        return cached;
    }
    let cached = convert(convert_data);
    convert_data.store_method(key, cached)
}

/// Send+Sync seed carried in `ConvertData` during parallel batch
/// renders so method bodies can be rendered on pool workers.
pub struct MethodRenderSeed {
    /// Batch call id (thread-local indexing cache key).
    pub batch_id: usize,
    /// SWF-wide ABC snapshot (position-aligned with the batch).
    pub abcs: Arc<Vec<Abc>>,
}
