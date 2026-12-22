// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter phases of `phase_filter_imports` (split of
//! `write_imports` for the layout limit).

use std::rc::Rc;

use ash_abc_core::structured::Abc;

use crate::flash::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
use crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing;
use crate::flash::exporters::script::dependency::Dependency;
use crate::graph::dotted_chain::DottedChain;

use super::super::dependencies::trait_package;
use super::{BUILTIN_CLASSES, NameSets};

/// Dependency imports, deduplicated, minus builtins.
pub(super) fn dependency_imports(dependencies: &[Dependency]) -> Vec<DottedChain> {
    let mut imports: Vec<DottedChain> = Vec::new();
    for dep in dependencies {
        let id = dep.id();
        if !imports.contains(id) && !BUILTIN_CLASSES.contains(&id.to_raw_string().as_str()) {
            imports.push(id.clone());
        }
    }
    imports
}

/// Packages defined by this script's traits.
pub(super) fn packages_defined_here(
    abc: &Rc<Abc>,
    pool: &Avm2ConstantPool,
    script_index: i32,
) -> Vec<DottedChain> {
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
    packages_defined
}

/// Drops `pkg.*` imports for packages defined here.
pub(super) fn drop_defined_package_imports(
    imports: &mut Vec<DottedChain>,
    packages_defined: &[DottedChain],
) {
    imports.retain(|ipath| {
        !(ipath.get_last() == "*" && packages_defined.contains(&ipath.get_without_last()))
    });
}

/// Seeded imported names: builtins, in-package and
/// deduped names, plus `pkg.*` package objects.
pub(super) fn imported_names_seed(
    names: NameSets,
    imports: &[DottedChain],
    abc_index: &AbcIndexing,
    ignore_package: Option<&DottedChain>,
) -> Vec<String> {
    let mut imported_names: Vec<String> = Vec::new();
    imported_names.extend(BUILTIN_CLASSES.iter().map(ToString::to_string));
    imported_names.extend(names.in_package);
    imported_names.extend(names.deduped);
    for imp in imports {
        if imp.get_last() == "*" && Some(&imp.get_without_last()) != ignore_package {
            imported_names
                .extend(abc_index.get_package_objects(&imp.get_without_last().to_raw_string()));
        }
    }
    imported_names
}

/// Drops specific imports shadowed by `pkg.*`.
pub(super) fn drop_shadowed_imports(imports: &mut Vec<DottedChain>) {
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
}

/// Drops imports from the ignored package.
pub(super) fn drop_ignored_package_imports(
    imports: &mut Vec<DottedChain>,
    ignore_package: Option<&DottedChain>,
) {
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
}
