// SPDX-License-Identifier: LGPL-3.0-or-later
//! Function-valued trait const lowering regression:
//! script-level function traits lowered as TraitSlotConst
//! with a FunctionRef initializer must emit their bodies.

use std::rc::Rc;

use ash_abc_core::structured::Trait;
use ffdec_graph::ir::lower::stmt_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{Expr, ExprKind, Stmt};

#[test]
fn function_valued_trait_const_emits_body() {
    // Regression: the legacy raw path dropped the whole
    // function body, leaving a lone `;` in the output.
    let mut ctx = PrintCtx::empty();
    ctx.abc = Some(Rc::new(crate::avm2_property_fixture::make_abc()));
    let stmt = Stmt::TraitSlotConst {
        trait_: Trait {
            name: 3,
            kind: 6,
            slot_or_disp: 0,
            type_or_target: 0,
            value: 0,
            value_kind: 0,
            metadata: None,
        },
        value: Some(Expr::new(ExprKind::FunctionRef {
            display: Rc::from("function initFoo():Object {\n    return null;\n}"),
            name: Rc::from("initFoo"),
            method_index: 1,
            script_index: 0,
            class_index: -1,
            is_static: false,
            path: Rc::from("test"),
        })),
        is_static: false,
        script_index: 0,
        class_index: -1,
        initializer: 0,
        method_index: 0,
        trait_index: 0,
        fqn_snapshot: None,
    };
    let text = stmt_source(&ctx, &stmt);
    assert!(text.contains("initFoo"), "{text}");
    assert!(text.contains("return null"), "{text}");
}
