//! Field-binding surface walking: lint warnings, type
//! references, initializer news, and the two-pass field
//! default diagnostics (see `constdefault` module docs).

use std::collections::{HashMap, HashSet};

use crate::asdoc::surface::{ClassInfo, NewCtx, RefKind, RefStage, Surface, type_refs};

#[expect(
    clippy::too_many_arguments,
    reason = "shared walk context (src/pkg/imports/class) threaded explicitly"
)]
pub(crate) fn visit_binding(
    src: &str,
    pkg: &str,
    imports: &[String],
    is_const: bool,
    binding: &asc_frontend::ast::VarBinding,
    class: Option<&ClassInfo>,
    surface: &mut Surface,
    two_pass: bool,
) {
    crate::asdoc::lint::binding_warnings(surface, is_const, binding, false);
    let ty = binding.ty.as_ref();
    let init = binding.init.as_ref();
    if let Some(ty) = ty {
        type_refs(
            src,
            pkg,
            imports,
            ty,
            RefStage::Field,
            RefKind::Type,
            surface,
        );
    }
    if let Some(init) = init {
        let locals: HashSet<String> = HashSet::new();
        let local_types: HashMap<String, String> = HashMap::new();
        let scope = crate::asdoc::news::ExprScope {
            locals: &locals,
            local_types: &local_types,
            class,
            suppress_values: false,
            rest_collided: None,
        };
        let before = surface.refs.len();
        crate::asdoc::news::collect_news(
            src,
            pkg,
            imports,
            init,
            NewCtx::FieldInit,
            &scope,
            surface,
        );
        // AS field initializers evaluate twice in the
        // reference (ConstantEvaluator preprocess, then
        // FlowAnalyzer): walk diagnostics and operand coercions
        // repeat in that interleaved order, the incompatible-
        // default check fires on the first pass only
        // (`ConstantEvaluator.java:2645`), and the field-type
        // coercion on the second (probed). `<fx:Script>` fields
        // evaluate once (`two_pass` false; the script surface
        // also resets repeats to 1).
        let mut range: Vec<crate::asdoc::surface::SurfaceRef> =
            surface.refs.drain(before..).collect();
        if two_pass {
            for reference in &mut range {
                reference.repeat = 1;
            }
        }
        let members = class.map(|class| &class.member_types);
        let coercions: Vec<crate::asdoc::surface::SurfaceRef> =
            crate::asdoc::coercion::operand_coercions(init, src, &local_types, members)
                .into_iter()
                .map(|(offset, message)| {
                    let mut reference = crate::asdoc::surface::SurfaceRef::new(
                        RefStage::Field,
                        Vec::new(),
                        vec![(offset, message)],
                    );
                    reference.unconditional = true;
                    reference
                })
                .collect();
        let incompat = crate::asdoc::constdefault::incompatible_message(ty, init);
        let field_coercion =
            crate::asdoc::coercion::field_coercion_message(ty, init, &local_types, members);
        surface.refs.extend(range.iter().cloned());
        surface.refs.extend(coercions.iter().cloned());
        if let Some(message) = incompat {
            let mut reference = crate::asdoc::surface::SurfaceRef::new(
                RefStage::Field,
                Vec::new(),
                vec![(crate::asdoc::javapos::java_pos(src, init), message)],
            );
            reference.unconditional = true;
            surface.refs.push(reference);
        }
        if two_pass {
            surface.refs.extend(range);
            surface.refs.extend(coercions);
        }
        if let Some(message) = field_coercion {
            let mut reference = crate::asdoc::surface::SurfaceRef::new(
                RefStage::Field,
                Vec::new(),
                vec![(crate::asdoc::javapos::java_pos(src, init), message)],
            );
            reference.unconditional = true;
            surface.refs.push(reference);
        }
    }
}
