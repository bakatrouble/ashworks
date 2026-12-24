// SPDX-License-Identifier: LGPL-3.0-or-later
//! Trait-conversion behavior hooks (Java `TraitConvert`
//! engines in `flash::abc::types::traits::trait_convert`):
//! the import-block builder, script packing, class-method
//! prefetch and method-body conversion driver, defined as
//! a trait in graph and implemented on the dialect side.
//! Installed through `ConvertData` / `SharedContext`
//! (`trait_convert_hooks` fields); the input/output
//! bundles below are the data those hooks exchange.

use std::collections::HashSet;
use std::fmt::Debug;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, MethodBody, Trait};

use crate::abc_indexing::AbcIndexing;
use crate::avm2_code::Avm2Code;
use crate::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use crate::convert_data::ConvertData;
use crate::deobfuscation_level::DeobfuscationLevel;
use crate::namespaces::GeneratedNamespaces;
use ffdec_swf::dotted_chain::DottedChain;
use ffdec_swf::helpers::file_name::make_file_name;
use ffdec_swf::identifiers::print::print_identifier;
use ffdec_swf::swf::Swf;

/// Dialect-side trait-conversion hooks (see module doc).
pub trait TraitConvertHooks: Debug {
    /// Import/use block for a trait set (Java
    /// `Trait.writeImports`).
    fn build_imports(
        &self,
        inputs: &BuildImportsInputs<'_>,
        outputs: &mut BuildImportsOutputs<'_>,
    ) -> ImportBlock;

    /// Class method-body prefetch (Java
    /// `TraitClass` pre-pass).
    fn prefetch_class_methods(
        &self,
        inputs: &PrefetchClassMethodsInputs<'_>,
        outputs: &mut PrefetchClassMethodsOutputs<'_>,
    );

    /// Method-body conversion driver (Java
    /// `MethodBody.convertMethodBody`): returns the
    /// converted body, decoded code and warnings.
    fn convert_method(
        &self,
        inputs: &ConvertMethodBodyInputs<'_>,
    ) -> (MethodBody, Avm2Code, Vec<String>);

    /// Graph-target translation entry (Java
    /// `AVM2Code.toGraphTargetItems`): converts the
    /// decoded code to the structured IR body.
    fn to_graph_items(
        &self,
        code: &mut Avm2Code,
        inputs: &ToGraphTargetItemsInputs,
        outputs: &mut ToGraphTargetItemsOutputs,
    ) -> crate::ir::Body;
}

/// Import/use directive block selected by `write_imports`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportBlock {
    /// Sorted qualified import names (`ns.*` or `ns.Name`).
    pub import_names: Vec<String>,
    /// `use namespace` aliases.
    pub use_names: Vec<String>,
    /// `use` pragma body (after `use `), if any.
    pub pragma: Option<String>,
    /// Whether any import line exists.
    pub has_import: bool,
    /// Whether any use line exists.
    pub has_use: bool,
}

/// Read-only inputs of [`super::build_imports`].
pub struct BuildImportsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub traits: &'a [Trait],
    pub method_index: i32,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub ignore_package: Option<&'a DottedChain>,
}

/// Mutable outputs of [`super::build_imports`].
pub struct BuildImportsOutputs<'a> {
    pub fully_qualified_names: &'a mut Vec<DottedChain>,
    pub generated: &'a mut GeneratedNamespaces,
}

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

/// Read-only inputs of [`prefetch_class_methods`].
pub struct PrefetchClassMethodsInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub class: &'a ash_abc_core::structured::Class,
    pub instance: &'a ash_abc_core::structured::Instance,
    pub is_interface: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub swf_version: i32,
    pub fully_qualified_names: &'a [DottedChain],
}

/// Mutable outputs of [`prefetch_class_methods`].
pub struct PrefetchClassMethodsOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
}

/// Arguments for [`convert_method_body`].
pub struct ConvertMethodBodyInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub body: &'a MethodBody,
    pub path: &'a str,
    pub level: Option<DeobfuscationLevel>,
    pub script_index: i32,
    pub class_index: i32,
    pub is_static: bool,
    pub trait_: Option<&'a Trait>,
}
