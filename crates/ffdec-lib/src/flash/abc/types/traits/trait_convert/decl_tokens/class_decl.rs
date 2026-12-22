// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class/interface trait declaration statement conversion
//! (split from `decl_tokens::class` for the layout limit;
//! Java `TraitClass.toString`).

use crate::flash::abc::types::traits::trait_convert::class_trait::prefetch::PrefetchClassMethodsArgs;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::TraitsStmtsArgs;
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class_setup::CachedInitializersArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::class_trait::TraitKindFilter;
use crate::graph::dotted_chain::DottedChain;
use crate::ir::Stmt;

use super::super::namespaces::GeneratedNamespaces;
use super::class::{plain_name, traits_stmts};
use super::class_setup::{
    cached_initializers, class_header_parts, constructor_stmt, ignored_instance_variable_names,
    initializer_body,
};
use super::common::metadata_entries;
use crate::flash::abc::types::traits::trait_convert::class_trait::prefetch::prefetch_class_methods;

/// Arguments for [`class_trait_stmt`].
pub struct ClassTraitStmtArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6> {
    pub abc: &'a1 Rc<Abc>,
    pub abc_index: &'a2 AbcIndexing,
    pub trait_: &'a3 Trait,
    pub convert_data: &'a4 mut ConvertData,
    pub swf_version: i32,
    pub script_index: i32,
    pub fully_qualified_names: &'a5 [DottedChain],
    pub generated: &'a6 mut GeneratedNamespaces,
}

/// Class/interface trait declaration statement.
#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
#[must_use]
pub fn class_trait_stmt(args: ClassTraitStmtArgs<'_, '_, '_, '_, '_, '_>) -> Stmt {
    let ClassTraitStmtArgs {
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        script_index,
        fully_qualified_names,
        generated,
    } = args;
    let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
    let Some(instance) = abc.instances.get(class_pos) else {
        return Stmt::Empty;
    };
    let instance = instance.clone();
    let Some(class) = abc.classes.get(class_pos) else {
        return Stmt::Empty;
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
    prefetch_class_methods(PrefetchClassMethodsArgs {
        abc,
        convert_data,
        class: &class,
        instance: &instance,
        is_interface,
        script_index,
        class_index,
        swf_version,
        fully_qualified_names,
    });
    let (cinit_rc, cinit_cached, class_initializer_is_empty, iinit_rc, iinit_cached) =
        cached_initializers(CachedInitializersArgs {
            abc,
            abc_index,
            class: &class,
            instance: &instance,
            is_interface,
            script_index,
            class_index,
            swf_version,
            fully_qualified_names,
            convert_data,
        });
    let mut members: Vec<Stmt> = Vec::new();
    members.extend(traits_stmts(TraitsStmtsArgs {
        traits: &class.traits,
        filter: &[TraitKindFilter::SlotConst],
        abc,
        abc_index,
        convert_data,
        swf_version,
        is_static: true,
        class_index,
        script_index,
        inside_interface: is_interface,
        ignored_trait_names: &[],
        fully_qualified_names,
        generated,
    }));
    if !convert_data.prepass
        && let (Some(body_rc), Some(cached)) = (&cinit_rc, &cinit_cached)
        && !class_initializer_is_empty
    {
        // The cinit cache carries the empty used/seen sets
        // `cached_initializers` converted with, matching
        // the token form's print context for this body.
        let body = initializer_body(abc, body_rc, cached, fully_qualified_names);
        members.push(Stmt::As3InlineBody(Box::new(body)));
    }
    let ignored_vars =
        ignored_instance_variable_names(abc, &instance, convert_data, &pool, &instance.traits);
    members.extend(traits_stmts(TraitsStmtsArgs {
        traits: &instance.traits,
        filter: &[TraitKindFilter::SlotConst],
        abc,
        abc_index,
        convert_data,
        swf_version,
        is_static: false,
        class_index,
        script_index,
        inside_interface: is_interface,
        ignored_trait_names: &ignored_vars,
        fully_qualified_names,
        generated,
    }));
    if !is_interface && !convert_data.prepass {
        members.push(constructor_stmt(
            abc,
            &pool,
            &instance,
            iinit_rc.as_ref(),
            iinit_cached.as_ref(),
            convert_data,
            fully_qualified_names,
        ));
    }
    members.extend(traits_stmts(TraitsStmtsArgs {
        traits: &class.traits,
        filter: &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        abc,
        abc_index,
        convert_data,
        swf_version,
        is_static: true,
        class_index,
        script_index,
        inside_interface: is_interface,
        ignored_trait_names: &[],
        fully_qualified_names,
        generated,
    }));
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
    members.extend(traits_stmts(TraitsStmtsArgs {
        traits: &instance.traits,
        filter: &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        abc,
        abc_index,
        convert_data,
        swf_version,
        is_static: false,
        class_index,
        script_index,
        inside_interface: is_interface,
        ignored_trait_names: &ignored_instance_names,
        fully_qualified_names,
        generated,
    }));
    let (modifiers, name, extends, interfaces) =
        class_header_parts(&pool, &instance, is_interface, fully_qualified_names);
    let metadata = metadata_entries(abc, &pool, trait_);
    let mut prefix_lines: Vec<Rc<str>> = Vec::new();
    if let Some(line) = convert_data.swf_metadata_lines.get(&raw_class_name) {
        prefix_lines.push(Rc::from(line.as_str()));
    }
    if let Some(lines) = convert_data.embed_lines.get(&raw_class_name) {
        prefix_lines.extend(lines.iter().map(|line| Rc::from(line.as_str())));
    }
    if is_interface {
        Stmt::As3Interface {
            modifiers: Rc::from(modifiers.as_str()),
            name: Rc::from(name.as_str()),
            supers: interfaces
                .into_iter()
                .map(|s| Rc::from(s.as_str()))
                .collect(),
            members,
            metadata,
            prefix_lines,
        }
    } else {
        Stmt::As3Class {
            modifiers: Rc::from(modifiers.as_str()),
            name: Rc::from(name.as_str()),
            extends: extends.as_ref().map(|s| Rc::from(s.as_str())),
            interfaces: interfaces
                .into_iter()
                .map(|s| Rc::from(s.as_str()))
                .collect(),
            members,
            metadata,
            prefix_lines,
        }
    }
}
