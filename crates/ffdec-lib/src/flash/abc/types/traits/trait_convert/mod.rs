// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of Trait AS conversion helpers over in-tree
//! `ash_abc_core::structured::Trait`; deviations: SkinPart/API metadata
//! synthesis deferred, identity identifier printing, highlight
//! calls dropped (emitted text unchanged).

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

/// Trait instance initializer index (Java
/// `TRAIT_INSTANCE_INITIALIZER`).
pub const TRAIT_INSTANCE_INITIALIZER: i32 = -1;
/// Trait class initializer index (Java
/// `TRAIT_CLASS_INITIALIZER`).
pub const TRAIT_CLASS_INITIALIZER: i32 = -2;
/// Trait script initializer index (Java
/// `TRAIT_SCRIPT_INITIALIZER`).
pub const TRAIT_SCRIPT_INITIALIZER: i32 = -3;
/// Trait unknown index (Java `TRAIT_UNKNOWN`).
pub const TRAIT_UNKNOWN: i32 = -4;
/// Metadata name skipped by `getMetaData`.
pub const METADATA_DEFINITION: &str = "__go_to_definition_help";
/// Metadata name skipped by `getMetaData`.
pub const METADATA_CTOR_DEFINITION: &str = "__go_to_ctor_definition_help";

pub mod class_trait;
/// Declaration-token rendering (defined in
/// `graph::decl_tokens` with the graph-layer item data);
/// re-exported here for the existing path.
pub use crate::graph::decl_tokens;
pub mod dependencies;
pub mod method_infos;
/// Generated-namespace registry (defined in
/// `graph::namespaces` with the decl-token data);
/// re-exported here for the existing path.
pub use crate::graph::namespaces;
pub mod script_pack;
pub mod traps;
/// Value-kind routing (defined in `graph::value_kind` with
/// the constant-pool data); re-exported here for the
/// existing `trait_convert::value_kind` path.
pub use crate::graph::value_kind;
pub mod write_imports;

pub use class_trait::{TraitKindFilter, embed_lines_by_class, swf_metadata_line_by_class};
pub use dependencies::{trait_get_dependencies, trait_package, traits_get_dependencies};
pub use method_infos::{global_trait_id, trait_get_method_infos, traits_get_method_infos};
pub use namespaces::GeneratedNamespaces;
pub use script_pack::{ScriptPack, script_packs};
pub use traps::{trait_remove_traps, traits_remove_traps};
pub use value_kind::{is_namespace_value_kind, value_kind_as_string};
pub use write_imports::{BUILTIN_CLASSES, ImportBlock};

/// Metadata table (Java `getMetaDataTable`
/// without the SkinPart synthesis).
#[must_use]
pub fn get_metadata_table(
    abc: &Abc,
    pool: &Avm2ConstantPool,
    trait_: &Trait,
) -> Vec<(String, Vec<(String, String)>)> {
    let mut result: Vec<(String, Vec<(String, String)>)> = Vec::new();
    let Some(metadata) = &trait_.metadata else {
        return result;
    };
    for index in metadata {
        let Some(entry) = abc
            .metadata
            .get(usize::try_from(*index).unwrap_or(usize::MAX))
        else {
            continue;
        };
        let name = pool.get_string(i32::try_from(entry.name).unwrap_or(0));
        let mut data: Vec<(String, String)> = Vec::new();
        for (key_index, value_index) in entry.keys.iter().zip(entry.values.iter()) {
            data.push((
                pool.get_string(i32::try_from(*key_index).unwrap_or(0)),
                pool.get_string(i32::try_from(*value_index).unwrap_or(0)),
            ));
        }
        result.push((name, data));
    }
    result
}
