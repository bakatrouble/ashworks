// SPDX-License-Identifier: LGPL-3.0-or-later
//! Parallel class method-body prefetch split from `class_body`
//! (layout limit).

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::types::convert_data::ConvertData;
use crate::flash::abc::types::traits::trait_convert::script_pack::method_prefetch::prefetch_method_bodies;
use crate::graph::dotted_chain::DottedChain;

/// Collects the class's method trait bodies and pre-renders them
/// on the batch pool during the pre-pass.
#[expect(
    clippy::too_many_arguments,
    reason = "class conversion arity mirrors the upstream signature"
)]
pub(crate) fn prefetch_class_methods(
    abc: &Rc<Abc>,
    convert_data: &mut ConvertData,
    class: &ash_abc_core::structured::Class,
    instance: &ash_abc_core::structured::Instance,
    is_interface: bool,
    script_index: i32,
    class_index: i32,
    swf_version: i32,
    fully_qualified_names: &[DottedChain],
) {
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
