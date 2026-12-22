// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel class method-body prefetch split from `class_body`
//! (layout limit).

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::script_pack::method_prefetch::prefetch_method_bodies;
use crate::graph::dotted_chain::DottedChain;

/// Arguments for [`prefetch_class_methods`].
pub(crate) struct PrefetchClassMethodsArgs<'a1, 'a2, 'a3, 'a4, 'a5> {
    pub abc: &'a1 Rc<Abc>,
    pub convert_data: &'a2 mut ConvertData,
    pub class: &'a3 ash_abc_core::structured::Class,
    pub instance: &'a4 ash_abc_core::structured::Instance,
    pub is_interface: bool,
    pub script_index: i32,
    pub class_index: i32,
    pub swf_version: i32,
    pub fully_qualified_names: &'a5 [DottedChain],
}

/// Collects the class's method trait bodies and pre-renders them
/// on the batch pool during the pre-pass.
pub(crate) fn prefetch_class_methods(args: PrefetchClassMethodsArgs<'_, '_, '_, '_, '_>) {
    let PrefetchClassMethodsArgs {
        abc,
        convert_data,
        class,
        instance,
        is_interface,
        script_index,
        class_index,
        swf_version,
        fully_qualified_names,
    } = args;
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
