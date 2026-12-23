// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of Trait AS conversion helpers over in-tree
//! `ash_abc_core::structured::Trait`; deviations: SkinPart/API metadata
//! synthesis deferred, identity identifier printing, highlight
//! calls dropped (emitted text unchanged).

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;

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

/// Metadata table (defined in `graph::decl_tokens::common`);
/// re-exported here.
pub use crate::graph::decl_tokens::common::get_metadata_table;
/// Trait-kind indices (defined in `graph::decl_tokens`);
/// re-exported here for the existing paths.
pub use crate::graph::decl_tokens::{
    METADATA_CTOR_DEFINITION, METADATA_DEFINITION, TRAIT_CLASS_INITIALIZER,
    TRAIT_INSTANCE_INITIALIZER, TRAIT_SCRIPT_INITIALIZER, TRAIT_UNKNOWN,
};
pub use class_trait::{TraitKindFilter, embed_lines_by_class, swf_metadata_line_by_class};
pub use dependencies::{trait_get_dependencies, trait_package, traits_get_dependencies};
pub use method_infos::{global_trait_id, trait_get_method_infos, traits_get_method_infos};
pub use namespaces::GeneratedNamespaces;
pub use script_pack::{ScriptPack, script_packs};
pub use traps::{trait_remove_traps, traits_remove_traps};
pub use value_kind::{is_namespace_value_kind, value_kind_as_string};
pub use write_imports::{BUILTIN_CLASSES, ImportBlock};
