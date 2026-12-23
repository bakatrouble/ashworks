// SPDX-License-Identifier: LGPL-3.0-or-later
//! Memoising evaluation context (split of `ir::eval`).

use std::collections::HashMap;
use std::rc::Rc;

use crate::graph::eval_value::EcmaValue;

use super::{Expr, ExprRef};

/// Memoising evaluation context keyed by `Rc` identity
/// (sharing is real in the IR; Java re-evaluates). Weak
/// retention: a hit requires the very same allocation
/// still alive (no stale pointer reuse, no dead-tree
/// retention on huge bodies — measured OOM on idx372
/// flag-on otherwise). Bounded: at `CACHE_CAP` entries
/// the cache clears wholesale while intra-walk memo
/// hits (the perf-relevant reuse) stay under the cap.
#[derive(Debug, Default)]
pub struct EvalCtx {
    cache: HashMap<usize, (std::rc::Weak<Expr>, Option<EcmaValue>)>,
}

/// Cache entry cap before wholesale clear (see above).
pub const CACHE_CAP: usize = 16_384;

impl EvalCtx {
    /// Creates an empty context.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Cached value for this exact allocation, if live
    /// (outer `None` = miss; inner is the cached result).
    pub(crate) fn lookup(&self, expr: &ExprRef) -> Option<&Option<EcmaValue>> {
        let key = key_of(expr);
        self.cache.get(&key).and_then(|(stored, hit)| {
            stored
                .upgrade()
                .is_some_and(|live| Rc::ptr_eq(&live, expr))
                .then_some(hit)
        })
    }

    /// Stores a result (clearing wholesale at the cap).
    pub(crate) fn store(&mut self, expr: &ExprRef, result: Option<&EcmaValue>) {
        if self.cache.len() >= CACHE_CAP {
            self.cache.clear();
        }
        self.cache
            .insert(key_of(expr), (Rc::downgrade(expr), result.cloned()));
    }
}

fn key_of(expr: &ExprRef) -> usize {
    std::ptr::from_ref(expr.as_ref()).cast::<()>() as usize
}
