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
pub(super) struct CheckTryFinallyPrintInputs<'a, 'b> {
    pub graph: &'a mut GraphContext,
    pub cx: &'a mut PrintCx<'b>,
    pub stack: &'a mut TranslateStack,
    pub part: &'a GraphPartRef,
    pub stop_part: &'a [GraphPartRef],
    pub stop_part_kind: &'a [StopPartKind],
    pub ctx: &'a mut FinallyCtx,
}
