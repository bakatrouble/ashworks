// SPDX-License-Identifier: LGPL-3.0-or-later
//! Output sink for `finishBlock`: the connected
//! output list or the IR node queue (split from
//! `output` for the layout limit).

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ItemId;
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::exit_item::is_exit_item;
use crate::graph::model::script_end_item::ScriptEndItem;
use crate::ir::node::Node;

pub(crate) enum OutputSink<'a> {
    Boxes(&'a mut Vec<ItemId>),
    Nodes(&'a mut Vec<Node>),
}

impl OutputSink<'_> {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Boxes(v) => v.len(),
            Self::Nodes(v) => v.len(),
        }
    }

    pub(crate) fn get(&self, i: usize) -> crate::graph::item_arena::ItemRc {
        match self {
            Self::Boxes(v) => crate::graph::item_arena::current_arena().map_or_else(
                || {
                    std::rc::Rc::new(Box::new(
                        crate::graph::model::pop_item::PopItem::fresh_for_stack(),
                    ) as Box<dyn GraphTargetItem>)
                },
                |arena| arena.borrow().get_rc(v[i]),
            ),
            Self::Nodes(v) => std::rc::Rc::new(v[i].legacy().clone_box()),
        }
    }

    pub(crate) fn is_script_end(&self, i: usize) -> bool {
        self.get(i)
            .as_any()
            .downcast_ref::<ScriptEndItem>()
            .is_some()
    }

    pub(crate) fn is_exit(&self, i: usize) -> bool {
        is_exit_item(&**self.get(i))
    }

    pub(crate) fn is_break(&self, i: usize) -> bool {
        self.get(i).as_any().downcast_ref::<BreakItem>().is_some()
    }

    pub(crate) fn is_continue(&self, i: usize) -> bool {
        self.get(i)
            .as_any()
            .downcast_ref::<ContinueItem>()
            .is_some()
    }

    pub(crate) fn take_queue(&mut self, queue: &mut Vec<Node>) {
        match self {
            Self::Boxes(v) => v.extend(crate::graph::item_arena::ids_from_boxes(
                queue.drain(..).map(Node::into_legacy).collect(),
            )),
            Self::Nodes(v) => v.append(queue),
        }
    }

    pub(crate) fn splice(
        &mut self,
        clen: usize,
        wrapped: Vec<crate::graph::item_arena::ItemId>,
        queue: &mut Vec<Node>,
    ) {
        match self {
            Self::Boxes(v) => {
                let tail = v.split_off(clen);
                v.extend(wrapped);
                v.extend(crate::graph::item_arena::ids_from_boxes(
                    queue.drain(..).map(Node::into_legacy).collect(),
                ));
                v.extend(tail);
            }
            Self::Nodes(v) => {
                let tail = v.split_off(clen);
                v.extend(
                    crate::graph::item_arena::ids_to_boxes(&wrapped)
                        .into_iter()
                        .map(Node::from_legacy),
                );
                v.append(queue);
                v.extend(tail);
            }
        }
    }
}
