// SPDX-License-Identifier: LGPL-3.0-or-later
//! Output sink for `finishBlock`: the connected
//! output list or the IR node queue (split from
//! `output` for the layout limit).

use crate::ir::node::Node;
use crate::item_arena::ItemId;
use crate::item_arena::ItemRc;
use crate::item_arena::current_arena;
use crate::item_enum::GraphItem;
use crate::model::break_item::BreakItem;
use crate::model::continue_item::ContinueItem;
use crate::model::exit_item::is_exit_item;
use crate::model::pop_item::PopItem;
use crate::model::script_end_item::ScriptEndItem;

pub enum OutputSink<'a> {
    Boxes(&'a mut Vec<ItemId>),
    Nodes(&'a mut Vec<Node>),
}

impl OutputSink<'_> {
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Boxes(v) => v.len(),
            Self::Nodes(v) => v.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn get(&self, i: usize) -> ItemRc {
        match self {
            Self::Boxes(v) => current_arena().map_or_else(
                || std::rc::Rc::new(GraphItem::from(PopItem::fresh_for_stack())),
                |arena| arena.borrow().get_rc(v[i]),
            ),
            Self::Nodes(v) => v[i].slot_rc(),
        }
    }

    #[must_use]
    pub fn is_script_end(&self, i: usize) -> bool {
        self.get(i).as_item::<ScriptEndItem>().is_some()
    }

    #[must_use]
    pub fn is_exit(&self, i: usize) -> bool {
        match self {
            Self::Boxes(v) => v.get(i).is_some_and(|id| is_exit_item(*id)),
            Self::Nodes(v) => v.get(i).is_some_and(|n| is_exit_item(n.id())),
        }
    }

    #[must_use]
    pub fn is_break(&self, i: usize) -> bool {
        self.get(i).as_item::<BreakItem>().is_some()
    }

    #[must_use]
    pub fn is_continue(&self, i: usize) -> bool {
        self.get(i).as_item::<ContinueItem>().is_some()
    }

    pub fn take_queue(&mut self, queue: &mut Vec<Node>) {
        match self {
            Self::Boxes(v) => v.extend(queue.drain(..).map(Node::into_id)),
            Self::Nodes(v) => v.append(queue),
        }
    }

    pub fn splice(&mut self, clen: usize, wrapped: Vec<ItemId>, queue: &mut Vec<Node>) {
        match self {
            Self::Boxes(v) => {
                let tail = v.split_off(clen);
                v.extend(wrapped);
                v.extend(queue.drain(..).map(Node::into_id));
                v.extend(tail);
            }
            Self::Nodes(v) => {
                let tail = v.split_off(clen);
                v.extend(wrapped.into_iter().map(Node::from_id));
                v.append(queue);
                v.extend(tail);
            }
        }
    }
}
