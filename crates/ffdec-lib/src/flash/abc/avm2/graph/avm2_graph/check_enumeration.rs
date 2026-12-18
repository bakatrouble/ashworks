// SPDX-License-Identifier: LGPL-3.0-or-later
//! Enumeration-loop recognition split of
//! `AVM2Graph.checkEnumerationLoop`. Mutable
//! deep-search for the visitor branch descends
//! known containers (Comma/If/SetLocal/Block);
//! detection itself is generic read-only
//! (documented limitation). Lookup helpers live in
//! `check_enumeration_helpers`.

use crate::flash::abc::avm2::model::avm2_item::Avm2Item;
use crate::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use crate::flash::abc::avm2::model::clauses::for_in_avm2_item::ForInAvm2Item;
use crate::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use crate::flash::abc::avm2::model::in_avm2_item::InAvm2Item;
use crate::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use crate::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use crate::graph::graph::cmd_list::CmdList;
use crate::graph::graph_target_item::{GraphTargetItem, objects_value_equals};
use crate::graph::model::loop_item::LoopItem;
use crate::graph::model::while_item::WhileItem;

use super::Avm2Graph;
use super::check_enumeration_helpers::{
    NextKind, NextUsageSide, find_and_mark_next, next_obj_index, remove_next_usage,
    set_type_object, set_type_value,
};

/// Clones an optional item or an `AnyItem` stand-in
/// (Java passes the nullable `hn` fields through).
pub(super) fn clone_or_any(item: Option<&dyn GraphTargetItem>) -> Box<dyn GraphTargetItem> {
    match item {
        Some(item) => item.clone_box(),
        None => Box::new(crate::graph::model::any_item::AnyItem::new()),
    }
}

/// Output list access for the enumeration scans
/// (Java `List<GraphTargetItem>`; the port's live
/// marked output cell and plain final-process lists
/// both adapt to this view).
pub(super) trait EnumOutput {
    /// Cloned item at `index` (Java `output.get(i)`).
    fn enum_clone_at(&self, index: usize) -> Option<Box<dyn GraphTargetItem>>;
    /// Removes the item at `index` (Java
    /// `output.remove(i)`).
    fn enum_remove_at(&self, index: usize);
}

/// Marked command-list output (Java printGraph list).
pub(super) struct MarkedOutput<'a>(pub(super) &'a CmdList);

impl EnumOutput for MarkedOutput<'_> {
    fn enum_clone_at(&self, index: usize) -> Option<Box<dyn GraphTargetItem>> {
        self.0
            .borrow()
            .items()
            .get(index)
            .map(|item| item.clone_box())
    }

    fn enum_remove_at(&self, index: usize) {
        self.0.borrow_mut().remove_at(index);
    }
}

/// Plain list output cell (Java finalProcess list).
pub(super) struct PlainOutput<'a>(pub(super) &'a std::cell::RefCell<Vec<Box<dyn GraphTargetItem>>>);

impl EnumOutput for PlainOutput<'_> {
    fn enum_clone_at(&self, index: usize) -> Option<Box<dyn GraphTargetItem>> {
        self.0.borrow().get(index).map(|item| item.clone_box())
    }

    fn enum_remove_at(&self, index: usize) {
        self.0.borrow_mut().remove(index);
    }
}

impl Avm2Graph {
    /// Java `checkEnumerationLoop`. `loop_index` is
    /// the output position of the loop item.
    #[allow(
        clippy::too_many_lines,
        clippy::cognitive_complexity,
        clippy::expect_used,
        reason = "faithful port of the Java checkEnumerationLoop body; block-subs expect guards the is_block_item check in the helper"
    )]
    pub(super) fn check_enumeration_loop(
        &self,
        output: &dyn EnumOutput,
        loop_index: &mut i32,
        w: &mut WhileItem,
        hn: &HasNextAvm2Item,
        usages_of: &dyn Fn(i32) -> crate::graph::fast_hasher::FastHashSet<i32>,
    ) -> Box<dyn GraphTargetItem> {
        let loop_ref = w.loop_ref().clone();
        let w_src = w.base().src.clone();
        let w_line_start = w.base().line_start_item.clone();
        let commands = w.commands.as_mut().expect("while commands present");
        if !commands.is_empty() {
            // Only a direct enumeration assignment can be removed.
            let first_value: Option<Box<dyn GraphTargetItem>> = {
                let first = &commands[0];
                if crate::flash::abc::avm2::model::set_type_avm2_item::is_set_type_item(
                    first.as_ref(),
                ) {
                    set_type_value(first.as_ref()).map(GraphTargetItem::get_not_coerced)
                } else {
                    None
                }
            };
            if let Some(first_value) = first_value
                && let Some((kind, next_object, next_index)) = next_obj_index(first_value.as_ref())
            {
                let matches = hn.obj.as_deref().is_some_and(|obj| {
                    objects_value_equals(next_object, obj)
                        && hn
                            .index
                            .as_deref()
                            .is_some_and(|index| objects_value_equals(next_index, index))
                });
                if !matches {
                    return Box::new(w.clone());
                }
                // A nested nextvalue/nextname still needs the
                // rest of its expression and any assignments
                // around it (handled by the visitor branch
                // only when the direct shape does not match
                // above).
                let sti = commands.remove(0);
                let gti = set_type_value(sti.as_ref())
                    .map_or_else(|| sti.clone_box(), GraphTargetItem::get_not_coerced);
                let var_name = set_type_object(sti.as_ref());
                let mut collection = hn.obj.as_ref().map(|obj| obj.clone_box());

                // Java scans backwards removing each dead
                // SetLocal for the register (continuing after
                // a removal); the obj scan also records the
                // removed value as the collection, the index
                // scan does not.
                let scan_reg =
                    |reg_index: i32,
                     side: NextUsageSide,
                     output: &dyn EnumOutput,
                     loop_index: &mut i32,
                     collection: &mut Option<Box<dyn GraphTargetItem>>| {
                        let mut i = *loop_index - 1;
                        while i >= 0 {
                            let (is_set_local, set_local_reg, set_local_value, set_local_ip) = {
                                match output.enum_clone_at(usize::try_from(i).unwrap_or(0)) {
                                    Some(item) => {
                                        let any = item.as_any();
                                        if let Some(set_local) =
                                            any.downcast_ref::<SetLocalAvm2Item>()
                                        {
                                            let ip =
                                                set_local.base().src.as_ref().map_or(-1, |src| {
                                                    self.code
                                                        .borrow()
                                                        .adr2pos(src.get_address())
                                                        .unwrap_or(-1)
                                                });
                                            (
                                                true,
                                                set_local.reg_index,
                                                set_local
                                                    .get_value()
                                                    .map(GraphTargetItem::clone_box),
                                                ip,
                                            )
                                        } else {
                                            (false, -1, None, -1)
                                        }
                                    }
                                    None => return,
                                }
                            };
                            if !is_set_local {
                                break;
                            }
                            if set_local_reg == reg_index {
                                let mut usages: crate::graph::fast_hasher::FastHashSet<i32> =
                                    usages_of(set_local_ip);
                                let hn_ip = hn.base().src.as_ref().map_or(-1, |src| {
                                    self.code.borrow().adr2pos(src.get_address()).unwrap_or(-1)
                                });
                                usages.remove(&hn_ip);
                                remove_next_usage(gti.as_ref(), reg_index, &mut usages, self, side);
                                if usages.is_empty() {
                                    output.enum_remove_at(usize::try_from(i).unwrap_or(0));
                                    *loop_index -= 1;
                                    if matches!(side, NextUsageSide::Obj) {
                                        *collection = set_local_value;
                                    }
                                }
                            }
                            i -= 1;
                        }
                    };

                if let Some(obj_reg_item) = hn
                    .obj
                    .as_ref()
                    .and_then(|obj| obj.as_any().downcast_ref::<LocalRegAvm2Item>())
                {
                    let obj_reg = obj_reg_item.reg_index;
                    scan_reg(
                        obj_reg,
                        NextUsageSide::Obj,
                        output,
                        loop_index,
                        &mut collection,
                    );
                }
                if let Some(index_reg_item) = hn
                    .index
                    .as_ref()
                    .and_then(|index| index.as_any().downcast_ref::<LocalRegAvm2Item>())
                {
                    let index_reg = index_reg_item.reg_index;
                    scan_reg(
                        index_reg,
                        NextUsageSide::Index,
                        output,
                        loop_index,
                        &mut collection,
                    );
                }

                let hn_instruction = hn.typed_instruction();
                let hn_line_start = hn.typed_line_start();
                let in_item = InAvm2Item::new(
                    hn_instruction,
                    hn_line_start,
                    var_name,
                    collection
                        .unwrap_or_else(|| Box::new(crate::graph::model::any_item::AnyItem::new())),
                );
                return match kind {
                    NextKind::Value => Box::new(ForEachInAvm2Item::new_with_src(
                        w_src.clone(),
                        w_line_start.clone(),
                        loop_ref.clone(),
                        Box::new(in_item),
                        Some(std::mem::take(commands)),
                    )),
                    NextKind::Name => Box::new(ForInAvm2Item::new_with_src(
                        w_src.clone(),
                        w_line_start.clone(),
                        loop_ref.clone(),
                        Box::new(in_item),
                        Some(std::mem::take(commands)),
                    )),
                };
            }

            // Visitor branch: find next item nested in the
            // first command.
            let first = &mut commands[0];
            match find_and_mark_next(first, hn) {
                Some(NextKind::Value) => {
                    let in_item = InAvm2Item::new(
                        hn.typed_instruction(),
                        hn.typed_line_start(),
                        clone_or_any(hn.index.as_deref()),
                        clone_or_any(hn.obj.as_deref()),
                    );
                    return Box::new(ForEachInAvm2Item::new_with_src(
                        w_src.clone(),
                        w_line_start.clone(),
                        loop_ref.clone(),
                        Box::new(in_item),
                        Some(std::mem::take(commands)),
                    ));
                }
                Some(NextKind::Name) => {
                    let in_item = InAvm2Item::new(
                        hn.typed_instruction(),
                        hn.typed_line_start(),
                        clone_or_any(hn.index.as_deref()),
                        clone_or_any(hn.obj.as_deref()),
                    );
                    return Box::new(ForInAvm2Item::new_with_src(
                        w_src.clone(),
                        w_line_start.clone(),
                        loop_ref.clone(),
                        Box::new(in_item),
                        Some(std::mem::take(commands)),
                    ));
                }
                None => {}
            }
        }
        Box::new(w.clone())
    }
}
