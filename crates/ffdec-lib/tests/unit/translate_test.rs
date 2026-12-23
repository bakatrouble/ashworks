// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tests: `Graph.translate` end-to-end over
//! the stub source (first pass throws `SecondPassException`
//! carrying the first-pass result; second pass completes and
//! `processScriptEnd` strips the trailing script end), plus
//! `graphToString`.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::graph::model::local_data::LocalDataParts;
use ffdec_lib::graph::model::true_item::TrueItem;

use crate::graph_test::{StubCode, StubInsn};
use ffdec_lib::graph::graph::graph_to_string::graph_to_tokens;
use ffdec_lib::graph::graph::init;
use ffdec_lib::graph::graph::new_graph_context;
use ffdec_lib::graph::graph::translate::translate;
use ffdec_lib::graph::item_arena::alloc_current;

#[test]
fn translate_first_pass_throws_second_pass_exception() {
    let code = StubCode::rc(vec![StubInsn::nop(), StubInsn::nop(), StubInsn::exit()]);
    let mut graph = new_graph_context(None, Some(code), Vec::new(), 0);
    let base = BaseLocalDataBase::new();
    init(&mut graph, &base);
    let local_data: Rc<RefCell<dyn BaseLocalData>> =
        Rc::new(RefCell::new(BaseLocalDataBase::new()));

    let result = translate(&mut graph, &local_data, 0, None);
    let Err(exception) = result else {
        panic!("first pass must throw SecondPassException");
    };
    let (data, first_pass) = exception.into_parts();
    assert!(data.switch_cases.is_empty());
    let first_pass = first_pass.expect("first-pass result carried");
    assert!(
        first_pass
            .iter()
            .any(|item| matches!(item, ffdec_lib::ir::Stmt::ScriptEnd(_))),
        "first-pass result ends with ScriptEnd before processScriptEnd"
    );

    // Second pass with the prepared data completes; the
    // trailing script end is stripped by processScriptEnd
    // (legacy in translate; see graph/graph/script_end.rs).
    let mut base2 = BaseLocalDataBase::new();
    base2.set_second_pass_data(Some(data));
    let local_data2: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(base2));
    let result2 = translate(&mut graph, &local_data2, 0, None);
    let ret = result2.expect("second pass completes");
    assert!(
        !ret.iter()
            .any(|item| matches!(item, ffdec_lib::ir::Stmt::ScriptEnd(_))),
        "processScriptEnd stripped the trailing script end"
    );
}

#[test]
fn graph_to_string_renders_items() {
    let tree = vec![alloc_current(Box::new(TrueItem::new(None, None, None)))];
    let local_data = LocalDataParts::new();
    let rendered = graph_to_tokens(&tree, &local_data.shared, &local_data.state).render_as3();
    assert!(rendered.contains("true"), "rendered: {rendered:?}");
}
