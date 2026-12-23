// SPDX-License-Identifier: LGPL-3.0-or-later
//! Argument bundle for
//! `check_try_finally::Avm2Graph::check_try_finally_print`
//! (split out for the 400-line layout limit).

use ffdec_graph::GraphContext;
use ffdec_graph::graph_part::GraphPartRef;
use ffdec_graph::print::print_state::PrintCx;
use ffdec_graph::stop_part_kind::StopPartKind;
use ffdec_graph::translate_stack::TranslateStack;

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
