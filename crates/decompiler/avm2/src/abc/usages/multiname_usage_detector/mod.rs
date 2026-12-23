// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `MultinameUsageDetector.java` over
//! in-tree `abc` records.
//!
//! Documented deviations:
//! - Out-of-range indices are skipped (Java throws
//!   index errors).
//! - Method bodies are found by last matching body
//!   (Java `ABC.findBody` map semantics).
//! - Instruction operands come from decoding the
//!   body bytes (Java `body.getCode()`).

use ash_abc_core::structured::{Abc, MethodBody};

pub mod all_usage;
pub mod single_usage;
pub mod single_usage_traits;

pub use all_usage::find_all_usage;
pub use single_usage::{find_multiname_usage, find_usages};

use super::multinames::MultinameUsage;

/// Trait-context arguments threaded through the
/// Java detector walks.
#[derive(Clone, Copy)]
struct Ctx {
    script_index: i32,
    class_index: i32,
    trait_index: usize,
    traits_type: i32,
    is_initializer: bool,
    parent_trait_index: i32,
}

/// Detector kind (Java `getKind` returns `"string"`
/// upstream — preserved as written).
#[must_use]
pub const fn kind() -> &'static str {
    "string"
}

/// Pushes a usage when the index is in range
/// (Java `ret.get(index).add` throws out of range).
fn push_usage(ret: &mut [Vec<MultinameUsage>], index: usize, usage: MultinameUsage) {
    if let Some(slot) = ret.get_mut(index) {
        slot.push(usage);
    }
}

/// Last body for a method info (Java
/// `ABC.findBody` last-wins map).
fn lookup_body_by_index(abc: &Abc, method_info: u32) -> Option<&MethodBody> {
    abc.bodies
        .iter()
        .rev()
        .find(|body| body.method == method_info)
}
