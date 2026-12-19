// SPDX-License-Identifier: LGPL-3.0-or-later
//! Goto expansion on the IR (FLEX-282 step 6a):
//! port of Java `Graph.expandGotos`
//! (Graph.java:3162): a trailing goto with
//! resolved targets becomes its label plus the
//! target commands inline.

use super::Stmt;
use super::cond_tails_check::is_block_stmt;

/// Expands gotos (Java `expandGotos`).
pub fn expand_gotos(list: &mut Vec<Stmt>) {
    let trailing_label = match list.last() {
        Some(Stmt::Goto {
            label,
            body: Some(_),
        }) => Some(label.clone()),
        _ => None,
    };
    if let Some(label) = trailing_label
        && let Some(Stmt::Goto {
            body: Some(targets),
            ..
        }) = list.pop()
    {
        if let Some(label) = label {
            list.push(Stmt::Label(label));
        }
        list.extend(targets);
    }
    let mut i = 0;
    while i < list.len() {
        if is_block_stmt(&list[i]) {
            for sub in list[i].subs_mut() {
                expand_gotos(sub);
            }
        }
        i += 1;
    }
}
