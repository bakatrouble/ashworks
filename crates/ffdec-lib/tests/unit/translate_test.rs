// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-5f batch D tests: `Graph.translate` end-to-end over
//! the stub source (first pass throws `SecondPassException`
//! carrying the first-pass result; second pass completes and
//! `processScriptEnd` strips the trailing script end), plus
//! `graphToString`.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::base_local_data::{BaseLocalData, BaseLocalDataBase};
use ffdec_lib::flash::helpers::graph_text_writer::GraphTextWriter;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::model::script_end_item::ScriptEndItem;
use ffdec_lib::graph::model::true_item::TrueItem;

use crate::graph_test::{StubCode, StubInsn};

#[test]
fn translate_first_pass_throws_second_pass_exception() {
    let code = StubCode::rc(vec![StubInsn::nop(), StubInsn::nop(), StubInsn::exit()]);
    let mut graph = Graph::new(None, Some(code), Vec::new(), 0);
    let base = BaseLocalDataBase::new();
    graph.init(&base);
    let local_data: Rc<RefCell<dyn BaseLocalData>> =
        Rc::new(RefCell::new(BaseLocalDataBase::new()));

    let result = graph.translate(&local_data, 0, None);
    let Err(exception) = result else {
        panic!("first pass must throw SecondPassException");
    };
    let (data, first_pass) = exception.into_parts();
    assert!(data.switch_cases.is_empty());
    let first_pass = first_pass.expect("first-pass result carried");
    assert!(
        first_pass
            .iter()
            .any(|item| item.as_any().downcast_ref::<ScriptEndItem>().is_some()),
        "first-pass result ends with ScriptEndItem before processScriptEnd"
    );

    // Second pass with the prepared data completes.
    // FLEX-282 step 6b: processScriptEnd moved to the
    // IR conversion boundaries, so the legacy-phase
    // result still carries the trailing script end
    // (stripping is covered by the boundary dual-runs
    // and the ir::goto_expand unit test).
    let mut base2 = BaseLocalDataBase::new();
    base2.set_second_pass_data(Some(data));
    let local_data2: Rc<RefCell<dyn BaseLocalData>> = Rc::new(RefCell::new(base2));
    let result2 = graph.translate(&local_data2, 0, None);
    let ret = result2.expect("second pass completes");
    assert!(
        ret.iter()
            .any(|item| item.as_any().downcast_ref::<ScriptEndItem>().is_some()),
        "trailing script end retained for the IR boundary"
    );
}

#[test]
fn graph_to_string_renders_items() {
    let tree: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(TrueItem::new(None, None, None))];
    let local_data = LocalData::new();
    let mut writer = GraphTextWriter::new();
    let rendered = Graph::graph_to_string(&tree, &mut writer, &local_data).to_string();
    assert!(rendered.contains("true"), "rendered: {rendered:?}");
}
