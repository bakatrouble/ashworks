// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of FFDec's `GraphPartMarkedArrayListTest`
//! (`libsrc/ffdec_lib/test/com/jpexs/decompiler/graph/`), test for
//! test. Java `assertEquals` on parts uses `GraphPart.equals`
//! `(start, end)`; `assertSame` on part lists maps to
//! `Rc::ptr_eq` on the shared parts list.

use std::rc::Rc;

use ffdec_lib::graph::graph_part::GraphPart;
use ffdec_lib::graph::graph_part_marked_array_list::GraphPartMarkedArrayList;

#[test]
fn test_output_keeps_parts_which_only_pushed_pending_values() {
    let pushes = GraphPart::new(0, 1);
    let consumes = GraphPart::new(2, 3);
    let later = GraphPart::new(4, 5);
    let mut commands: GraphPartMarkedArrayList<&str> = GraphPartMarkedArrayList::new();
    commands.start_part(pushes.clone());
    commands.start_part(consumes.clone());
    let mut output: GraphPartMarkedArrayList<&str> = GraphPartMarkedArrayList::new();
    let snapshot = commands.current_parts().borrow().clone();
    output.start_parts(&snapshot);
    commands.start_part(later.clone());
    output.add("assignment");
    commands.add_all_marked(&output);
    commands.clear_current_parts();
    commands.start_part(later.clone());
    commands.add("later");
    assert_eq!(commands.index_of_part(&pushes), 0);
    assert_eq!(commands.index_of_part(&consumes), 0);
    assert_eq!(commands.index_of_part(&later), 1);
    assert_eq!(
        commands.get_parts_at(0).borrow().as_slice(),
        [pushes.clone(), consumes.clone()]
            .as_slice()
            .to_vec()
            .as_slice()
    );
}

fn list(items: &[&str]) -> GraphPartMarkedArrayList<String> {
    let mut ret = GraphPartMarkedArrayList::new();
    for item in items {
        ret.clear_current_parts();
        let code = item.chars().next().unwrap_or('?') as i32;
        ret.start_part(GraphPart::new(code, code));
        ret.add((*item).to_string());
    }
    ret
}

#[test]
fn test_sub_list_middle() {
    let source = list(&["a", "b", "c", "d", "e"]);
    let sub = source.sub_list(1, 4);
    assert_eq!(sub.items(), ["b", "c", "d"].as_slice());
    assert_eq!(source.items(), ["a", "b", "c", "d", "e"].as_slice());
}

#[test]
fn test_sub_list_keeps_parts() {
    let source = list(&["a", "b", "c", "d", "e"]);
    let sub = source.sub_list(2, 4);
    assert_eq!(sub.items(), ["c", "d"].as_slice());
    // Java assertSame on the shared list objects.
    assert!(Rc::ptr_eq(sub.get_parts_at(0), source.get_parts_at(2)));
    assert!(Rc::ptr_eq(sub.get_parts_at(1), source.get_parts_at(3)));
    assert!(!Rc::ptr_eq(source.get_parts_at(2), source.get_parts_at(3)));
}

#[test]
fn test_sub_list_bounds() {
    let source = list(&["a", "b", "c"]);
    assert_eq!(source.sub_list(0, 3).items(), ["a", "b", "c"].as_slice());
    assert!(source.sub_list(0, 0).is_empty());
    assert!(source.sub_list(3, 3).is_empty());
    assert_eq!(source.sub_list(2, 3).items(), ["c"].as_slice());
}
