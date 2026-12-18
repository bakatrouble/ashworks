// SPDX-License-Identifier: LGPL-3.0-or-later
//! Constructor printing split from `class_body` (layout gate).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::method_asm::write_param_str;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

use super::plain_name;

/// Constructor printing (Java instance
/// initializer block of `TraitClass.toString`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java block arity mirrors the upstream signature"
)]
pub(super) fn write_constructor(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &abc::structured::Instance,
    iinit: Option<&(usize, Rc<abc::structured::MethodBody>)>,
    iinit_items: Option<&Vec<Box<dyn crate::graph::graph_target_item::GraphTargetItem>>>,
    iinit_names: Option<&std::collections::HashMap<i32, String>>,
    swf_version: i32,
    script_index: i32,
    class_index: i32,
    fully_qualified_names: &[DottedChain],
    first: &mut bool,
    heuristic_local_names: bool,
    deobfuscation_mode: i32,
) {
    if !*first {
        writer.new_line();
    }
    *first = false;
    writer.append("public function ");
    let ctor_name = plain_name(
        pool,
        &Trait {
            name: instance.name,
            kind: 0,
            slot_or_disp: 0,
            type_or_target: 0,
            value: 0,
            value_kind: 0,
            metadata: None,
        },
        true,
    );
    writer.append(&ctor_name);
    writer.append("(");
    if let Some(method) = abc
        .methods
        .get(usize::try_from(instance.init_method).unwrap_or(usize::MAX))
    {
        let body_ref = iinit.map(|(_, body)| body.as_ref());
        write_param_str(writer, pool, abc, method, body_ref, fully_qualified_names);
    }
    writer.append(")");
    writer.start_block();
    if let (Some((_, body_rc)), Some(items)) = (iinit, iinit_items) {
        crate::flash::abc::types::method_body::write_method_body_items_full_with_names(
            writer,
            abc,
            body_rc,
            items,
            swf_version,
            script_index,
            class_index,
            vec![body_rc.clone()],
            fully_qualified_names,
            &HashSet::new(),
            &HashSet::new(),
            heuristic_local_names,
            deobfuscation_mode,
            iinit_names.cloned().unwrap_or_default(),
        );
    }
    writer.end_block();
    writer.new_line();
}
