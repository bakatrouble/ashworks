//! Implicit-import seed lists (`StandardDefs` fixed tables) and the
//! `implicit_imports` selector, split from `names` for the layout cap.

/// AIR-only implicit import seeds
/// (`StandardDefs.airOnlyImplicitImports`, `StandardDefs.java:523-531`),
/// added by `InterfaceCompiler` when compiling against `airglobal.swc`
/// (`InterfaceCompiler.java:742,760`).
const AIR_ONLY_IMPORTS: &[&str] = &[
    "flash.data.*",
    "flash.desktop.*",
    "flash.filesystem.*",
    "flash.html.*",
    "flash.html.script.*",
];

/// Unconditional import seed per MXML version — a genuine fixed list in
/// Java (`StandardDefs.java:429-449,554-575`; `InterfaceCompiler.java:765`).
/// MXML ≥ 4 swaps `flash.filters.*` for `mx.filters.*`; no type direction.
/// When `compiling_for_air` the AIR-only seeds join the list
/// (`InterfaceCompiler.java:742,760`); the merged list stays sorted
/// (DocumentInfo import order), matching the reference's generated
/// interface imports.
#[must_use]
pub(crate) fn implicit_imports(is_2006: bool, compiling_for_air: bool) -> Vec<&'static str> {
    let base: &[&str] = if is_2006 {
        IMPLICIT_IMPORTS_2006
    } else {
        IMPLICIT_IMPORTS_2009
    };
    if !compiling_for_air {
        return base.to_vec();
    }
    let mut out: Vec<&'static str> = base.to_vec();
    out.extend(AIR_ONLY_IMPORTS.iter().copied());
    out.sort_unstable();
    out
}

const IMPLICIT_IMPORTS_2009: &[&str] = &[
    "flash.accessibility.*",
    "flash.debugger.*",
    "flash.display.*",
    "flash.errors.*",
    "flash.events.*",
    "flash.external.*",
    "flash.geom.*",
    "flash.media.*",
    "flash.net.*",
    "flash.printing.*",
    "flash.profiler.*",
    "flash.system.*",
    "flash.text.*",
    "flash.ui.*",
    "flash.utils.*",
    "flash.xml.*",
    "mx.binding.*",
    "mx.core.ClassFactory",
    "mx.core.DeferredInstanceFromClass",
    "mx.core.DeferredInstanceFromFunction",
    "mx.core.IDeferredInstance",
    "mx.core.IFactory",
    "mx.core.IFlexModuleFactory",
    "mx.core.IPropertyChangeNotifier",
    "mx.core.mx_internal",
    "mx.filters.*",
    "mx.styles.*",
];

const IMPLICIT_IMPORTS_2006: &[&str] = &[
    "flash.accessibility.*",
    "flash.debugger.*",
    "flash.display.*",
    "flash.errors.*",
    "flash.events.*",
    "flash.external.*",
    "flash.filters.*",
    "flash.geom.*",
    "flash.media.*",
    "flash.net.*",
    "flash.printing.*",
    "flash.profiler.*",
    "flash.system.*",
    "flash.text.*",
    "flash.ui.*",
    "flash.utils.*",
    "flash.xml.*",
    "mx.binding.*",
    "mx.core.ClassFactory",
    "mx.core.DeferredInstanceFromClass",
    "mx.core.DeferredInstanceFromFunction",
    "mx.core.IDeferredInstance",
    "mx.core.IFactory",
    "mx.core.IFlexModuleFactory",
    "mx.core.IPropertyChangeNotifier",
    "mx.core.mx_internal",
    "mx.styles.*",
];
