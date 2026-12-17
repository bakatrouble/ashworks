// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `Trait.writeImports` +
//! `getAllClassTraitNames`.
//!
//! Documented deviations:
//! - `namesInThisPackage` scans only the
//!   owning ABC (Java scans every ABC
//!   container tag in the SWF).
//! - Import paths print raw chains (Java
//!   printable deobfuscation deferred
//!   port-wide).

use std::collections::HashSet;
use std::rc::Rc;

use abc::structured::{Abc, Trait};

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::number_context::{NumberContext, USE_DECIMAL, USE_NUMBER};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::flash::helpers::graph_text_writer::GraphTextWriter;
use crate::graph::dotted_chain::DottedChain;

pub mod helpers;

use super::dependencies::{trait_get_dependencies, trait_package};
use helpers::{
    abc_pos_of, apply_method_index_filter, get_all_class_trait_names, pool_string_id,
    trait_plain_name,
};

const KIND_NAMESPACE: i32 = 8;

/// Built-in class names never imported
/// (Java `builtInClasses`).
pub const BUILTIN_CLASSES: [&str; 28] = [
    "ArgumentError",
    "arguments",
    "Array",
    "Boolean",
    "Class",
    "Date",
    "DefinitionError",
    "Error",
    "EvalError",
    "Function",
    "int",
    "JSON",
    "Math",
    "Namespace",
    "Number",
    "Object",
    "QName",
    "RangeError",
    "ReferenceError",
    "RegExp",
    "SecurityError",
    "String",
    "SyntaxError",
    "TypeError",
    "uint",
    "URIError",
    "VerifyError",
    "XML",
];

/// Writes import/use blocks for traits
/// (Java `Trait.writeImports` core; returns
/// whether anything was written).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "Java writeImports arity mirrors the upstream signature; the Java method ports section-by-section"
)]
pub fn write_imports(
    writer: &mut GraphTextWriter,
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    traits: &[Trait],
    method_index: i32,
    script_index: i32,
    class_index: i32,
    is_static: bool,
    ignore_package: Option<&DottedChain>,
    fully_qualified_names: &mut Vec<DottedChain>,
) -> bool {
    let pool = Avm2ConstantPool::new(abc.clone());

    // Names in this package (owning ABC only;
    // see module doc).
    let mut names_in_this_package: Vec<String> = Vec::new();
    if let Some(ignore) = ignore_package {
        for script in &abc.scripts {
            for trait_ in &script.traits {
                if trait_package(&pool, trait_).as_ref() == Some(ignore) {
                    names_in_this_package.push(trait_plain_name(&pool, trait_));
                }
            }
        }
    }

    // Trait names in this script.
    let mut trait_names: Vec<String> = Vec::new();
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
    {
        for trait_ in &script.traits {
            if trait_.tag() == 4 {
                get_all_class_trait_names(
                    abc_index,
                    abc,
                    abc_pos_of(abc_index, abc),
                    usize::try_from(trait_.type_or_target).unwrap_or(usize::MAX),
                    script_index,
                    false,
                    &mut trait_names,
                );
            } else {
                trait_names.push(trait_plain_name(&pool, trait_));
            }
        }
    }
    let mut deduped_names: Vec<String> = Vec::new();
    for name in trait_names {
        if !deduped_names.contains(&name) {
            deduped_names.push(name);
        }
    }

    // Collect dependencies.
    let mut dependencies: Vec<Dependency> = Vec::new();
    let mut custom_ns: Option<String> = None;
    let collected = writer.generated_namespaces_enabled();
    let mut uses = NamespaceUses::new(Vec::new(), collected);
    let mut number_context: Option<i32> = None;
    for trait_ in traits {
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        if pool.multiname_simple_namespace_kind(name_idx) == KIND_NAMESPACE {
            custom_ns = pool
                .multiname_simple_namespace_name(name_idx)
                .map(|chain| chain.to_raw_string());
        }
        trait_get_dependencies(
            abc,
            abc_index,
            trait_,
            script_index,
            class_index,
            is_static,
            custom_ns.as_deref(),
            &mut dependencies,
            ignore_package,
            &mut uses,
            &mut number_context,
        );
    }

    apply_method_index_filter(
        abc,
        abc_index,
        &pool,
        &mut dependencies,
        method_index,
        script_index,
        class_index,
        is_static,
        ignore_package,
        &mut uses,
        &mut number_context,
    );

    let mut imports: Vec<DottedChain> = Vec::new();
    for dep in &dependencies {
        let id = dep.id();
        if !imports.contains(id) && !BUILTIN_CLASSES.contains(&id.to_raw_string().as_str()) {
            imports.push(id.clone());
        }
    }

    // Drop pkg.* for packages defined here.
    let mut packages_defined: Vec<DottedChain> = Vec::new();
    if let Some(script) = abc
        .scripts
        .get(usize::try_from(script_index).unwrap_or(usize::MAX))
    {
        for trait_ in &script.traits {
            if let Some(pkg) = trait_package(&pool, trait_)
                && !packages_defined.contains(&pkg)
            {
                packages_defined.push(pkg);
            }
        }
    }
    let mut index = 0_usize;
    while index < imports.len() {
        let ipath = &imports[index];
        if ipath.get_last() == "*" && packages_defined.contains(&ipath.get_without_last()) {
            imports.remove(index);
        } else {
            index += 1;
        }
    }

    let mut imported_names: Vec<String> = Vec::new();
    imported_names.extend(BUILTIN_CLASSES.iter().map(ToString::to_string));
    imported_names.extend(names_in_this_package);
    imported_names.extend(deduped_names);

    for imp in &imports {
        if imp.get_last() == "*" && Some(&imp.get_without_last()) != ignore_package {
            imported_names
                .extend(abc_index.get_package_objects(&imp.get_without_last().to_raw_string()));
        }
    }

    // Drop specific imports shadowed by pkg.*.
    let mut index = 0_usize;
    while index < imports.len() {
        let imp = &imports[index];
        if imp.get_last() == "*" {
            index += 1;
            continue;
        }
        let d_all = imp.get_without_last().add_with_suffix(Some("*"));
        if imports.contains(&d_all) {
            imports.remove(index);
        } else {
            index += 1;
        }
    }

    // Drop imports from the ignored package.
    if let Some(ignore) = ignore_package
        && !ignore.is_top_level()
    {
        let mut index = 0_usize;
        while index < imports.len() {
            if imports[index].get_without_last() == *ignore {
                imports.remove(index);
            } else {
                index += 1;
            }
        }
    }

    for ipath in &imports {
        imported_names.push(ipath.get_last().to_string());
    }

    let mut unique_imported_names: Vec<String> = Vec::new();
    for name in &imported_names {
        if unique_imported_names.contains(name) {
            fully_qualified_names.push(DottedChain::parse_with_suffix(Some(name)));
        } else {
            unique_imported_names.push(name.clone());
        }
    }

    // Generated namespace aliases for
    // undeclared uses.
    if !uses.undeclared.is_empty() {
        let mut reserved_names: HashSet<String> = imported_names.iter().cloned().collect();
        reserved_names.extend(uses.names.iter().cloned());
        let mut next_alias = writer.generated_namespaces().len() + 1;
        let undeclared = std::mem::take(&mut uses.undeclared);
        for (uri, open) in undeclared {
            let existing = writer.generated_namespace(&uri).cloned();
            let alias = existing.unwrap_or_else(|| {
                let alias_name = loop {
                    let candidate = format!("namespace{next_alias}");
                    next_alias += 1;
                    let taken = reserved_names.contains(&candidate)
                        || pool_string_id(&pool, &candidate) >= 0
                        || abc_index.contains_string(&candidate)
                        || writer
                            .generated_namespaces()
                            .values()
                            .any(|value| *value == DottedChain::parse_no_suffix(Some(&candidate)));
                    if !taken {
                        break candidate;
                    }
                };
                let alias = DottedChain::parse_no_suffix(Some(&alias_name));
                writer
                    .generated_namespaces_mut()
                    .insert(uri.clone(), alias.clone());
                alias
            });
            if open {
                uses.add(alias.get_last());
            }
        }
    }

    let mut has_import = false;
    imports.sort_by(DottedChain::compare_to);
    for imp in &imports {
        if imp.len() > 1 {
            writer.append("import ");
            writer.append(&imp.get_without_last().to_raw_string());
            writer.append(".");
            if imp.get_last() == "*" {
                writer.append("*");
            } else {
                writer.append(imp.get_last());
            }
            writer.append(";");
            writer.new_line();
            has_import = true;
        }
    }

    let mut has_use = false;
    if !uses.names.is_empty() {
        has_use = true;
        if has_import {
            writer.new_line();
        }
        for name in &uses.names {
            writer.append(&format!("use namespace {name};"));
            writer.new_line();
        }
    }
    if let Some(ctx_param) = number_context {
        if uses.names.is_empty() && has_import {
            writer.new_line();
        }
        writer.append("use ");
        let ctx = NumberContext::from_param(ctx_param);
        writer.append(NumberContext::usage_to_name(ctx.get_usage()));
        if ctx.get_usage() == USE_NUMBER || ctx.get_usage() == USE_DECIMAL {
            writer.append(", rounding ");
            writer.append(NumberContext::rounding_to_name(ctx.get_rounding()));
            if ctx.get_precision() != 34 {
                writer.append(", precision ");
                writer.append(&ctx.get_precision().to_string());
            }
        }
        writer.append(";");
        writer.new_line();
        has_use = true;
    }
    if has_import || has_use {
        writer.new_line();
    }
    has_import || has_use
}
