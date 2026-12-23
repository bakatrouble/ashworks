// SPDX-License-Identifier: LGPL-3.0-or-later
//! Model-item tests with expectations from the Java sources
//! (`graph/model/*Item.java`, `graph/TypeItem.java`, ...).

use ash_ast::as2::ast::BinaryOperator;
use ash_ast::as3::ast::UnOp;
use ffdec_lib::flash::EcmaValue;
use ffdec_lib::graph::graph_target_item::PRECEDENCE_ADDITIVE;
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::item_enum::GraphItem;
use ffdec_lib::graph::model::any_item::AnyItem;
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::binary_op_item::BinaryOpItemBase;
use ffdec_lib::graph::model::binary_op_item::BinaryOpItemBaseInputs;
use ffdec_lib::graph::model::comment_item::CommentItem;
use ffdec_lib::graph::model::doc_comment_item::DocCommentItem;
use ffdec_lib::graph::model::empty_command::EmptyCommand;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::integer_value_type_item::IntegerValueTypeItem;
use ffdec_lib::graph::model::label_item::LabelItem;
use ffdec_lib::graph::model::local_data::{RenderState, SharedContext};
use ffdec_lib::graph::model::logical_op_item::LogicalOpItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::model::unary_op::UnaryOp;
use ffdec_lib::graph::model::unary_op_item::UnaryOpItemBase;
use ffdec_lib::graph::simple_value::SimpleValue;
use ffdec_lib::graph::type_item::TypeItem;
use ffdec_lib::graph::unit_arena::must_rc;

fn ensure_unit() {
    if current_arena().is_none() {
        let (_arena, guard) = open_unit();
        std::mem::forget(guard);
    }
}

fn id(boxed: GraphItem) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn render(item: &GraphItem) -> String {
    let writer = item
        .tokens(&SharedContext::empty(), &RenderState::new())
        .render_as3();
    writer.clone()
}

#[test]
fn true_false_items() {
    let t = TrueItem::new(None, None, None);
    let f = FalseItem::new(None, None, None);
    assert_eq!(render(&GraphItem::from(t.arena_copy())), "true");
    assert_eq!(render(&GraphItem::from(f.arena_copy())), "false");
    assert!(t.is_simple_value());
    assert!(GraphItem::from(t.arena_copy()).is_compile_time());
    assert_eq!(
        GraphItem::from(t.arena_copy()).get_result(),
        Some(EcmaValue::Bool(true))
    );
    assert_eq!(
        GraphItem::from(f.arena_copy()).get_result(),
        Some(EcmaValue::Bool(false))
    );
    assert_eq!(
        GraphItem::from(t.arena_copy())
            .return_type(alloc_current(Box::new(t.arena_copy())))
            .to_string_via_append(),
        "Boolean"
    );
    // Java equals: same-class instances are equal.
    assert!(
        GraphItem::from(t.arena_copy()).item_equals(&std::rc::Rc::new(GraphItem::from(
            TrueItem::new(None, None, None)
        )))
    );
    assert!(
        !GraphItem::from(t.arena_copy())
            .item_equals(&std::rc::Rc::new(GraphItem::from(f.arena_copy())))
    );
    // Java invert: TrueItem -> FalseItem (dialect/src carried).
    let inverted = LogicalOpItem::invert(&t, None, alloc_current(Box::new(t.arena_copy())));
    assert_eq!(render(&must_rc(inverted)), "false");
    let inverted_back = f.invert(None, alloc_current(Box::new(f.arena_copy())));
    assert_eq!(render(&must_rc(inverted_back)), "true");
}

trait ToStringViaAppend {
    fn to_string_via_append(&self) -> String;
}

impl ToStringViaAppend for ItemId {
    fn to_string_via_append(&self) -> String {
        render(&must_rc(*self))
    }
}

impl ToStringViaAppend for GraphItem {
    fn to_string_via_append(&self) -> String {
        render(self)
    }
}

#[test]
fn integer_value_item() {
    let item = IntegerValueItem::new(None, None, None, 42);
    assert_eq!(render(&GraphItem::from(item.arena_copy())), "42");
    assert!(GraphItem::from(item.arena_copy()).is_compile_time());
    assert_eq!(
        GraphItem::from(item.arena_copy()).get_result(),
        Some(EcmaValue::Number(42.0))
    );
    assert_eq!(item.int_value(), 42);
    assert_eq!(item.hash_code(), 83 * 3 + 42);
    assert!(
        GraphItem::from(item.arena_copy()).item_equals(&std::rc::Rc::new(GraphItem::from(
            IntegerValueItem::new(None, None, None, 42)
        )))
    );
    assert!(
        !GraphItem::from(item.arena_copy()).item_equals(&std::rc::Rc::new(GraphItem::from(
            IntegerValueItem::new(None, None, None, 1)
        )))
    );
}

#[test]
fn any_empty_label_items() {
    assert_eq!(
        render(&GraphItem::from(AnyItem::new())),
        "\u{00a7}\u{00a7}any()"
    );
    assert!(GraphItem::from(AnyItem::new()).has_return_value());
    let empty = EmptyCommand::new(None);
    assert_eq!(render(&GraphItem::from(empty.arena_copy())), "");
    assert!(!GraphItem::from(empty.arena_copy()).has_return_value());
    let label = LabelItem::new(None, None, None, "loop1");
    assert_eq!(render(&GraphItem::from(label.arena_copy())), "loop1:;");
    assert!(!GraphItem::from(label.arena_copy()).needs_semicolon());
    assert!(!GraphItem::from(label.arena_copy()).has_return_value());
}

#[test]
fn comment_items() {
    let one = CommentItem::new("hello");
    assert_eq!(render(&GraphItem::from(one.arena_copy())), "// hello;");
    let two = CommentItem::from_lines(vec![Some("a".to_string()), Some("b".to_string())]);
    let text = render(&GraphItem::from(two.arena_copy()));
    // Formatting-only diff (quote! templates): block
    // comments now open/close on their own lines.
    assert!(text.starts_with("/*"), "got: {text}");
    assert!(text.ends_with("*/;"), "got: {text}");
    let doc = DocCommentItem::new("docs");
    let text = render(&GraphItem::from(doc.arena_copy()));
    assert!(text.starts_with("/**"), "got: {text}");
    assert!(text.contains("* docs"), "got: {text}");
    assert!(text.contains("*/"), "got: {text}");
}

#[test]
fn binary_op_item_parentheses() {
    // Java BinaryOpItem.appendTo: left wraps when leftPrec > prec,
    // right wraps when rightPrec >= prec (NOPRECEDENCE exempt).
    let left = GraphItem::from(IntegerValueItem::new(None, None, None, 1));
    let right = Box::new(IntegerValueItem::new(None, None, None, 2));
    let add = BinaryOpItemBase::new(
        None,
        &BinaryOpItemBaseInputs {
            dialect: None,
            instruction: None,
            line_start_item: None,
            precedence: PRECEDENCE_ADDITIVE,
            left_side: id(left),
            right_side: id(GraphItem::from(right.arena_copy())),
            operator: BinaryOperator::Add,
            coerce_left: None,
        },
    );
    assert_eq!(render(&GraphItem::from(add.arena_copy())), "1 + 2");
    assert_eq!(add.get_operator(), BinaryOperator::Add);
    assert!(GraphItem::from(add.arena_copy()).has_return_value());
    assert!(GraphItem::from(add.arena_copy()).is_compile_time());

    // Higher-prec left (primary 0 < additive 4? precedence numbers:
    // lower binds tighter in this scheme; Java wraps when prec >
    // own). Build a low-precedence (comma=16) left operand inside
    // an additive op: 16 > 4 so it wraps.
    let inner_left = InferenceBox::boxed_binary(16, BinaryOperator::Sub, 3, 4);
    let outer = BinaryOpItemBase::new(
        None,
        &BinaryOpItemBaseInputs {
            dialect: None,
            instruction: None,
            line_start_item: None,
            precedence: PRECEDENCE_ADDITIVE,
            left_side: id(inner_left),
            right_side: id(GraphItem::from(IntegerValueItem::new(None, None, None, 5))),
            operator: BinaryOperator::Add,
            coerce_left: None,
        },
    );
    assert_eq!(render(&GraphItem::from(outer.arena_copy())), "(3 - 4) + 5");

    // Right-assoc wrap: right precedence == own wraps (>=).
    let outer_r = BinaryOpItemBase::new(
        None,
        &BinaryOpItemBaseInputs {
            dialect: None,
            instruction: None,
            line_start_item: None,
            precedence: PRECEDENCE_ADDITIVE,
            left_side: id(GraphItem::from(IntegerValueItem::new(None, None, None, 1))),
            right_side: id(InferenceBox::boxed_binary(
                PRECEDENCE_ADDITIVE,
                BinaryOperator::Add,
                2,
                3,
            )),
            operator: BinaryOperator::Add,
            coerce_left: None,
        },
    );
    assert_eq!(
        render(&GraphItem::from(outer_r.arena_copy())),
        "1 + (2 + 3)"
    );
}

struct InferenceBox;

impl InferenceBox {
    fn boxed_binary(precedence: i32, operator: BinaryOperator, left: i32, right: i32) -> GraphItem {
        GraphItem::from(BinaryOpItemBase::new(
            None,
            &BinaryOpItemBaseInputs {
                dialect: None,
                instruction: None,
                line_start_item: None,
                precedence,
                left_side: id(GraphItem::from(IntegerValueItem::new(
                    None, None, None, left,
                ))),
                right_side: id(GraphItem::from(IntegerValueItem::new(
                    None, None, None, right,
                ))),
                operator,
                coerce_left: None,
            },
        ))
    }
}

#[test]
fn unary_op_item_append() {
    let item = UnaryOpItemBase::new(
        None,
        None,
        None,
        2,
        Some(alloc_current(GraphItem::from(IntegerValueItem::new(
            None, None, None, 5,
        )))),
        UnOp::Neg,
        None,
    );
    assert_eq!(render(&GraphItem::from(item.arena_copy())), "-5");
    assert_eq!(item.get_precedence(), 2);
    assert!(item.get_value().is_some());
    let no_value = UnaryOpItemBase::new(None, None, None, 2, None, UnOp::Neg, None);
    assert_eq!(render(&GraphItem::from(no_value.arena_copy())), "-null");
    assert!(!GraphItem::from(no_value.arena_copy()).is_compile_time());
}

#[test]
fn type_item_basics() {
    assert_eq!(TypeItem::boolean().to_string(), "Boolean");
    assert_eq!(TypeItem::unknown().to_string(), "--UNKNOWN--");
    let t = TypeItem::from_name(Some("com.example.Foo#1"));
    assert_eq!(t.full_type_name.get_last(), "Foo");
    assert_eq!(t.full_type_name.get_last_namespace_suffix(), "#1");
    assert!(GraphItem::from(t.arena_copy()).has_return_value());
    assert_eq!(render(&GraphItem::from(t.arena_copy())), "Foo");
    assert!(t.type_eq(&TypeItem::from_name(Some("com.example.Foo#1"))));
    assert!(!t.type_eq(&TypeItem::from_name(Some("com.example.Bar#1"))));
    let unbounded_id = TypeItem::unbounded_boxed();
    assert_eq!(
        must_rc(unbounded_id)
            .return_type(unbounded_id)
            .to_string_via_append(),
        "*"
    );
}
