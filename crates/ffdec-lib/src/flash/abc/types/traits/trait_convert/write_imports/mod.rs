// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of `Trait.writeImports` +
//! `getAllClassTraitNames`.

use crate::flash::abc::types::traits::trait_convert::dependencies::TraitGetDependenciesArgs;
use crate::flash::abc::types::traits::trait_convert::write_imports::helpers::ApplyMethodIndexFilterArgs;
use std::collections::HashSet;
use std::rc::Rc;

use ash_abc_core::structured::Abc;

use super::namespaces::GeneratedNamespaces;
use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::number_context::{NumberContext, USE_DECIMAL, USE_NUMBER};
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::flash::exporters::script::namespace_uses::NamespaceUses;
use crate::graph::dotted_chain::DottedChain;

pub mod args;
pub mod helpers;

use super::dependencies::{trait_get_dependencies, trait_package};
use crate::flash::identifiers_deobfuscation::print::print_identifier;
use helpers::{
    abc_pos_of, apply_method_index_filter, get_all_class_trait_names, pool_string_id,
    trait_plain_name,
};

const KIND_NAMESPACE: i32 = 8;

/// Built-in class names never imported (Java `builtInClasses`).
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

/// Import/use directive block selected by `write_imports`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportBlock {
    /// Sorted qualified import names (`ns.*` or `ns.Name`).
    pub import_names: Vec<String>,
    /// `use namespace` aliases.
    pub use_names: Vec<String>,
    /// `use` pragma body (after `use `), if any.
    pub pragma: Option<String>,
    /// Whether any import line exists.
    pub has_import: bool,
    /// Whether any use line exists.
    pub has_use: bool,
}

/// Writes import/use blocks for traits (Java `Trait.writeImports`): block only.
struct NameSets {
    in_package: Vec<String>,
    deduped: Vec<String>,
}

fn phase_collect_names(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    pool: &Avm2ConstantPool,
    script_index: i32,
    ignore_package: Option<&DottedChain>,
) -> NameSets {
    // Names in this package (owning ABC only;
    // see module doc).
    let mut names_in_this_package: Vec<String> = Vec::new();
    if let Some(ignore) = ignore_package {
        for script in &abc.scripts {
            for trait_ in &script.traits {
                if trait_package(pool, trait_).as_ref() == Some(ignore) {
                    names_in_this_package.push(trait_plain_name(pool, trait_));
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
                trait_names.push(trait_plain_name(pool, trait_));
            }
        }
    }
    let mut deduped_names: Vec<String> = Vec::new();
    for name in trait_names {
        if !deduped_names.contains(&name) {
            deduped_names.push(name);
        }
    }
    NameSets {
        in_package: names_in_this_package,
        deduped: deduped_names,
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "filtering passes over shared state; kept sequential"
)]
fn phase_filter_imports(
    abc: &Rc<Abc>,
    abc_index: &AbcIndexing,
    pool: &Avm2ConstantPool,
    script_index: i32,
    ignore_package: Option<&DottedChain>,
    dependencies: &[Dependency],
    names: NameSets,
) -> (Vec<DottedChain>, Vec<String>) {
    let mut imports: Vec<DottedChain> = Vec::new();
    for dep in dependencies {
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
            if let Some(pkg) = trait_package(pool, trait_)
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
    imported_names.extend(names.in_package);
    imported_names.extend(names.deduped);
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
    (imports, imported_names)
}

fn phase_render_import_block(
    pool: &Avm2ConstantPool,
    abc_index: &AbcIndexing,
    generated: &mut GeneratedNamespaces,
    mut imports: Vec<DottedChain>,
    mut uses: NamespaceUses,
    number_context: Option<i32>,
    imported_names: &[String],
) -> ImportBlock {
    // Generated namespace aliases for
    // undeclared uses.
    if !uses.undeclared.is_empty() {
        let mut reserved_names: HashSet<String> = imported_names.iter().cloned().collect();
        reserved_names.extend(uses.names.iter().cloned());
        let mut next_alias = generated.len() + 1;
        let undeclared = std::mem::take(&mut uses.undeclared);
        for (uri, open) in undeclared {
            let existing = generated.get(&uri).cloned();
            let alias = existing.unwrap_or_else(|| {
                let alias_name = loop {
                    let candidate = format!("namespace{next_alias}");
                    next_alias += 1;
                    let taken = reserved_names.contains(&candidate)
                        || pool_string_id(pool, &candidate) >= 0
                        || abc_index.contains_string(&candidate)
                        || generated.iter().any(|(_, value)| {
                            *value == DottedChain::parse_no_suffix(Some(&candidate))
                        });
                    if !taken {
                        break candidate;
                    }
                };
                let alias = DottedChain::parse_no_suffix(Some(&alias_name));
                generated.insert(uri.clone(), alias.clone());
                alias
            });
            if open {
                uses.add(alias.get_last());
            }
        }
    }
    imports.sort_by(DottedChain::compare_to);
    // Java Trait.writeImports (Trait.java:576-590):
    // the package part prints via
    // `getWithoutLast().toPrintableString(used, swf, true)`
    // and the last part via `printIdentifier` — both
    // wrap invalid names in `§...§` (the adapter has
    // no SWF, so the SWF map lookup degrades to the
    // scratch-set form; `autoDeobfuscateIdentifiers`
    // is off in the port, matching the shipped
    // default).
    let import_names: Vec<String> = imports
        .iter()
        .filter(|imp| imp.len() > 1)
        .map(|imp| {
            let mut scratch: HashSet<String> = HashSet::new();
            let path = imp
                .get_without_last()
                .to_printable_string(&mut scratch, None, true);
            if imp.get_last() == "*" {
                format!("{path}.*")
            } else {
                let mut last_scratch: HashSet<String> = HashSet::new();
                let last = print_identifier(None, &mut last_scratch, true, imp.get_last(), &[]);
                format!("{path}.{last}")
            }
        })
        .collect();
    let use_names = uses.names;
    let pragma = number_context.map(|ctx_param| {
        let ctx = NumberContext::from_param(ctx_param);
        let mut usage = String::from(NumberContext::usage_to_name(ctx.get_usage()));
        if ctx.get_usage() == USE_NUMBER || ctx.get_usage() == USE_DECIMAL {
            usage.push_str(", rounding ");
            usage.push_str(NumberContext::rounding_to_name(ctx.get_rounding()));
            if ctx.get_precision() != 34 {
                usage.push_str(", precision ");
                usage.push_str(&ctx.get_precision().to_string());
            }
        }
        usage
    });
    let has_import = !import_names.is_empty();
    let has_use = !use_names.is_empty() || pragma.is_some();
    ImportBlock {
        import_names,
        use_names,
        pragma,
        has_import,
        has_use,
    }
}

#[must_use]
pub fn build_imports(args: args::BuildImportsArgs<'_, '_, '_, '_, '_, '_>) -> ImportBlock {
    let args::BuildImportsArgs {
        abc,
        abc_index,
        traits,
        method_index,
        script_index,
        class_index,
        is_static,
        ignore_package,
        fully_qualified_names,
        generated,
    } = args;
    let pool = Avm2ConstantPool::new(abc.clone());
    let names = phase_collect_names(abc, abc_index, &pool, script_index, ignore_package);
    // Collect dependencies.
    let mut dependencies: Vec<Dependency> = Vec::new();
    let mut custom_ns: Option<String> = None;
    let collected = generated.enabled();
    let mut uses = NamespaceUses::new(Vec::new(), collected);
    let mut number_context: Option<i32> = None;
    for trait_ in traits {
        let name_idx = i32::try_from(trait_.name).unwrap_or(0);
        if pool.multiname_simple_namespace_kind(name_idx) == KIND_NAMESPACE {
            custom_ns = pool
                .multiname_simple_namespace_name(name_idx)
                .map(|chain| chain.to_raw_string());
        }
        trait_get_dependencies(TraitGetDependenciesArgs {
            abc,
            abc_index,
            trait_,
            script_index,
            class_index,
            is_static,
            custom_namespace: custom_ns.as_deref(),
            dependencies: &mut dependencies,
            ignore_package,
            uses: &mut uses,
            number_context: &mut number_context,
        });
    }
    apply_method_index_filter(ApplyMethodIndexFilterArgs {
        abc,
        abc_index,
        pool: &pool,
        dependencies: &mut dependencies,
        method_index,
        script_index,
        class_index,
        is_static,
        ignore_package,
        uses: &mut uses,
        number_context: &mut number_context,
    });
    let (imports, imported_names) = phase_filter_imports(
        abc,
        abc_index,
        &pool,
        script_index,
        ignore_package,
        &dependencies,
        names,
    );
    let mut unique_imported_names: Vec<String> = Vec::new();
    for name in &imported_names {
        if unique_imported_names.contains(name) {
            fully_qualified_names.push(DottedChain::parse_with_suffix(Some(name)));
        } else {
            unique_imported_names.push(name.clone());
        }
    }
    phase_render_import_block(
        &pool,
        abc_index,
        generated,
        imports,
        uses,
        number_context,
        &imported_names,
    )
}
