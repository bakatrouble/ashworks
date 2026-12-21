// SPDX-License-Identifier: LGPL-3.0-or-later
//! IR -> asc AST lowering: declaration statements.

use std::rc::Rc;

use ffdec_lib::ir::lower::{body_source, stmt_source};
use ffdec_lib::ir::names::PrintCtx;
use ffdec_lib::ir::{As3Metadata, As3MethodKind, As3Param, Body, Expr, ExprKind, Stmt};

fn param(name: &str, ty: Option<&str>, default: Option<&str>) -> As3Param {
    As3Param {
        name: Rc::from(name),
        ty: ty.map(Rc::from),
        default: default.map(Rc::from),
    }
}

#[test]
fn lower_directives() {
    let ctx = PrintCtx::empty();
    let stmt = Stmt::As3Import(Rc::from("flash.display.Sprite"));
    assert_eq!(stmt_source(&ctx, &stmt), "import flash.display.Sprite;");
    let stmt = Stmt::As3Import(Rc::from("flash.display.*"));
    assert_eq!(stmt_source(&ctx, &stmt), "import flash.display.*;");
    let stmt = Stmt::As3UseNamespace(Rc::from("flash.utils"));
    assert_eq!(stmt_source(&ctx, &stmt), "use namespace flash.utils;");
    let stmt = Stmt::As3UsePragma(Rc::from("precision 34"));
    assert_eq!(stmt_source(&ctx, &stmt), "use precision 34;");
    let stmt = Stmt::As3Include(Rc::from("part.as"));
    assert_eq!(stmt_source(&ctx, &stmt), "include \"part.as\";");
}

#[test]
fn lower_class_with_method_and_metadata() {
    let ctx = PrintCtx::empty();
    let method = Stmt::As3Method {
        modifiers: Rc::from("public "),
        name: Rc::from("run"),
        kind: As3MethodKind::Function,
        parameters: vec![param("count", Some("int"), Some("5"))],
        return_type: Some(Rc::from("void")),
        body: None,
        metadata: vec![],
    };
    let stmt = Stmt::As3Class {
        modifiers: Rc::from("public final "),
        name: Rc::from("Widget"),
        extends: Some(Rc::from("flash.display.Sprite")),
        interfaces: vec![Rc::from("flash.events.IEventDispatcher")],
        members: vec![method],
        metadata: vec![As3Metadata {
            name: Rc::from("Embed"),
            args: vec![Rc::from("source=\"a.png\"")],
        }],
        prefix_lines: vec![Rc::from("[SWF(width=\"10\")]")],
    };
    let body = Body {
        stmts: vec![stmt],
        dialect: ffdec_lib::ir::Dialect::As3,
        temp_declarations: std::collections::HashSet::new(),
    };
    let source = body_source(&ctx, &body);
    assert!(source.contains("[SWF(width=\"10\")]"), "{source}");
    assert!(!source.contains("[SWF(width=\"10\")];"), "{source}");
    assert!(source.contains("[Embed(source=\"a.png\")]"), "{source}");
    assert!(
        source.contains("public final class Widget extends flash.display.Sprite"),
        "{source}"
    );
    assert!(
        source.contains("implements flash.events.IEventDispatcher"),
        "{source}"
    );
    assert!(
        source.contains("public function run(count: int = 5): void"),
        "{source}"
    );
}

#[test]
fn lower_getter_and_interface() {
    let ctx = PrintCtx::empty();
    let stmt = Stmt::As3Method {
        modifiers: Rc::from("public "),
        name: Rc::from("total"),
        kind: As3MethodKind::Getter,
        parameters: vec![],
        return_type: Some(Rc::from("int")),
        body: None,
        metadata: vec![],
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(
        source.contains("public function get total(): int"),
        "{source}"
    );
    // Interface with a signature-only method.
    let stmt = Stmt::As3Interface {
        modifiers: Rc::from("public "),
        name: Rc::from("Shape"),
        supers: vec![Rc::from("flash.events.IEventDispatcher")],
        members: vec![Stmt::As3Method {
            modifiers: Rc::from(""),
            name: Rc::from("draw"),
            kind: As3MethodKind::Function,
            parameters: vec![param("g", Some("flash.display.Graphics"), None)],
            return_type: Some(Rc::from("void")),
            body: None,
            metadata: vec![],
        }],
        metadata: vec![],
        prefix_lines: vec![],
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(
        source.contains("public interface Shape extends flash.events.IEventDispatcher"),
        "{source}"
    );
    assert!(
        source.contains("function draw(g: flash.display.Graphics): void;"),
        "{source}"
    );
}

#[test]
fn lower_method_with_body_resolves_reg_names() {
    let mut ctx = PrintCtx::empty();
    ctx.reg_names.insert(1, "outer".to_string());
    let mut reg_names = std::collections::HashMap::new();
    reg_names.insert(1, "local".to_string());
    let body = ffdec_lib::ir::As3MethodBody {
        body: Body {
            stmts: vec![Stmt::Return(Some(Expr::new(ExprKind::Local {
                reg: 1,
                computed: None,
                ty: None,
                declared_ty: None,
            })))],
            dialect: ffdec_lib::ir::Dialect::As3,
            temp_declarations: std::collections::HashSet::new(),
        },
        reg_names,
        used_deobfuscations: std::collections::HashSet::new(),
        fully_qualified_names: vec![],
        rendered: None,
    };
    let stmt = Stmt::As3Method {
        modifiers: Rc::from("private "),
        name: Rc::from("mine"),
        kind: As3MethodKind::Function,
        parameters: vec![],
        return_type: None,
        body: Some(Box::new(body)),
        metadata: vec![],
    };
    let source = stmt_source(&ctx, &stmt);
    assert!(source.contains("return local;"), "{source}");
}
