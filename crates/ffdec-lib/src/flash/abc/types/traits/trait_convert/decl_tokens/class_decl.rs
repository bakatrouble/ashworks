// SPDX-License-Identifier: LGPL-3.0-or-later
//! Class/interface trait declaration statement conversion
//! (split from `decl_tokens::class` for the layout limit;
//! Java `TraitClass.toString`).

use crate::flash::abc::types::traits::trait_convert::class_trait::prefetch::{
    PrefetchClassMethodsInputs, PrefetchClassMethodsOutputs,
};
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class::{
    TraitsStmtsInputs, TraitsStmtsOutputs,
};
use crate::flash::abc::types::traits::trait_convert::decl_tokens::class_setup::{
    CachedInitializersInputs, CachedInitializersOutputs,
};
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
    InitializerCaches, cached_initializer_method, cached_initializers, class_header_parts,
    constructor_stmt, ignored_instance_variable_names,
};
use super::common::metadata_entries;
use crate::flash::abc::types::traits::trait_convert::class_trait::prefetch::prefetch_class_methods;

/// Arguments for [`class_trait_stmt`].
pub struct ClassTraitStmtInputs<'a> {
    pub abc: &'a Rc<Abc>,
    pub abc_index: &'a AbcIndexing,
    pub trait_: &'a Trait,
    pub convert_data: &'a mut ConvertData,
    pub swf_version: i32,
    pub script_index: i32,
    pub fully_qualified_names: &'a [DottedChain],
    pub generated: &'a mut GeneratedNamespaces,
}

/// Owned class/instance parts resolved by [`class_setup`].
struct ClassParts {
    instance: ash_abc_core::structured::Instance,
    class: ash_abc_core::structured::Class,
    class_index: i32,
    is_interface: bool,
    pool: Avm2ConstantPool,
    raw_class_name: String,
    caches: InitializerCaches,
}

/// Resolves the instance/class pair, prefetches methods,
/// and converts the initializer caches.
fn class_setup(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    trait_: &Trait,
    convert_data: &mut ConvertData,
    swf_version: i32,
    script_index: i32,
    fully_qualified_names: &[DottedChain],
) -> Option<ClassParts> {
    let class_pos = usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX);
    let instance = abc.instances.get(class_pos)?.clone();
    let class = abc.classes.get(class_pos)?.clone();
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
    prefetch_class_methods(
        &PrefetchClassMethodsInputs {
            abc,
            class: &class,
            instance: &instance,
            is_interface,
            script_index,
            class_index,
            swf_version,
            fully_qualified_names,
        },
        &mut PrefetchClassMethodsOutputs { convert_data },
    );
    let caches = cached_initializers(
        fully_qualified_names,
        &CachedInitializersInputs {
            abc,
            abc_index,
            class: &class,
            instance: &instance,
            is_interface,
            script_index,
            class_index,
            swf_version,
        },
        &mut CachedInitializersOutputs { convert_data },
    );
    Some(ClassParts {
        instance,
        class,
        class_index,
        is_interface,
        pool,
        raw_class_name,
        caches,
    })
}

/// Read-only shared state of the member phases.
struct ClassDeclInputs<'a> {
    abc: &'a Rc<Abc>,
    abc_index: &'a AbcIndexing,
    swf_version: i32,
    class_index: i32,
    script_index: i32,
    is_interface: bool,
    fully_qualified_names: &'a [DottedChain],
}

/// Mutable shared state of the member phases.
struct ClassDeclOutputs<'a> {
    convert_data: &'a mut ConvertData,
    generated: &'a mut GeneratedNamespaces,
}

/// One `traits_stmts` member group of the class body.
fn member_stmts(
    inputs: &ClassDeclInputs<'_>,
    outputs: &mut ClassDeclOutputs<'_>,
    traits: &[Trait],
    filter: &[TraitKindFilter],
    is_static: bool,
    ignored: &[String],
) -> Vec<Stmt> {
    traits_stmts(
        inputs.is_interface,
        ignored,
        inputs.fully_qualified_names,
        &TraitsStmtsInputs {
            traits,
            filter,
            abc: inputs.abc,
            abc_index: inputs.abc_index,
            swf_version: inputs.swf_version,
            is_static,
            class_index: inputs.class_index,
            script_index: inputs.script_index,
        },
        &mut TraitsStmtsOutputs {
            convert_data: outputs.convert_data,
            generated: outputs.generated,
        },
    )
}

/// Instance trait names ignored in the method group:
/// deobfuscator-ignored traits/methods plus the
/// accessibility accessors when the flag is set.
fn ignored_instance_names(
    convert_data: &ConvertData,
    pool: &Avm2ConstantPool,
    traits: &[Trait],
) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for trait_ in traits {
        let ignored = convert_data
            .ignored_instance_traits
            .contains(&TraitKey::of(trait_))
            || ((1..=3).contains(&trait_.tag())
                && convert_data
                    .ignored_instance_methods
                    .contains(&trait_.method_info()));
        if ignored {
            names.push(plain_name(pool, trait_));
        }
    }
    if convert_data.ignore_accessibility {
        for trait_ in traits {
            let trait_name = plain_name(pool, trait_);
            if trait_name.starts_with("__setAcc_") || trait_name.starts_with("__setTab_") {
                names.push(trait_name);
            }
        }
    }
    names
}

/// Header/metadata/prefix assembly of the final
/// class or interface statement.
fn build_class_stmt(
    inputs: &ClassDeclInputs<'_>,
    outputs: &ClassDeclOutputs<'_>,
    parts: &ClassParts,
    trait_: &Trait,
    members: Vec<Stmt>,
) -> Stmt {
    let (modifiers, name, extends, interfaces) = class_header_parts(
        &parts.pool,
        &parts.instance,
        parts.is_interface,
        inputs.fully_qualified_names,
    );
    let metadata = metadata_entries(inputs.abc, &parts.pool, trait_);
    let mut prefix_lines: Vec<Rc<str>> = Vec::new();
    if let Some(line) = outputs
        .convert_data
        .swf_metadata_lines
        .get(&parts.raw_class_name)
    {
        prefix_lines.push(Rc::from(line.as_str()));
    }
    if let Some(lines) = outputs.convert_data.embed_lines.get(&parts.raw_class_name) {
        prefix_lines.extend(lines.iter().map(|line| Rc::from(line.as_str())));
    }
    if parts.is_interface {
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

/// Class/interface trait declaration statement.
#[must_use]
pub fn class_trait_stmt(args: ClassTraitStmtInputs) -> Stmt {
    let ClassTraitStmtInputs {
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        script_index,
        fully_qualified_names,
        generated,
    } = args;
    let Some(parts) = class_setup(
        abc,
        abc_index,
        trait_,
        convert_data,
        swf_version,
        script_index,
        fully_qualified_names,
    ) else {
        return Stmt::Empty;
    };
    let inputs = ClassDeclInputs {
        abc,
        abc_index,
        swf_version,
        class_index: parts.class_index,
        script_index,
        is_interface: parts.is_interface,
        fully_qualified_names,
    };
    let mut outputs = ClassDeclOutputs {
        convert_data,
        generated,
    };
    let (cinit_rc, cinit_cached, cinit_empty, iinit_rc, iinit_cached) = &parts.caches;
    let mut members: Vec<Stmt> = Vec::new();
    members.extend(member_stmts(
        &inputs,
        &mut outputs,
        &parts.class.traits,
        &[TraitKindFilter::SlotConst],
        true,
        &[],
    ));
    if !outputs.convert_data.prepass
        && let (Some(body_rc), Some(cached)) = (cinit_rc, cinit_cached)
        && !*cinit_empty
    {
        // The cinit cache carries the empty used/seen sets
        // `cached_initializers` converted with, matching
        // the token form's print context for this body.
        let body = cached_initializer_method(abc, body_rc, cached, fully_qualified_names);
        members.push(Stmt::As3InlineBody(Box::new(body)));
    }
    let ignored_vars = ignored_instance_variable_names(
        abc,
        &parts.instance,
        outputs.convert_data,
        &parts.pool,
        &parts.instance.traits,
    );
    members.extend(member_stmts(
        &inputs,
        &mut outputs,
        &parts.instance.traits,
        &[TraitKindFilter::SlotConst],
        false,
        &ignored_vars,
    ));
    if !parts.is_interface && !outputs.convert_data.prepass {
        members.push(constructor_stmt(
            abc,
            &parts.pool,
            &parts.instance,
            iinit_rc.as_ref(),
            iinit_cached.as_ref(),
            outputs.convert_data,
            fully_qualified_names,
        ));
    }
    members.extend(member_stmts(
        &inputs,
        &mut outputs,
        &parts.class.traits,
        &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        true,
        &[],
    ));
    finish_class_stmt(&inputs, &mut outputs, &parts, trait_, members)
}

/// Instance method-group tail of [`class_trait_stmt`].
fn finish_class_stmt(
    inputs: &ClassDeclInputs<'_>,
    outputs: &mut ClassDeclOutputs<'_>,
    parts: &ClassParts,
    trait_: &Trait,
    mut members: Vec<Stmt>,
) -> Stmt {
    let ignored_names =
        ignored_instance_names(outputs.convert_data, &parts.pool, &parts.instance.traits);
    members.extend(member_stmts(
        inputs,
        outputs,
        &parts.instance.traits,
        &[
            TraitKindFilter::Class,
            TraitKindFilter::Function,
            TraitKindFilter::MethodGetterSetter,
        ],
        false,
        &ignored_names,
    ));
    build_class_stmt(inputs, outputs, parts, trait_, members)
}
