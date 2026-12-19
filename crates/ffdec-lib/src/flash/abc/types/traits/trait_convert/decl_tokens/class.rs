// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class/interface declaration tokens (Java `TraitClass.toString`).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};
use genco_as3::Tokens;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::class_trait::TraitKindFilter;
use crate::graph::dotted_chain::DottedChain;

use super::super::namespaces::GeneratedNamespaces;
use super::class_setup::{
    cached_initializers, constructor_tokens, ignored_instance_variable_names, prefix_lines,
};
use super::common::wrap_metadata;
use super::method::{function_trait_tokens, method_trait_tokens};
use super::slotconst::slot_const_tokens;

fn kind_matches(filter: &[TraitKindFilter], trait_: &Trait) -> bool {
    if filter.is_empty() {
        return true;
    }
    filter.iter().any(|kind| match kind {
        TraitKindFilter::SlotConst => trait_.tag() == 0 || trait_.tag() == 6,
        TraitKindFilter::MethodGetterSetter => (1..=3).contains(&trait_.tag()),
        TraitKindFilter::Function => trait_.tag() == 5,
        TraitKindFilter::Class => trait_.tag() == 4,
    })
}

fn plain_name(pool: &Avm2ConstantPool, trait_: &Trait) -> String {
    pool.multiname_get_name(
        i32::try_from(trait_.name).unwrap_or(0),
        &HashSet::new(),
        &[],
        false,
        true,
    )
}

/// Per-trait declaration token dispatch.
#[allow(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
#[must_use]
pub fn trait_decl_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    match trait_.tag() {
        0 | 6 => slot_const_tokens(
            abc,
            abc_index,
            trait_,
            convert_data.assigned_value(&TraitKey::of(trait_)),
            swf_version,
            is_static,
            class_index,
            script_index,
            inside_interface,
            fully_qualified_names,
            generated,
        ),
        1..=3 => method_trait_tokens(
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            is_static,
            class_index,
            script_index,
            inside_interface,
            fully_qualified_names,
            generated,
        ),
        5 => function_trait_tokens(
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            is_static,
            class_index,
            script_index,
            inside_interface,
            fully_qualified_names,
            generated,
        ),
        4 => class_trait_tokens(
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            script_index,
            fully_qualified_names,
            generated,
        ),
        _ => Tokens::new(),
    }
}

/// Filtered trait list tokens (Java `Traits.toString`).
#[allow(
    clippy::too_many_arguments,
    reason = "Java toString arity mirrors the upstream signature"
)]
pub fn traits_tokens(
    traits: &[Trait],
    filter: &[TraitKindFilter],
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    convert_data: &mut ConvertData,
    swf_version: i32,
    is_static: bool,
    class_index: i32,
    script_index: i32,
    inside_interface: bool,
    first: &mut bool,
    ignored_trait_names: &[String],
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let pool = Avm2ConstantPool::new(abc.clone());
    let mut out = Tokens::new();
    for trait_ in traits {
        if !kind_matches(filter, trait_) {
            continue;
        }
        if ignored_trait_names.contains(&plain_name(&pool, trait_)) {
            continue;
        }
        let is_slot_const = trait_.tag() == 0 || trait_.tag() == 6;
        if is_slot_const && is_static && convert_data.has_assigned_value(&TraitKey::of(trait_)) {
            continue;
        }
        if !*first {
            out.push();
        }
        *first = false;
        out.append(trait_decl_tokens(
            abc,
            abc_index,
            trait_,
            convert_data,
            swf_version,
            is_static,
            class_index,
            script_index,
            inside_interface,
            fully_qualified_names,
            generated,
        ));
    }
    out
}

/// Class/interface trait declaration tokens.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java toString arity mirrors the upstream signature; the Java method ports section-by-section"
)]
#[must_use]
pub fn class_trait_tokens(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
    generated: &mut GeneratedNamespaces,
) -> Tokens {
    let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_pos) else {
        return Tokens::new();
    };
    let instance = instance.clone();
    let Some(class) = abc.classes.get(class_pos) else {
        return Tokens::new();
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
    crate::flash::abc::types::traits::trait_convert::class_trait::prefetch::prefetch_class_methods(
        abc,
        convert_data,
        &class,
        &instance,
        is_interface,
        script_index,
        class_index,
        swf_version,
        fully_qualified_names,
    );
    let (cinit_rc, cinit_cached, class_initializer_is_empty, iinit_rc, iinit_cached) =
        cached_initializers(
            abc,
            abc_index,
            &class,
            &instance,
            is_interface,
            script_index,
            class_index,
            swf_version,
            fully_qualified_names,
            convert_data,
        );
    let mut first = true;
    let mut members = Tokens::new();
    members.append(traits_tokens(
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
        generated,
    ));
    if !convert_data.prepass
        && let (Some(body_rc), Some(cached)) = (&cinit_rc, &cinit_cached)
        && !class_initializer_is_empty
    {
        if !first {
            members.push();
        }
        first = false;
        members.append(
            crate::flash::abc::types::method_body::method_body_tokens_full_with_names(
                abc,
                body_rc,
                &cached.body,
                swf_version,
                script_index,
                class_index,
                vec![body_rc.clone()],
                fully_qualified_names,
                &HashSet::new(),
                &HashSet::new(),
                convert_data.heuristic_local_names,
                convert_data.deobfuscation_mode,
                cached.local_reg_names.clone(),
            ),
        );
    }
    let ignored_vars = ignored_instance_variable_names(convert_data, &pool, &instance.traits);
    members.append(traits_tokens(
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
        generated,
    ));
    if !is_interface && !convert_data.prepass {
        if !first {
            members.push();
        }
        first = false;
        members.append(constructor_tokens(
            abc,
            &pool,
            &instance,
            iinit_rc.as_ref(),
            iinit_cached.as_ref(),
            swf_version,
            script_index,
            class_index,
            fully_qualified_names,
            convert_data.heuristic_local_names,
            convert_data.deobfuscation_mode,
        ));
    }
    members.append(traits_tokens(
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
        generated,
    ));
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
            ignored_instance_names.push(plain_name(&pool, trait_));
        }
    }
    if convert_data.ignore_accessibility {
        for trait_ in &instance.traits {
            let trait_name = plain_name(&pool, trait_);
            if trait_name.starts_with("__setAcc_") || trait_name.starts_with("__setTab_") {
                ignored_instance_names.push(trait_name);
            }
        }
    }
    members.append(traits_tokens(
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
        generated,
    ));
    let mut decl = super::class_setup::class_header_decl(
        &pool,
        &instance,
        is_interface,
        fully_qualified_names,
        &members,
    );
    let embed_lines: Vec<String> = convert_data
        .embed_lines
        .get(&raw_class_name)
        .cloned()
        .unwrap_or_default();
    decl = prefix_lines(&embed_lines, decl);
    decl = wrap_metadata(abc, &pool, trait_, decl);
    if let Some(line) = convert_data.swf_metadata_lines.get(&raw_class_name) {
        decl = prefix_lines(std::slice::from_ref(line), decl);
    }
    decl
}
