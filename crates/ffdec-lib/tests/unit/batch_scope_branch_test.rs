// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLEX-239 scope-branch regression (split from
//! `batch_decompile_test` for the 400-line layout gate):
//! `getscopeobject` across if-branches must decompile
//! under `prepareBranchLocalData` scope-stack copies.

use ffdec_lib::flash::abc::types::method_body::decompile_bodies_sequential;

use crate::batch_decompile_test::synthetic_abc;

/// FLEX-239: `getscopeobject` in one if-branch and after
/// the join, `popscope` in the other branch. Java prints
/// each branch with `prepareBranchLocalData(localData)`
/// (Graph.java:5528,5533), whose AVM2 override copies the
/// local scope stack (AVM2Graph.java prepareBranchLocalData),
/// so one branch's `popscope` must not drain the scope the
/// sibling branch (and the join) still reads via
/// `localScopeStack.get(index)` (GetScopeObjectIns.java:45).
/// Bytecode: getlocal0; pushscope; pushbyte 1; pushbyte 0;
/// ifeq +5 (to getscopeobject); popscope; jump +3 (to join);
/// getscopeobject 0; pop; join: getscopeobject 0; pop;
/// popscope; returnvoid.
#[test]
fn scope_branch_body_decompiles() {
    let mut abc = synthetic_abc();
    abc.bodies[0].code = vec![
        0xD0, 0x30, 0x24, 1, 0x24, 0, 0x13, 5, 0, 0, 0x1D, 0x10, 3, 0, 0, 0x65, 0, 0x29, 0x65, 0,
        0x29, 0x1D, 0x47,
    ];
    abc.bodies[0].max_stack = 4;
    let seq = decompile_bodies_sequential(&abc, &[0]);
    assert_eq!(seq.len(), 1);
    assert!(
        seq[0].is_ok(),
        "scope-branch body must decompile, got: {:?}",
        seq[0].failure
    );
    assert!(seq[0].item_count > 0, "items produced");
}
