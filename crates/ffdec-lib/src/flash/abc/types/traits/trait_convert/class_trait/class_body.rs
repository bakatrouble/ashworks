// SPDX-License-Identifier: LGPL-3.0-or-later
//! `TraitClass.toString` core (split of `class_trait`).

use genco::quote_in;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::abc::types::convert_data::{ConvertData, TraitKey};
use crate::flash::abc::types::traits::trait_convert::{
    TRAIT_CLASS_INITIALIZER, TRAIT_INSTANCE_INITIALIZER,
};
use crate::graph::dotted_chain::DottedChain;

use super::constructor::write_constructor;
use super::prefetch::prefetch_class_methods;
use super::{TraitKindFilter, find_body_rc, plain_name, traits_to_string, write_class_header};

/// Class trait AS conversion (Java
/// `TraitClass.toString` core).
#[expect(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "Java toString arity mirrors the upstream signature; the Java method ports section-by-section"
)]
pub fn class_trait_to_string(
    out: &mut genco_lang_as3::Tokens,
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
        // Line terminator in the sequential writer (no parent template rows).
        quote_in!(*out => $line $['\r']);
    }
    super::super::write_meta_data(out, abc, &pool, trait_);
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
        out,
        abc,
        &pool,
        &instance,
        fully_qualified_names,
        &embed_lines,
    );
    // Unpaired in this fragment (the closing brace is in
    // the matching fragment at the end), so the brace is
    // a static literal.
    // Line terminator in the sequential writer (no parent template rows).
    quote_in!(*out => $(genco::tokens::static_literal("{")) $(ref toks { toks.indent(); }) $['\r']);

    // Parallel method-body pre-render on the batch pool
    // (parallel batch only; sequential renders have no
    // seed and keep the serial path).
    prefetch_class_methods(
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

    // Pre-convert initializers (assigned-value
    // collection; see module doc). Cached per
    // ConvertData so the print pass reuses them
    // (Java `MethodBody.convertedItems`).
    let cinit = find_body_rc(abc, class.init_method);
    let cinit_cached = cinit.as_ref().map(|(_, body_rc)| {
        let key = crate::flash::abc::types::method_cache::MethodCacheKey {
            method: class.init_method,
            class_index,
            script_index,
            is_static: true,
            initializer: TRAIT_CLASS_INITIALIZER,
        };
        crate::flash::abc::types::method_cache::cached_or_convert(convert_data, key, |cd| {
            let mut seen: HashSet<i32> = HashSet::new();
            let used = HashSet::new();
            let (items, local_reg_names) =
                crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                    abc,
                    abc_index,
                    body_rc,
                    swf_version,
                    script_index,
                    class_index,
                    cd,
                    vec![body_rc.clone()],
                    "",
                    fully_qualified_names,
                    true,
                    TRAIT_CLASS_INITIALIZER,
                    Some(class.traits.clone()),
                    &mut seen,
                    &used,
                );
            crate::flash::abc::types::method_cache::CachedMethod {
                body: items,
                seen_methods: seen,
                used_deobfuscations: used,
                local_reg_names,
            }
        })
    });
    let class_initializer_is_empty = cinit_cached
        .as_ref()
        .is_none_or(|cached| cached.body.stmts.iter().all(crate::ir::Stmt::is_empty_stmt));
    let iinit = find_body_rc(abc, instance.init_method);
    let iinit_cached = if is_interface {
        None
    } else {
        iinit.as_ref().map(|(_, body_rc)| {
            let key = crate::flash::abc::types::method_cache::MethodCacheKey {
                method: instance.init_method,
                class_index,
                script_index,
                is_static: false,
                initializer: TRAIT_INSTANCE_INITIALIZER,
            };
            crate::flash::abc::types::method_cache::cached_or_convert(convert_data, key, |cd| {
                let mut seen: HashSet<i32> = HashSet::new();
                let used = HashSet::new();
                let (items, local_reg_names) =
                    crate::flash::abc::types::method_body::convert_method_body_items_with_names(
                        abc,
                        abc_index,
                        body_rc,
                        swf_version,
                        script_index,
                        class_index,
                        cd,
                        vec![body_rc.clone()],
                        "",
                        fully_qualified_names,
                        false,
                        TRAIT_INSTANCE_INITIALIZER,
                        Some(instance.traits.clone()),
                        &mut seen,
                        &used,
                    );
                crate::flash::abc::types::method_cache::CachedMethod {
                    body: items,
                    seen_methods: seen,
                    used_deobfuscations: used,
                    local_reg_names,
                }
            })
        })
    };

    let mut first = true;
    quote_in!(*out => $['\r']); // Line terminator in the sequential writer (no parent template rows).
    // Static variables & constants.
    traits_to_string(
        out,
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
    if !convert_data.prepass
        && let (Some((_, body_rc)), Some(cached)) = (&cinit, &cinit_cached)
        && !class_initializer_is_empty
    {
        let items = &cached.body;
        if !first {
            quote_in!(*out => $['\r']); // Line terminator in the sequential writer (no parent template rows).
        }
        first = false;
        crate::flash::abc::types::method_body::write_method_body_items_full_with_names(
            out,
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
            cached.local_reg_names.clone(),
        );
    }

    // Instance variables.
    let ignored_vars =
        ignored_instance_variable_names(abc, &instance, convert_data, &pool, &instance.traits);
    traits_to_string(
        out,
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
    if !is_interface && !convert_data.prepass {
        // Shadowed traits emit no declaration, so a promoted
        // subclass initializer is reinserted right after the
        // `super()` call (mirrors `decl_tokens::class_setup`).
        let ctor_items: Option<crate::ir::Body> = iinit_cached.as_ref().map(|cached| {
            let mut items = cached.body.clone();
            let reinserts = crate::flash::abc::types::traits::trait_convert::decl_tokens::shadow::shadow_reinsert_stmts(
                abc, &instance, convert_data, &pool,
            );
            crate::flash::abc::types::traits::trait_convert::decl_tokens::shadow::insert_after_super_call(
                &mut items.stmts,
                reinserts,
            );
            items
        });
        write_constructor(
            out,
            abc,
            &pool,
            &instance,
            iinit.as_ref(),
            ctor_items.as_ref(),
            iinit_cached.as_ref().map(|cached| &cached.local_reg_names),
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
        out,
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
        out,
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
        quote_in!(*out => $['\r']); // Line terminator in the sequential writer (no parent template rows).
    }
    quote_in!(*out => $(ref toks { toks.unindent(); }) $['\r'] $(genco::tokens::static_literal("}")) $['\r']); // Line terminator in the sequential writer (no parent template rows).
}

/// Ignored instance variable names (Java
/// `ignoredInstanceVariableNames` build).
fn ignored_instance_variable_names(
    abc: &Abc,
    instance: &ash_abc_core::structured::Instance,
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
    names.extend(
        crate::flash::abc::types::traits::trait_convert::decl_tokens::shadow::inherited_shadow_names(
            abc, instance, pool,
        ),
    );
    names
}
