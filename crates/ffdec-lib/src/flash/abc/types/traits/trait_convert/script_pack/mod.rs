// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `ScriptInfo.getPacks` +
//! `ScriptPack.convert`/`appendTo` over
//! in-tree `ash_abc_core::structured` records (the
//! Java `ClassPath`/`Openable` file machinery
//! collapses to plain fields here).
//!
//! Documented deviations:
//! - `Trait.writeImports` runs with its
//!   method-info branch deferred (see
//!   `super::write_imports` module doc).
//! - Trait `convert()` pre-pass runs in
//!   `convert_pack` (scratch writer, shared
//!   `ConvertData`) before printing, as Java's
//!   `NulWriter` pass (landed;
//!   deviations: per-trait fresh fqn lists match
//!   upstream, but the parallel convert task
//!   fan-out stays sequential here).
//! - identifier replacement tables deferred
//!   (`[SWF]` document-class lines landed 3c via
//!   `ConvertData.swf_metadata_lines`).
//!   (`[Embed]` headers print from
//!   `ConvertData.embed_lines`, see
//!   `super::class_trait::embed`.)

use std::collections::HashSet;

/// Script pack record (defined in
/// `graph::trait_convert_hooks` with the hooks trait);
/// re-exported here for the existing path.
pub use crate::graph::trait_convert_hooks::ScriptPack;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::dotted_chain::DottedChain;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::swf::Swf;

pub mod batch;
pub mod batch_pack_accessors;
pub mod batch_settings;
pub mod batch_settings_seq;
pub mod method_prefetch;
pub mod source;

use crate::flash::abc::types::traits::trait_convert::TRAIT_SCRIPT_INITIALIZER;
use crate::flash::abc::types::traits::trait_convert::TRAIT_UNKNOWN;
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use crate::flash::search::MethodId;
pub use batch::{
    BatchPackError, BatchPackOutcome, to_source_packs_parallel, to_source_packs_sequential,
};
pub use batch_settings::{
    BatchPackSettings, to_source_packs_parallel_indexed, to_source_packs_parallel_with_settings,
};
pub use batch_settings_seq::{
    to_source_packs_sequential_indexed, to_source_packs_sequential_with_settings,
};

const KIND_PACKAGE: i32 = 22;
const KIND_PACKAGE_INTERNAL: i32 = 23;

pub(crate) fn simple_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

pub(crate) fn is_package_kind(kind: i32) -> bool {
    kind == KIND_PACKAGE || kind == KIND_PACKAGE_INTERNAL
}

/// Method-body lookup (defined in `graph::abc_namespaces`);
/// re-exported here for the existing paths.
pub use crate::graph::abc_namespaces::find_body_rc;

/// Packs for one script (Java
/// `ScriptInfo.getPacks` core; the pack cache
/// is dropped).
#[must_use]
pub fn script_packs(
    abc: &Rc<Abc>,
    script_index: i32,
    package_prefix: Option<&str>,
) -> Vec<ScriptPack> {
    let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
    else {
        return Vec::new();
    };
    let pool = Avm2ConstantPool::new(abc.clone());
    let traits = &script.traits;

    let mut initial_private: Vec<usize> = Vec::new();
    for (index, trait_) in traits.iter().enumerate() {
        if is_package_kind(simple_kind(&pool, trait_)) {
            break;
        }
        initial_private.push(index);
    }
    let public_count = traits
        .iter()
        .filter(|trait_| is_package_kind(simple_kind(&pool, trait_)))
        .count();
    let is_simple = public_count == 1;

    let mut packs: Vec<ScriptPack> = Vec::new();
    for (index, trait_) in traits.iter().enumerate() {
        if !is_simple && (trait_.tag() == 0 || trait_.tag() == 6) {
            continue;
        }
        if !is_package_kind(simple_kind(&pool, trait_)) {
            continue;
        }
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        let package_name = pool
            .multiname_simple_namespace_name(name_idx)
            .map_or_else(String::new, |chain| chain.to_string());
        let object_name = pool.multiname_get_name(name_idx, &HashSet::new(), &[], true, false);
        let suffix = pool.multiname_namespace_suffix(name_idx);
        let mut trait_indices: Vec<usize> = vec![index];
        if !initial_private.is_empty() {
            trait_indices.append(&mut initial_private);
        }
        for (offset, next_trait) in traits.iter().skip(index + 1).enumerate() {
            if is_package_kind(simple_kind(&pool, next_trait)) {
                break;
            }
            trait_indices.push(index + 1 + offset);
        }
        if package_prefix.is_none_or(|prefix| package_name.starts_with(prefix)) {
            packs.push(ScriptPack {
                package_name,
                script_name: object_name,
                namespace_suffix: suffix,
                abc: abc.clone(),
                script_index,
                trait_indices,
                is_simple,
            });
        }
    }
    if packs.is_empty() && !initial_private.is_empty() {
        for trait_index in initial_private {
            let private_trait = &traits[trait_index];
            let name_idx = i32::try_from(private_trait.name).unwrap_or(0);
            packs.push(ScriptPack {
                package_name: pool
                    .multiname_simple_namespace_name(name_idx)
                    .map_or_else(String::new, |chain| chain.to_string()),
                script_name: pool.multiname_get_name(name_idx, &HashSet::new(), &[], true, false),
                namespace_suffix: pool.multiname_namespace_suffix(name_idx),
                abc: abc.clone(),
                script_index,
                trait_indices: vec![trait_index],
                is_simple,
            });
        }
    }
    if !is_simple {
        packs.push(ScriptPack {
            package_name: String::new(),
            script_name: format!("script_{script_index}"),
            namespace_suffix: String::new(),
            abc: abc.clone(),
            script_index,
            trait_indices: Vec::new(),
            is_simple,
        });
    }
    packs
}
