// SPDX-License-Identifier: LGPL-3.0-or-later
//! `TraitClass.toString` core (split of
//! `class_trait` for the layout gate; see
//! `super` module doc).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_code::method_asm::write_param_str;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::method_body::convert_method_body_items;
use crate::flash::helpers::graph_text_writer::{
    GraphTextWriter, TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;

use super::{TraitKindFilter, find_body_rc, plain_name, traits_to_string, write_class_header};

/// Class trait AS conversion (Java
/// `TraitClass.toString` core).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "Java toString arity mirrors the upstream signature; the Java method ports section-by-section"
)]
pub fn class_trait_to_string(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
) {
    let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_pos) else {
        return;
    };
    let instance = instance.clone();
    let Some(class) = abc.classes.get(class_pos) else {
        return;
    };
    let class = class.clone();
    let class_index = i32::try_from(class_pos).unwrap_or(i32::MAX);
    let is_interface = instance.flags & 0x04 != 0;
    let pool = Avm2ConstantPool::new(abc.clone());
    let raw_class_name = pool
        .multiname_get_name_with_namespace(
            i32::try_from(instance.name).unwrap_or(0),
            &HashSet::new(),
            false,
        )
        .to_raw_string();
    // Synthesized [SWF(...)] document-class line
    // (Java TraitClass.java:220 + :711-744; precomputed
    // into ConvertData by the exporter, see
    // convert_data.rs). Prints before trait metadata,
    // as upstream.
    if let Some(line) = convert_data.swf_metadata_lines.get(&raw_class_name) {
        writer.append(line);
        writer.new_line();
    }
    super::super::write_meta_data(writer, abc, &pool, trait_);
    // Synthesized [Embed] lines by raw class name
    // (Java InstanceInfo.java:175-176, TraitClass.java:257
    // via getClassHeaderStr; precomputed into
    // ConvertData by the exporter, see convert_data.rs).
    let embed_lines: Vec<String> = convert_data
        .embed_lines
        .get(&raw_class_name)
        .cloned()
        .unwrap_or_default();
    write_class_header(
        writer,
        abc,
        &pool,
        &instance,
        fully_qualified_names,
        &embed_lines,
    );
    writer.start_block();

    // Pre-convert initializers (assigned-value
    // collection; see module doc).
    let cinit = find_body_rc(abc, class.init_method);
    let cinit_items = cinit.as_ref().map(|(_, body_rc)| {
        let mut seen: HashSet<i32> = HashSet::new();
        convert_method_body_items(
            abc,
            abc_index,
            body_rc,
            swf_version,
            script_index,
            class_index,
            convert_data,
            vec![body_rc.clone()],
            "",
            fully_qualified_names,
            true,
            TRAIT_CLASS_INITIALIZER,
            Some(Vec::new()),
            &mut seen,
            &HashSet::new(),
        )
    });
    let class_initializer_is_empty = cinit_items
        .as_ref()
        .is_none_or(|items| items.iter().all(|item| item.is_empty()));
    let iinit = find_body_rc(abc, instance.init_method);
    let iinit_items = if is_interface {
        None
    } else {
        iinit.as_ref().map(|(_, body_rc)| {
            let mut seen: HashSet<i32> = HashSet::new();
            convert_method_body_items(
                abc,
                abc_index,
                body_rc,
                swf_version,
                script_index,
                class_index,
                convert_data,
                vec![body_rc.clone()],
                "",
                fully_qualified_names,
                false,
                TRAIT_INSTANCE_INITIALIZER,
                Some(Vec::new()),
                &mut seen,
                &HashSet::new(),
            )
        })
    };

    let mut first = true;
    writer.new_line();
    // Static variables & constants.
    traits_to_string(
        writer,
        &class.traits,
        &[TraitKindFilter::SlotConst],
        abc,
        abc_index,
        convert_data,
        swf_version,
        true,
        class_index,
        script_index,
        is_interface,
        &mut first,
        &[],
        fully_qualified_names,
    );
    // Static initializer body.
    if let (Some((_, body_rc)), Some(items)) = (&cinit, &cinit_items)
        && !class_initializer_is_empty
    {
        if !first {
            writer.new_line();
        }
        first = false;
        crate::flash::abc::types::method_body::write_method_body_items_full(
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
            convert_data.heuristic_local_names,
            convert_data.deobfuscation_mode,
        );
    }

    // Instance variables.
    let ignored_vars = ignored_instance_variable_names(convert_data, &pool, &instance.traits);
    traits_to_string(
        writer,
        &instance.traits,
        &[TraitKindFilter::SlotConst],
        abc,
        abc_index,
        convert_data,
        swf_version,
        false,
        class_index,
        script_index,
        is_interface,
        &mut first,
        &ignored_vars,
        fully_qualified_names,
    );

    // Instance initializer (constructor).
    if !is_interface {
        write_constructor(
            writer,
            abc,
            &pool,
            &instance,
            iinit.as_ref(),
            iinit_items.as_ref(),
            swf_version,
            script_index,
            class_index,
            fully_qualified_names,
            &mut first,
            convert_data.heuristic_local_names,
            convert_data.deobfuscation_mode,
        );
    }

    // Static methods.
    traits_to_string(
        writer,
        &class.traits,
        &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        abc,
        abc_index,
        convert_data,
        swf_version,
        true,
        class_index,
        script_index,
        is_interface,
        &mut first,
        &[],
        fully_qualified_names,
    );

    // Instance methods.
    let mut ignored_instance_names: Vec<String> = Vec::new();
    for trait_ in &instance.traits {
        let ignored = convert_data
            .ignored_instance_traits
            .contains(&TraitKey::of(trait_))
            || ((1..=3).contains(&trait_.tag())
                && convert_data
                    .ignored_instance_methods
                    .contains(&trait_.method_info()));
        if ignored {
            ignored_instance_names.push(plain_name(&pool, trait_, false));
        }
    }
    if convert_data.ignore_accessibility {
        for trait_ in &instance.traits {
            let trait_name = plain_name(&pool, trait_, false);
            if trait_name.starts_with("__setAcc_") || trait_name.starts_with("__setTab_") {
                ignored_instance_names.push(trait_name);
            }
        }
    }
    traits_to_string(
        writer,
        &instance.traits,
        &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        abc,
        abc_index,
        convert_data,
        swf_version,
        false,
        class_index,
        script_index,
        is_interface,
        &mut first,
        &ignored_instance_names,
        fully_qualified_names,
    );

    if first {
        writer.new_line();
    }
    writer.end_block();
    writer.new_line();
}

/// Ignored instance variable names (Java
/// `ignoredInstanceVariableNames` build).
fn ignored_instance_variable_names(
    convert_data: &ConvertData,
    pool: &Avm2ConstantPool,
    traits: &[Trait],
) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if convert_data.ignore_accessibility {
        for name in [
            "__setAccDict",
            "__setTabDict",
            "__lastFrameAcc",
            "__lastFrameTab",
        ] {
            names.push(String::from(name));
        }
    }
    for trait_ in traits {
        if convert_data
            .ignored_instance_traits
            .contains(&TraitKey::of(trait_))
        {
            names.push(plain_name(pool, trait_, false));
        }
    }
    names
}

/// Constructor printing (Java instance
/// initializer block of `TraitClass.toString`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java block arity mirrors the upstream signature"
)]
fn write_constructor(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    instance: &abc::structured::Instance,
    iinit: Option<&(usize, Rc<abc::structured::MethodBody>)>,
    iinit_items: Option<&Vec<Box<dyn crate::graph::graph_target_item::GraphTargetItem>>>,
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
        crate::flash::abc::types::method_body::write_method_body_items_full(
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
        );
    }
    writer.end_block();
    writer.new_line();
}
