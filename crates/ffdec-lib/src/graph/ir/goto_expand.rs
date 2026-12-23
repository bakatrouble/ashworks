// SPDX-License-Identifier: LGPL-3.0-or-later
//! Goto expansion on the IR (step 6a):
//! port of Java `Graph.expandGotos`
//! (Graph.java:3162): a trailing goto with
//! resolved targets becomes its label plus the
//! target commands inline.

use std::collections::HashSet;

use super::Stmt;
use crate::graph::ir::final_process::cond_tails::check::is_block_stmt;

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

/// Un-names single-use goto labels in the tree
/// (Java mutates the shared goto objects; step 6b).
pub fn null_single_use_labels<S: std::hash::BuildHasher>(
    list: &mut [Stmt],
    single_use: &HashSet<String, S>,
) {
    for stmt in list.iter_mut() {
        if let Stmt::Goto { label, .. } = stmt
            && label
                .as_ref()
                .is_some_and(|name| single_use.contains(&**name))
        {
            *label = None;
        }
        for sub in stmt.subs_mut() {
            null_single_use_labels(sub, single_use);
        }
    }
}
