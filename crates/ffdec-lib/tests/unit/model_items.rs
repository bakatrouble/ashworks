// SPDX-License-Identifier: LGPL-3.0-or-later
//! Model-item tests with expectations from the Java sources
//! (`graph/model/*Item.java`, `graph/TypeItem.java`, ...).

use ash_ast::as2::ast::BinaryOperator;
use ash_ast::as3::ast::UnOp;
use ffdec_lib::flash::EcmaValue;
use ffdec_lib::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_ADDITIVE};
use ffdec_lib::graph::item_arena::ItemId;
use ffdec_lib::graph::item_arena::alloc_current;
use ffdec_lib::graph::item_arena::current_arena;
use ffdec_lib::graph::item_arena::id_from_box;
use ffdec_lib::graph::item_arena::open_unit;
use ffdec_lib::graph::model::any_item::AnyItem;
use ffdec_lib::graph::model::binary_op::BinaryOp;
use ffdec_lib::graph::model::binary_op_item::BinaryOpItemBase;
use ffdec_lib::graph::model::binary_op_item::BinaryOpItemBaseArgs;
use ffdec_lib::graph::model::comment_item::CommentItem;
use ffdec_lib::graph::model::doc_comment_item::DocCommentItem;
use ffdec_lib::graph::model::empty_command::EmptyCommand;
use ffdec_lib::graph::model::false_item::FalseItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::integer_value_type_item::IntegerValueTypeItem;
use ffdec_lib::graph::model::label_item::LabelItem;
use ffdec_lib::graph::model::local_data::LocalData;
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

fn id(boxed: Box<dyn GraphTargetItem>) -> ItemId {
    ensure_unit();
    id_from_box(boxed).expect("unit arena installed")
}

fn render(item: &dyn GraphTargetItem) -> String {
    let writer = item.tokens(&LocalData::empty()).render_as3();
    writer.clone()
}

#[test]
fn true_false_items() {
    let t = TrueItem::new(None, None, None);
    let f = FalseItem::new(None, None, None);
    assert_eq!(render(&t), "true");
    assert_eq!(render(&f), "false");
    assert!(t.is_simple_value());
    assert!(t.is_compile_time());
    assert_eq!(t.get_result(), Some(EcmaValue::Bool(true)));
    assert_eq!(f.get_result(), Some(EcmaValue::Bool(false)));
    assert_eq!(
        t.return_type(alloc_current(Box::new(t.arena_copy())))
            .to_string_via_append(),
        "Boolean"
    );
    // Java equals: same-class instances are equal.
    assert!(t.item_equals(&std::rc::Rc::new(
        Box::new(TrueItem::new(None, None, None)) as Box<dyn GraphTargetItem>
    )));
    assert!(!t.item_equals(&std::rc::Rc::new(
        Box::new(f.arena_copy()) as Box<dyn GraphTargetItem>
    )));
    // Java invert: TrueItem -> FalseItem (dialect/src carried).
    let inverted = LogicalOpItem::invert(&t, None, alloc_current(Box::new(t.arena_copy())));
    assert_eq!(render(&**must_rc(inverted)), "false");
    let inverted_back = GraphTargetItem::invert(&f, None, alloc_current(Box::new(f.arena_copy())));
    assert_eq!(render(&**must_rc(inverted_back)), "true");
}

trait ToStringViaAppend {
    fn to_string_via_append(&self) -> String;
}

impl ToStringViaAppend for ItemId {
    fn to_string_via_append(&self) -> String {
        render(&**must_rc(*self))
    }
}

impl ToStringViaAppend for Box<dyn GraphTargetItem> {
    fn to_string_via_append(&self) -> String {
        render(self.as_ref())
    }
}

#[test]
fn integer_value_item() {
    let item = IntegerValueItem::new(None, None, None, 42);
    assert_eq!(render(&item), "42");
    assert!(item.is_compile_time());
    assert_eq!(item.get_result(), Some(EcmaValue::Number(42.0)));
    assert_eq!(item.int_value(), 42);
    assert_eq!(item.hash_code(), 83 * 3 + 42);
    assert!(item.item_equals(&std::rc::Rc::new(
        Box::new(IntegerValueItem::new(None, None, None, 42)) as Box<dyn GraphTargetItem>
    )));
    assert!(!item.item_equals(&std::rc::Rc::new(
        Box::new(IntegerValueItem::new(None, None, None, 1)) as Box<dyn GraphTargetItem>
    )));
}

#[test]
fn any_empty_label_items() {
    assert_eq!(render(&AnyItem::new()), "\u{00a7}\u{00a7}any()");
    assert!(AnyItem::new().has_return_value());
    let empty = EmptyCommand::new(None);
    assert_eq!(render(&empty), "");
    assert!(!empty.has_return_value());
    let label = LabelItem::new(None, None, None, "loop1");
    assert_eq!(render(&label), "loop1:;");
    assert!(!label.needs_semicolon());
    assert!(!label.has_return_value());
}

#[test]
fn comment_items() {
    let one = CommentItem::new("hello");
    assert_eq!(render(&one), "// hello;");
    let two = CommentItem::from_lines(vec![Some("a".to_string()), Some("b".to_string())]);
    let text = render(&two);
    // Formatting-only diff (quote! templates): block
    // comments now open/close on their own lines.
    assert!(text.starts_with("/*"), "got: {text}");
    assert!(text.ends_with("*/;"), "got: {text}");
    let doc = DocCommentItem::new("docs");
    let text = render(&doc);
    assert!(text.starts_with("/**"), "got: {text}");
    assert!(text.contains("* docs"), "got: {text}");
    assert!(text.contains("*/"), "got: {text}");
}

#[test]
fn binary_op_item_parentheses() {
    // Java BinaryOpItem.appendTo: left wraps when leftPrec > prec,
    // right wraps when rightPrec >= prec (NOPRECEDENCE exempt).
    let left = Box::new(IntegerValueItem::new(None, None, None, 1));
    let right = Box::new(IntegerValueItem::new(None, None, None, 2));
    let add = BinaryOpItemBase::new(BinaryOpItemBaseArgs {
        dialect: None,
        instruction: None,
        line_start_item: None,
        precedence: PRECEDENCE_ADDITIVE,
        left_side: id(left),
        right_side: id(right),
        operator: BinaryOperator::Add,
        coerce_left: None,
        coerce_right: None,
    });
    assert_eq!(render(&add), "1 + 2");
    assert_eq!(add.get_operator(), BinaryOperator::Add);
    assert!(add.has_return_value());
    assert!(add.is_compile_time());

    // Higher-prec left (primary 0 < additive 4? precedence numbers:
    // lower binds tighter in this scheme; Java wraps when prec >
    // own). Build a low-precedence (comma=16) left operand inside
    // an additive op: 16 > 4 so it wraps.
    let inner_left = InferenceBox::boxed_binary(16, BinaryOperator::Sub, 3, 4);
    let outer = BinaryOpItemBase::new(BinaryOpItemBaseArgs {
        dialect: None,
        instruction: None,
        line_start_item: None,
        precedence: PRECEDENCE_ADDITIVE,
        left_side: id(inner_left),
        right_side: id(Box::new(IntegerValueItem::new(None, None, None, 5))),
        operator: BinaryOperator::Add,
        coerce_left: None,
        coerce_right: None,
    });
    assert_eq!(render(&outer), "(3 - 4) + 5");

    // Right-assoc wrap: right precedence == own wraps (>=).
    let outer_r = BinaryOpItemBase::new(BinaryOpItemBaseArgs {
        dialect: None,
        instruction: None,
        line_start_item: None,
        precedence: PRECEDENCE_ADDITIVE,
        left_side: id(Box::new(IntegerValueItem::new(None, None, None, 1))),
        right_side: id(InferenceBox::boxed_binary(
            PRECEDENCE_ADDITIVE,
            BinaryOperator::Add,
            2,
            3,
        )),
        operator: BinaryOperator::Add,
        coerce_left: None,
        coerce_right: None,
    });
    assert_eq!(render(&outer_r), "1 + (2 + 3)");
}

struct InferenceBox;

impl InferenceBox {
    fn boxed_binary(
        precedence: i32,
        operator: BinaryOperator,
        left: i32,
        right: i32,
    ) -> Box<dyn GraphTargetItem> {
        Box::new(BinaryOpItemBase::new(BinaryOpItemBaseArgs {
            dialect: None,
            instruction: None,
            line_start_item: None,
            precedence,
            left_side: id(Box::new(IntegerValueItem::new(None, None, None, left))),
            right_side: id(Box::new(IntegerValueItem::new(None, None, None, right))),
            operator,
            coerce_left: None,
            coerce_right: None,
        }))
    }
}

#[test]
fn unary_op_item_append() {
    let item = UnaryOpItemBase::new(
        None,
        None,
        None,
        2,
        (Some(Box::new(IntegerValueItem::new(None, None, None, 5)))).map(|b| alloc_current(b)),
        UnOp::Neg,
        None,
    );
    assert_eq!(render(&item), "-5");
    assert_eq!(GraphTargetItem::get_precedence(&item), 2);
    assert!(item.get_value().is_some());
    let no_value = UnaryOpItemBase::new(
        None,
        None,
        None,
        2,
        (None).map(alloc_current),
        UnOp::Neg,
        None,
    );
    assert_eq!(render(&no_value), "-null");
    assert!(!no_value.is_compile_time());
}

#[test]
fn type_item_basics() {
    assert_eq!(TypeItem::boolean().to_string(), "Boolean");
    assert_eq!(TypeItem::unknown().to_string(), "--UNKNOWN--");
    let t = TypeItem::from_name(Some("com.example.Foo#1"));
    assert_eq!(t.full_type_name.get_last(), "Foo");
    assert_eq!(t.full_type_name.get_last_namespace_suffix(), "#1");
    assert!(t.has_return_value());
    assert_eq!(render(&t), "Foo");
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
