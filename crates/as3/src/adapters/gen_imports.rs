//! Generated-unit import shaping for the shared ASC→ABC tail.

use ash_asc_parser::ast::{PackageItem, Program};

use ash_resolve::{GeneratedKind, Source};

/// Drop top-level *function* imports (`flash.utils.getDefinitionByName`)
/// from the generated `mx.managers.SystemManager` loader subclass unit
/// before emission, so its bare calls resolve to the public namespace
/// (`Package("")`), matching the reference.
///
/// In the frame-1 ABC, the generated subclass `create` callsite
/// is `QName{public, getDefinitionByName}` in the reference but
/// `QName{flash.utils, getDefinitionByName}` in ours, because the
/// emitter resolves explicitly-imported names to their declaring
/// package. The reference compiles this generated unit non-strict:
/// unqualified calls fall back to `Package("")` instead of the import
/// binding. FlexInit's `registerClassAlias` (frame-2) resolves to
/// `QName{flash.net}` in both, so the strip is scoped to the
/// SystemManager loader unit only — the module-factory sibling and
/// other generated units stay pinned for later proof.
///
/// Namespace imports (`mx.core.mx_internal`) and type imports are
/// kept: only import paths whose last segment starts lowercase (the
/// function-import shape in the generated templates) are removed.
///
/// Scoped by creation-site kind: only the unit the PreLink loader
/// generator created as the `mx.managers.SystemManager` subclass
/// (`PreLink.java:1243`, `processLoaderClass`) is stripped — never
/// matched by source name.
pub(crate) fn strip_system_manager_function_imports(source: &Source, program: &mut Program) {
    if source.generated_kind != GeneratedKind::SystemManagerLoader {
        return;
    }
    for pkg in &mut program.packages {
        pkg.items.retain(|item| match item {
            PackageItem::Import(import) => {
                let is_function_import = import.path.name().is_some_and(|n| {
                    n.as_str()
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_lowercase())
                }) && import.path.to_string() != "mx.core.mx_internal";
                !is_function_import
            }
            PackageItem::Stmt(_) => true,
        });
    }
}
