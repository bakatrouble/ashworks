// SPDX-License-Identifier: LGPL-3.0-or-later
//! Flash locals (`FinalProcessLocalData`,
//! `SourceGeneratorLocalData`), `CodeFormatting`, `NamespaceItem`
//! core, `ParenthesisItem`, and the `GraphTargetItem`
//! `getNeededSources` / recursive-visit / `toSource` defaults
//! with a recording `SourceGenerator`.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::parser::script::namespace_item::NamespaceItem;
use ffdec_lib::flash::base_local_data::BaseLocalData;
use ffdec_lib::flash::final_process_local_data::FinalProcessLocalData;
use ffdec_lib::flash::helpers::code_formatting::CodeFormatting;
use ffdec_lib::flash::source_generator_local_data::SourceGeneratorLocalData;
use ffdec_lib::graph::compilation_exception::CompilationException;
use ffdec_lib::graph::dotted_chain::DottedChain;
use ffdec_lib::graph::graph_source::GraphSource;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;
use ffdec_lib::graph::graph_source_item_pos::GraphSourceItemPos;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use ffdec_lib::graph::model::duplicate_item::DuplicateItem;
use ffdec_lib::graph::model::empty_command::EmptyCommand;
use ffdec_lib::graph::model::parenthesis_item::ParenthesisItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::true_item::TrueItem;
use ffdec_lib::graph::source_generator::{GeneratedSource, SourceGenerator};
use ffdec_lib::graph::translate_stack::TranslateStack;

/// Minimal `GraphSourceItem` stub with a configurable line.
#[derive(Debug)]
struct StubItem {
    line: i32,
}

impl StubItem {
    fn rc(line: i32) -> Rc<dyn GraphSourceItem> {
        Rc::new(Self { line })
    }
}

impl GraphSourceItem for StubItem {
    fn source_as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn translate(
        &self,
        _local_data: &mut dyn BaseLocalData,
        _stack: &mut TranslateStack,
        _output: &mut Vec<ffdec_lib::graph::item_arena::ItemId>,
        _static_operation: i32,
        _path: &str,
    ) {
    }
    fn get_stack_pop_count(&self, _local_data: &dyn BaseLocalData, _stack: &TranslateStack) -> i32 {
        0
    }
    fn get_stack_push_count(
        &self,
        _local_data: &dyn BaseLocalData,
        _stack: &TranslateStack,
    ) -> i32 {
        0
    }
    fn get_file_offset(&self) -> i64 {
        0
    }
    fn is_jump(&self) -> bool {
        false
    }
    fn is_branch(&self) -> bool {
        false
    }
    fn is_exit(&self) -> bool {
        false
    }
    fn get_address(&self) -> i64 {
        0
    }
    fn get_line_offset(&self) -> i64 {
        0
    }
    fn get_branches(&self, _code: &dyn GraphSource) -> Vec<i32> {
        Vec::new()
    }
    fn is_ignored(&self) -> bool {
        false
    }
    fn set_ignored(&self, _ignored: bool, _pos: i32) {}
    fn is_deobfuscate_pop(&self) -> bool {
        false
    }
    fn get_line(&self) -> i32 {
        self.line
    }
    fn get_file(&self) -> String {
        String::new()
    }
    fn get_bytes_length(&self) -> i32 {
        1
    }
    fn get_virtual_address(&self) -> i64 {
        0
    }
    fn set_virtual_address(&self, _virtual_address: i64) {}
}

/// `SourceGenerator` stub recording discard-value calls.
#[derive(Debug, Default)]
struct RecordingGenerator {
    discard_calls: usize,
    stub: Option<Rc<dyn GraphSourceItem>>,
}

macro_rules! gen_empty {
    ($name:ident, $item:ty) => {
        fn $name(
            &mut self,
            _local_data: &mut SourceGeneratorLocalData,
            _item: &$item,
        ) -> Result<GeneratedSource, CompilationException> {
            Ok(Vec::new())
        }
    };
}

impl SourceGenerator for RecordingGenerator {
    gen_empty!(generate_push, PushItem);
    gen_empty!(generate_pop, ffdec_lib::graph::model::pop_item::PopItem);
    gen_empty!(generate_true, TrueItem);
    gen_empty!(
        generate_false,
        ffdec_lib::graph::model::false_item::FalseItem
    );
    gen_empty!(generate_and, ffdec_lib::graph::model::and_or_items::AndItem);
    gen_empty!(generate_or, ffdec_lib::graph::model::and_or_items::OrItem);
    gen_empty!(generate_if, ffdec_lib::graph::model::if_item::IfItem);
    gen_empty!(
        generate_ternar,
        ffdec_lib::graph::model::ternar_op_item::TernarOpItem
    );
    gen_empty!(
        generate_while,
        ffdec_lib::graph::model::while_item::WhileItem
    );
    gen_empty!(
        generate_do_while,
        ffdec_lib::graph::model::dowhile_item::DoWhileItem
    );
    gen_empty!(generate_for, ffdec_lib::graph::model::for_item::ForItem);
    gen_empty!(
        generate_switch,
        ffdec_lib::graph::model::switch_item::SwitchItem
    );
    gen_empty!(generate_not, ffdec_lib::graph::model::not_item::NotItem);
    gen_empty!(generate_duplicate, DuplicateItem);
    gen_empty!(
        generate_break,
        ffdec_lib::graph::model::break_item::BreakItem
    );
    gen_empty!(
        generate_continue,
        ffdec_lib::graph::model::continue_item::ContinueItem
    );
    gen_empty!(generate_type, ffdec_lib::graph::type_item::TypeItem);
    gen_empty!(generate_swap, ffdec_lib::graph::model::swap_item::SwapItem);
    fn generate_commands(
        &mut self,
        _local_data: &mut SourceGeneratorLocalData,
        _commands: &[ffdec_lib::graph::item_arena::ItemId],
    ) -> Result<GeneratedSource, CompilationException> {
        Ok(Vec::new())
    }
    fn generate_comma(
        &mut self,
        _local_data: &mut SourceGeneratorLocalData,
        _item: &ffdec_lib::graph::model::comma_expression_item::CommaExpressionItem,
        _with_return_value: bool,
    ) -> Result<GeneratedSource, CompilationException> {
        Ok(Vec::new())
    }
    fn generate_discard_value(
        &mut self,
        _local_data: &mut SourceGeneratorLocalData,
        _item: ffdec_lib::graph::item_arena::ItemId,
    ) -> Result<GeneratedSource, CompilationException> {
        self.discard_calls += 1;
        match &self.stub {
            Some(stub) => Ok(vec![ffdec_lib::graph::unit_arena::alloc_source_current(
                stub.clone(),
            )]),
            None => Ok(Vec::new()),
        }
    }
}

fn local_data() -> SourceGeneratorLocalData {
    SourceGeneratorLocalData::new(HashMap::new(), None, None, None)
}

#[test]
fn final_process_local_data_register_usage() {
    let mut data = FinalProcessLocalData::new(Vec::new());
    assert!(data.get_register_usage(10).is_empty());
    let mut expected = ffdec_lib::graph::fast_hasher::fast_hash_set();
    expected.insert(20);
    expected.insert(21);
    data.register_usage.insert(10, expected.clone());
    assert_eq!(data.get_register_usage(10), expected);
    assert!(data.get_register_usage(99).is_empty());
}

#[test]
fn source_generator_local_data_defaults_and_full_class() {
    let mut data = local_data();
    assert_eq!(data.finally_register, -1);
    assert_eq!(data.activation_reg, 0);
    assert!(data.pkg.is_top_level());
    data.pkg = DottedChain::from_parts(&["com", "example"]);
    data.current_class_base_name = Some("Foo".to_string());
    assert_eq!(data.get_full_class(), "com.example.Foo");

    let body = ash_abc_core::structured::MethodBody {
        method: 0,
        max_stack: 0,
        max_locals: 0,
        init_scope_depth: 0,
        max_scope_depth: 0,
        code: Vec::new(),
        exceptions: Vec::new(),
        traits: Vec::new(),
    };
    assert!(data.get_trait_usages(&body).is_none());
    data.set_trait_usages(body.clone(), vec![3, 4]);
    assert_eq!(data.get_trait_usages(&body), Some(&vec![3, 4]));
    data.set_trait_usages(body.clone(), vec![5]);
    assert_eq!(data.get_trait_usages(&body), Some(&vec![5]));
    assert_eq!(data.trait_usages.len(), 1);
}

#[test]
fn code_formatting_defaults() {
    let fmt = CodeFormatting::new();
    assert_eq!(fmt.new_line_chars, "\r\n");
    assert_eq!(fmt.indent_string, "   ");
    assert!(fmt.begin_block_on_new_line);
    assert!(!fmt.space_before_parentheses_if_parentheses);
    assert!(!fmt.space_around_operators_assignment_operators);
    assert!(!fmt.space_before_array_access_brackets);
}

#[test]
fn namespace_item_core() {
    let a = NamespaceItem::from_name("com.example", 8, 12);
    let b = NamespaceItem::new(DottedChain::parse_with_suffix(Some("com.example")), 8, 99);
    assert_eq!(a, b);
    assert_ne!(a.kind, 0);
    let c = NamespaceItem::new(DottedChain::parse_with_suffix(Some("com.example")), 1, 12);
    assert_ne!(a, c);
    assert!(!a.is_resolved());
    assert_eq!(a.ns_index(), -1);
    assert!(NamespaceItem::from_ns_index(4).is_resolved());
    assert_eq!(NamespaceItem::java_hash_code(), 7);
}

#[test]
fn parenthesis_item_prints_and_delegates() {
    let item = ParenthesisItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(TrueItem::new(None, None, None))),
    );
    assert!(item.has_return_value());

    let mut ld = local_data();
    let mut generator = RecordingGenerator::default();
    let out = item.to_source(&mut ld, &mut generator).expect("to_source");
    assert!(out.is_empty());
    assert_eq!(generator.discard_calls, 0);
}

#[test]
fn get_needed_sources_walks_value_and_more_src() {
    let stub = StubItem::rc(7);
    let inner = TrueItem::new(
        None,
        Some(ffdec_lib::graph::unit_arena::alloc_source_current(
            stub.clone(),
        )),
        None,
    );
    let mut push = PushItem::new(ffdec_lib::graph::item_arena::alloc_current(Box::new(inner)));
    push.set_pos(3);
    let needed = push.get_needed_sources();
    // src copied from value + value's own entry (pos default 0).
    assert_eq!(needed.len(), 2);
    assert_eq!(needed[0].pos, 3);
    assert_eq!(needed[0].item.get_line(), 7);

    push.get_more_src().push(GraphSourceItemPos::new(
        ffdec_lib::graph::unit_arena::alloc_source_current(StubItem::rc(9)),
        5,
    ));
    let needed = push.get_needed_sources();
    assert_eq!(needed.len(), 3);
    assert_eq!(needed[1].pos, 5);
    assert_eq!(needed[1].item.get_line(), 9);
}

struct TagVisitor {
    tags: Vec<&'static str>,
}

impl GraphTargetVisitorInterface for TagVisitor {
    fn visit(&mut self, item: ffdec_lib::graph::item_arena::ItemId) -> bool {
        let item_rc = ffdec_lib::graph::unit_arena::must_rc(item);
        let item = &**item_rc;
        let tag = if item.as_any().downcast_ref::<PushItem>().is_some() {
            "push"
        } else if item.as_any().downcast_ref::<TrueItem>().is_some() {
            "true"
        } else if item.as_any().downcast_ref::<DuplicateItem>().is_some() {
            "dup"
        } else if item.as_any().downcast_ref::<ParenthesisItem>().is_some() {
            "paren"
        } else {
            "other"
        };
        self.tags.push(tag);
        true
    }
}

#[test]
fn visit_recursively_and_all_sub_items() {
    let item = ParenthesisItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(PushItem::new(
            ffdec_lib::graph::item_arena::alloc_current(Box::new(TrueItem::new(None, None, None))),
        ))),
    );
    let mut visitor = TagVisitor { tags: Vec::new() };
    item.visit_recursively(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(item.arena_copy())),
        &mut visitor,
    );
    assert_eq!(visitor.tags, vec!["push", "true"]);

    let subs = item.get_all_sub_items_recursively();
    assert_eq!(subs.len(), 2);

    // DuplicateItem Java visit() is empty: its value is not visited.
    let dup = ParenthesisItem::new(
        None,
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(Box::new(DuplicateItem::new(
            None,
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(Box::new(TrueItem::new(None, None, None))),
            0,
        ))),
    );
    let mut visitor = TagVisitor { tags: Vec::new() };
    dup.visit_recursively(
        ffdec_lib::graph::item_arena::alloc_current(Box::new(dup.arena_copy())),
        &mut visitor,
    );
    assert_eq!(visitor.tags, vec!["dup"]);
}

#[test]
fn to_source_ignore_return_value_discards_only_when_returning() {
    let mut ld = local_data();
    let mut generator = RecordingGenerator {
        discard_calls: 0,
        stub: Some(StubItem::rc(1)),
    };
    let t = TrueItem::new(None, None, None);
    let t_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(t.arena_copy()));
    let out = t
        .to_source_ignore_return_value(t_id, &mut ld, &mut generator)
        .expect("discard");
    assert_eq!(generator.discard_calls, 1);
    assert_eq!(out.len(), 1);

    let empty = EmptyCommand::new(None);
    let empty_id = ffdec_lib::graph::item_arena::alloc_current(Box::new(empty.arena_copy()));
    let out = empty
        .to_source_ignore_return_value(empty_id, &mut ld, &mut generator)
        .expect("no return value");
    assert!(out.is_empty());
    assert_eq!(generator.discard_calls, 1);
}
