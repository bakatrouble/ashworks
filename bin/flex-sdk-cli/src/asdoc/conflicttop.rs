//! Package-scope top-level duplicate-definition checks
//! (see `conflict` module docs for the probed rules and
//! Java citations).

use crate::asdoc::conflict::{DUP_FUNCTION_MSG, FA_SLOT_MSG, conflict_body, conflict_ref};
use crate::asdoc::surface::Surface;

/// Package-scope top-level class definition (duplicate check).
pub(crate) fn top_class_def(surface: &mut Surface, name: &str, offset: usize) {
    let any = surface.top_frame.entry(name.to_string()).or_default().any();
    if any {
        conflict_ref(
            surface,
            offset,
            format!("Duplicate class definition: {name}."),
        );
    }
    surface.top_frame.entry(name.to_string()).or_default().class = true;
}

/// Package-scope top-level interface definition (duplicate
/// check; redefinition over a class/interface also trips the
/// reference's two FA internal errors, probed).
pub(crate) fn top_interface_def(surface: &mut Surface, name: &str, offset: usize) {
    let (any, class_or_interface) = {
        let entry = surface.top_frame.entry(name.to_string()).or_default();
        (entry.any(), entry.class || entry.interface)
    };
    if any {
        conflict_ref(
            surface,
            offset,
            format!("Duplicate interface definition: {name}."),
        );
        if class_or_interface {
            conflict_ref(surface, offset, FA_SLOT_MSG.to_string());
            conflict_ref(surface, offset, FA_SLOT_MSG.to_string());
        }
    }
    surface
        .top_frame
        .entry(name.to_string())
        .or_default()
        .interface = true;
}

/// Package-scope top-level function definition (duplicate check).
pub(crate) fn top_function_def(surface: &mut Surface, name: &str, offset: usize) {
    let any = surface.top_frame.entry(name.to_string()).or_default().any();
    if any {
        conflict_ref(surface, offset, DUP_FUNCTION_MSG.to_string());
    }
    surface
        .top_frame
        .entry(name.to_string())
        .or_default()
        .function = true;
}

/// Package-scope top-level `var`/`const` binding (conflict check).
pub(crate) fn top_var_binding(surface: &mut Surface, name: &str, offset: usize) {
    let any = surface.top_frame.entry(name.to_string()).or_default().any();
    if any {
        conflict_ref(surface, offset, conflict_body(name));
    }
    surface.top_frame.entry(name.to_string()).or_default().var_ = true;
}
