// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dialect-side `TraitConvertHooks` implementation: the
//! trait-conversion engines (`write_imports`,
//! `class_trait` prefetch) and the method-body conversion
//! driver, installed into `ConvertData` / `SharedContext`
//! at the flash conversion entries.

use std::rc::Rc;

use ash_abc_core::structured::MethodBody;

use crate::flash::abc::avm2::avm2_code::Avm2CodeToGraphExt;
use crate::flash::abc::types::method_body::convert_method_body;
use crate::graph::avm2_code::Avm2Code;
use crate::graph::avm2_code::to_graph_target_items_inputs::{
    ToGraphTargetItemsInputs, ToGraphTargetItemsOutputs,
};
use crate::graph::convert_data::ConvertData;
use crate::graph::model::local_data::SharedContext;
use crate::graph::trait_convert_hooks::{
    BuildImportsInputs, BuildImportsOutputs, ConvertMethodBodyInputs, ImportBlock,
    PrefetchClassMethodsInputs, PrefetchClassMethodsOutputs, TraitConvertHooks,
};

use super::class_trait::prefetch::prefetch_class_methods;
use super::write_imports::build_imports;

/// Flash-side trait-conversion hooks (stateless).
#[derive(Debug)]
pub struct FlashTraitConvertHooks;

impl TraitConvertHooks for FlashTraitConvertHooks {
    fn build_imports(
        &self,
        inputs: &BuildImportsInputs<'_>,
        outputs: &mut BuildImportsOutputs<'_>,
    ) -> ImportBlock {
        build_imports(inputs, outputs)
    }

    fn prefetch_class_methods(
        &self,
        inputs: &PrefetchClassMethodsInputs<'_>,
        outputs: &mut PrefetchClassMethodsOutputs<'_>,
    ) {
        prefetch_class_methods(inputs, outputs);
    }

    fn convert_method(
        &self,
        inputs: &ConvertMethodBodyInputs<'_>,
    ) -> (MethodBody, Avm2Code, Vec<String>) {
        convert_method_body(inputs)
    }

    fn to_graph_items(
        &self,
        code: &mut Avm2Code,
        inputs: &ToGraphTargetItemsInputs,
        outputs: &mut ToGraphTargetItemsOutputs,
    ) -> crate::ir::Body {
        code.to_graph_target_items(inputs, outputs)
    }
}

/// Installs the flash trait-conversion hooks on a fresh
/// conversion context (driver entries).
pub fn install_convert_hooks(convert_data: &mut ConvertData) {
    convert_data.trait_convert_hooks = Some(Rc::new(FlashTraitConvertHooks));
}

/// Installs the flash trait-conversion hooks on a shared
/// print context (driver `LocalDataParts::create` sites).
pub fn install_shared_hooks(shared: &mut SharedContext) {
    shared.trait_convert_hooks = Some(Rc::new(FlashTraitConvertHooks));
}
