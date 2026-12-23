// SPDX-License-Identifier: LGPL-3.0-or-later
//! Instance-side member dependency phases of
//! [`super::class_deps::class_dependencies`]
//! (split out for the layout limit): instance
//! trait walks and the instance initializer.

use super::class_deps::{
    ClassMemberDepsInputs, ClassMemberDepsOutputs, ParseInitialiserInputs, ParseInitialiserOutputs,
    parse_initialiser,
};
use super::{TraitsGetDependenciesInputs, TraitsGetDependenciesOutputs, traits_get_dependencies};

/// Instance trait walk + instance initializer.
pub(super) fn class_instance_deps(
    inputs: &ClassMemberDepsInputs<'_>,
    outputs: &mut ClassMemberDepsOutputs<'_>,
) {
    let ClassMemberDepsInputs {
        abc,
        abc_index,
        script_index,
        class_index,
        instance,
        package_name,
        ..
    } = *inputs;
    traits_get_dependencies(
        &TraitsGetDependenciesInputs {
            abc,
            abc_index,
            traits: &instance.traits,
            script_index,
            class_index,
            is_static: false,
            custom_namespace: None,
            ignore_package: package_name.as_ref(),
        },
        &mut TraitsGetDependenciesOutputs {
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
            number_context: &mut *outputs.number_context,
        },
    );
    // Instance initializer.
    parse_initialiser(
        &ParseInitialiserInputs {
            abc,
            abc_index,
            script_index,
            class_index,
            is_static: false,
            method: instance.init_method,
            ignore_package: package_name.as_ref(),
        },
        &mut ParseInitialiserOutputs {
            dependencies: &mut *outputs.dependencies,
            uses: &mut *outputs.uses,
            number_context: &mut *outputs.number_context,
        },
    );
}
