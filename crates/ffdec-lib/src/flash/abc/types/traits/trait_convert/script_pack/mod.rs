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
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::exporters::exported_file::make_file_name;
use crate::flash::swf::Swf;
use crate::graph::dotted_chain::DottedChain;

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

/// One script pack (Java `ScriptPack` core
/// fields; `ClassPath` collapsed).
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptPack {
    /// Package chain text (Java
    /// `ClassPath.package`).
    pub package_name: String,
    /// Script/object name (Java
    /// `ClassPath.scriptName`).
    pub script_name: String,
    /// Namespace suffix (Java
    /// `ClassPath.namespaceSuffix`).
    pub namespace_suffix: String,
    /// Owning ABC.
    pub abc: Rc<Abc>,
    /// Script index.
    pub script_index: i32,
    /// Trait indices in the script (Java
    /// `traitIndices`).
    pub trait_indices: Vec<usize>,
    /// Single public trait pack (Java
    /// `isSimple`).
    pub is_simple: bool,
}

impl ScriptPack {
    /// Class-path chain (Java `ClassPath` =
    /// `packageStr.add(className, namespaceSuffix)`).
    #[must_use]
    pub fn class_path_chain(&self) -> DottedChain {
        DottedChain::parse_no_suffix(Some(&self.package_name)).add(
            false,
            &self.script_name,
            &self.namespace_suffix,
        )
    }

    /// Raw class path (Java
    /// `ScriptPack.getClassPath().toRawString()`,
    /// ClassPath.java:82-84).
    #[must_use]
    pub fn class_path_raw(&self) -> String {
        self.class_path_chain().to_raw_string()
    }

    /// Printable class path (Java
    /// `ClassPath.toString()` = `toPrintableString`,
    /// ClassPath.java:73-75).
    #[must_use]
    pub fn class_path_printable(&self, used: &mut HashSet<String>, swf: Option<&Swf>) -> String {
        self.class_path_chain().to_printable_string(used, swf, true)
    }

    /// Method ids of the pack (Java
    /// `ScriptPack.getMethodInfos`, ScriptPack.java:1100-1109):
    /// the script initializer first, then each pack
    /// trait with `TRAIT_UNKNOWN` at class index -1.
    pub fn get_method_infos(&self, method_infos: &mut Vec<MethodId>) {
        let Some(script) = self
            .abc
            .scripts
            .get(usize::try_from(self.script_index).unwrap_or(usize::MAX))
        else {
            return;
        };
        method_infos.push(MethodId::new(
            TRAIT_SCRIPT_INITIALIZER,
            -1,
            i32::try_from(script.init_method).unwrap_or(i32::MAX),
        ));
        for trait_index in &self.trait_indices {
            let Some(trait_) = script.traits.get(*trait_index) else {
                continue;
            };
            super::method_infos::trait_get_method_infos(
                &self.abc,
                trait_,
                TRAIT_UNKNOWN,
                -1,
                method_infos,
            );
        }
    }

    /// Export file name relative to the export
    /// directory (Java `ScriptPack.getExportFile`,
    /// ScriptPack.java:226-237: package file path +
    /// sanitized script name + extension). Documented
    /// deviation: Java re-derives package/script name
    /// from the pack traits (`getPathPackage` /
    /// `getPathScriptName`); the port stores the same
    /// values on the pack at construction.
    #[must_use]
    pub fn export_file_name(&self, extension: &str, swf: Option<&Swf>) -> String {
        let package_path = DottedChain::parse_no_suffix(Some(&self.package_name)).to_file_path(swf);
        // Java `getExportFile` (ScriptPack.java:226-232)
        // sanitizes `getPathScriptName()`, which is
        // `Multiname.getName` with deobfuscation
        // printing on (ScriptPack.java:206-220): the
        // stored name is raw here, so print it
        // (`§...§` for invalid names) before
        // `makeFileName` percent-escapes file-invalid
        // characters (Helper.java:1004-1038).
        let mut used: HashSet<String> = HashSet::new();
        let printed_name = print_identifier(swf, &mut used, true, &self.script_name, &[]);
        let file_name = format!("{}{extension}", make_file_name(&printed_name));
        if package_path.is_empty() {
            file_name
        } else {
            format!("{package_path}/{file_name}")
        }
    }
}

pub(crate) fn simple_kind(pool: &Avm2ConstantPool, trait_: &Trait) -> i32 {
    pool.multiname_simple_namespace_kind(i32::try_from(trait_.name).unwrap_or(0))
}

pub(crate) fn is_package_kind(kind: i32) -> bool {
    kind == KIND_PACKAGE || kind == KIND_PACKAGE_INTERNAL
}

pub(crate) fn find_body_rc(
    abc: &Rc<Abc>,
    method_index: u32,
) -> Option<Rc<ash_abc_core::structured::MethodBody>> {
    abc.bodies
        .iter()
        .find(|body| body.method == method_index)
        .map(|body| Rc::new(body.clone()))
}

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
