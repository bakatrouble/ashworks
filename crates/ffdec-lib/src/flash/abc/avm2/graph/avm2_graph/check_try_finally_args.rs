// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `check_try_finally::Avm2Graph::check_try_finally_print`
//! (split out for the 400-line layout limit).

use crate::graph::graph::GraphContext;
use crate::graph::graph::print_state::PrintCx;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::stop_part_kind::StopPartKind;
use crate::graph::translate_stack::TranslateStack;

use super::check_try_finally::FinallyCtx;

/// Arguments for
/// [`super::check_try_finally::Avm2Graph::check_try_finally_print`].
pub(super) struct CheckTryFinallyPrintArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub graph: &'a1 mut GraphContext,
    pub cx: &'a3 mut PrintCx<'a2>,
    pub stack: &'a4 mut TranslateStack,
    pub part: &'a5 GraphPartRef,
    pub stop_part: &'a6 [GraphPartRef],
    pub stop_part_kind: &'a7 [StopPartKind],
    pub ctx: &'a8 mut FinallyCtx,
}
