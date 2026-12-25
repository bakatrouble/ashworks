// SPDX-License-Identifier: LGPL-3.0-or-later
//! A member receiver that is a pop-resolved `findproperty` prints as
//! the bare property name, like a direct `findproperty` receiver.

use std::rc::Rc;

use ffdec_graph::ir::lower::expr_source;
use ffdec_graph::ir::names::PrintCtx;
use ffdec_graph::ir::{Expr, ExprKind};

fn name(text: &str) -> ffdec_graph::ir::ExprRef {
    Expr::new(ExprKind::NameExpr {
        text: Rc::from(text),
        name: None,
        namespace: None,
    })
}

#[test]
fn pop_resolved_findproperty_receiver_prints_bare_name() {
    let ctx = PrintCtx::empty();
    let find = Expr::new(ExprKind::FindProperty {
        name: name("canEncrypt"),
    });
    let member = Expr::new(ExprKind::Member {
        base: Some(Expr::new(ExprKind::Pop(Some(find), 0))),
        display: Rc::from("canEncrypt"),
        dot: true,
        null_cond: false,
        eval_name: None,
        ty: None,
        call_type: None,
        name: None,
        namespace: None,
    });
    assert_eq!(expr_source(&ctx, &member), "canEncrypt");
}
