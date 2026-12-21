//! Parser tests for the extensions over upstream Rascal
//! (which rejects `do…while`/`intrinsic` and silently miscompiles
//! timeline handlers — design §7). Parity on upstream samples is
//! covered by `parity_tests`.

use ash_as2::ast::{BinaryOperator, ClassMember, ClassMemberAttribute, ExprKind, StatementKind};
use ash_as2::span::FileId;

fn parse_ok(src: &str) -> Vec<ash_as2::ast::Statement> {
    match ash_as2::parse_document(src, FileId::new(0), None) {
        Ok(doc) => doc.statements,
        Err(diags) => panic!(
            "expected clean parse, got: {:?}",
            diags.iter().map(|d| d.message.clone()).collect::<Vec<_>>()
        ),
    }
}

#[test]
fn parses_do_while() {
    let stmts = parse_ok("do { x++; } while (x < 3);\n");
    assert_eq!(stmts.len(), 1);
    assert!(
        matches!(stmts[0].value, StatementKind::DoWhile { .. }),
        "expected DoWhile, got {:?}",
        stmts[0].value
    );
}

#[test]
fn parses_intrinsic_class_with_bodyless_function() {
    let stmts = parse_ok("intrinsic class Foo { function bar():Void; }\n");
    assert_eq!(stmts.len(), 1);
    match &stmts[0].value {
        StatementKind::IntrinsicClass { name, members, .. } => {
            assert_eq!(name.value, "Foo");
            assert_eq!(members.len(), 1);
            match &members[0].0.value {
                ClassMember::Function(f) => {
                    assert!(f.body.is_empty());
                    assert_eq!(
                        f.signature.name.as_ref().map(|n| n.value.as_str()),
                        Some("bar")
                    );
                }
                ClassMember::Variable(other) => {
                    panic!("expected function member, got {other:?}")
                }
            }
        }
        other => panic!("expected IntrinsicClass, got {other:?}"),
    }
}

#[test]
fn parses_intrinsic_member_attribute() {
    let stmts = parse_ok("class Foo { intrinsic function bar():Void {} }\n");
    match &stmts[0].value {
        StatementKind::Class { members, .. } => {
            assert!(members[0].1.contains_key(&ClassMemberAttribute::Intrinsic));
        }
        other => panic!("expected Class, got {other:?}"),
    }
}

#[test]
fn parses_timeline_handlers() {
    let stmts = parse_ok("onClipEvent(enterFrame) { trace(1); }\n");
    match &stmts[0].value {
        StatementKind::TimelineHandler {
            clip_event, event, ..
        } => {
            assert!(*clip_event);
            assert_eq!(event.value, "enterFrame");
        }
        other => panic!("expected TimelineHandler, got {other:?}"),
    }
    let stmts = parse_ok("on(release) { trace(2); }\n");
    match &stmts[0].value {
        StatementKind::TimelineHandler {
            clip_event, event, ..
        } => {
            assert!(!*clip_event);
            assert_eq!(event.value, "release");
        }
        other => panic!("expected TimelineHandler, got {other:?}"),
    }
}

#[test]
fn timeline_handler_non_identifier_event_is_loud_error() {
    let result = ash_as2::parse_document("on(keyPress == 1) { trace(1); }\n", FileId::new(0), None);
    assert!(result.is_err(), "non-identifier event must be rejected");
}

#[test]
fn unknown_include_directive_is_error() {
    let result = ash_as2::parse_document("#foo \"x\"\n", FileId::new(0), None);
    assert!(result.is_err());
}

#[test]
fn broken_statement_recovers_with_diagnostics() {
    let src = "var x = ;\nvar y = 1;\n";
    let result = ash_as2::parse_document(src, FileId::new(0), None);
    let diags = result.expect_err("broken statement must produce diagnostics");
    assert!(!diags.is_empty());
    assert!(diags.iter().any(|d| d.message.contains("expected")));
}

#[test]
fn parses_slice6_forms() {
    let expr_of = |src: &str| match &parse_ok(src)[0].value {
        StatementKind::Expr(e) => e.value.clone(),
        other => panic!("expected Expr stmt, got {other:?}"),
    };
    assert!(matches!(
        expr_of("a?.b;\n"),
        ExprKind::NullConditional { .. }
    ));
    assert!(matches!(expr_of("a..b;\n"), ExprKind::Descendants { .. }));
    assert!(matches!(expr_of("a.(b);\n"), ExprKind::Filter { .. }));
    assert!(matches!(expr_of("a.<b, *>;\n"), ExprKind::ApplyType { .. }));
    for (src, want) in [
        ("a in b;\n", BinaryOperator::In),
        ("a as b;\n", BinaryOperator::As),
        ("a is b;\n", BinaryOperator::Is),
        ("a ?? b;\n", BinaryOperator::NullCoalesce),
    ] {
        assert!(
            matches!(expr_of(src), ExprKind::BinaryOperator(op, ..) if op == want),
            "{src} did not parse as {want:?}"
        );
    }
}
