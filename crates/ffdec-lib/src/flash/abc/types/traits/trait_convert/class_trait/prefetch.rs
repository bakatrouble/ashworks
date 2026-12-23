// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel class method-body prefetch split from `class_body`
//! (layout limit).

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::script_pack::method_prefetch::prefetch_method_bodies;
use crate::graph::dotted_chain::DottedChain;

/// Read-only inputs of [`prefetch_class_methods`].
pub(crate) struct PrefetchClassMethodsInputs<'a> {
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
pub(crate) struct PrefetchClassMethodsOutputs<'a> {
    pub convert_data: &'a mut ConvertData,
}

/// Collects the class's method trait bodies and pre-renders them
/// on the batch pool during the pre-pass.
pub(crate) fn prefetch_class_methods(
    inputs: &PrefetchClassMethodsInputs<'_>,
    outputs: &mut PrefetchClassMethodsOutputs<'_>,
) {
    let abc = inputs.abc;
    let class = inputs.class;
    let instance = inputs.instance;
    let is_interface = inputs.is_interface;
    let script_index = inputs.script_index;
    let class_index = inputs.class_index;
    let swf_version = inputs.swf_version;
    let fully_qualified_names = inputs.fully_qualified_names;
    let convert_data = &mut *outputs.convert_data;
    if !convert_data.prepass || is_interface {
        return;
    }
    let mut method_traits: Vec<(ash_abc_core::structured::Trait, bool)> = Vec::new();
    for trait_ in &class.traits {
        if matches!(trait_.tag(), 1..=3 | 5) {
            method_traits.push((trait_.clone(), true));
        }
    }
    for trait_ in &instance.traits {
        if matches!(trait_.tag(), 1..=3 | 5) {
            method_traits.push((trait_.clone(), false));
        }
    }
    prefetch_method_bodies(
        abc,
        convert_data,
        script_index,
        class_index,
        swf_version,
        fully_qualified_names,
        &method_traits,
    );
}
