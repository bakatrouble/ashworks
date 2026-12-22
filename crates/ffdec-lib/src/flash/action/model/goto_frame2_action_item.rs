// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.GotoFrame2ActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! landed (6e-110).

use std::any::Any;

use crate::graph::graph_source_item_pos::GraphSourceItemPos;
use crate::graph::graph_target_item::{
    GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase, objects_value_equals,
};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// Goto frame by expression (Java
/// `GotoFrame2ActionItem`).
#[derive(Debug)]
pub struct GotoFrame2ActionItem {
    action_item: ActionItemBase,
    /// Frame operand (Java `frame`).
    pub frame: crate::graph::item_arena::ItemId,
    /// Scene-bias argument present (Java
    /// `sceneBiasFlag`).
    pub scene_bias_flag: bool,
    /// Play instead of stop (Java `playFlag`).
    pub play_flag: bool,
    /// Scene bias value (Java `sceneBias`).
    pub scene_bias: i32,
}

impl GotoFrame2ActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
            frame: arena.copy_subtree(self.frame),
            scene_bias_flag: self.scene_bias_flag,
            play_flag: self.play_flag,
            scene_bias: self.scene_bias,
        }
    }
}

impl GotoFrame2ActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            frame: self.frame,
            scene_bias_flag: self.scene_bias_flag,
            play_flag: self.play_flag,
            scene_bias: self.scene_bias,
        }
    }
}

impl GotoFrame2ActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        frame: crate::graph::item_arena::ItemId,
        scene_bias_flag: bool,
        play_flag: bool,
        scene_bias: i32,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            frame,
            scene_bias_flag,
            play_flag,
            scene_bias,
        }
    }
}

impl GraphTargetItem for GotoFrame2ActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(
        &self,
        self_id: crate::graph::item_arena::ItemId,
    ) -> Option<crate::graph::item_arena::ItemId> {
        Some(self_id)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(self.frame);
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        let mut ret: Vec<GraphSourceItemPos> = Vec::new();
        if let Some(src) = &self.base().src {
            ret.push(GraphSourceItemPos::new(*src, self.get_pos()));
        }
        ret.extend(
            self.base()
                .more_src
                .iter()
                .map(|pos| GraphSourceItemPos::new(pos.item, pos.pos)),
        );
        ret.extend(
            crate::graph::item_arena::with_item(self.frame, |item| item.get_needed_sources())
                .unwrap_or_default(),
        );
        ret
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let callee = if self.play_flag {
            "gotoAndPlay"
        } else {
            "gotoAndStop"
        };
        let frame_toks = crate::graph::item_arena::with_item(self.frame, |item| {
            item.tokens(local_data).render_as2()
        })
        .unwrap_or_default();
        let body: String = if self.scene_bias_flag {
            format!("{}, {frame_toks}", self.scene_bias)
        } else {
            frame_toks
        };
        ItemTokens::literal_as2(&format!("{callee}({body})"))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(
        &self,
        _self_id: crate::graph::item_arena::ItemId,
    ) -> crate::graph::item_arena::ItemId {
        crate::graph::item_arena::alloc_current(TypeItem::unbounded_boxed())
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.arena_copy())
    }

    fn item_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GotoFrame2ActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.frame, |item| {
                    item.item_equals(&crate::graph::unit_arena::must_rc(other_item.frame))
                })
                .unwrap_or_default()
                    && self.scene_bias_flag == other_item.scene_bias_flag
                    && self.play_flag == other_item.play_flag
                    && self.scene_bias == other_item.scene_bias
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        match other.as_any().downcast_ref::<GotoFrame2ActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.frame, other_item.frame)
                    && self.scene_bias_flag == other_item.scene_bias_flag
                    && self.play_flag == other_item.play_flag
                    && self.scene_bias == other_item.scene_bias
            }
            None => false,
        }
    }

    fn arena_deep_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        let copied = self.arena_copy_mapped(arena);
        arena.alloc(Box::new(copied))
    }

    fn arena_shallow_copy(
        &self,
        arena: &mut crate::graph::item_arena::ItemArena,
    ) -> crate::graph::item_arena::ItemId {
        arena.alloc(Box::new(self.arena_copy()))
    }
}

impl ActionItem for GotoFrame2ActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for GotoFrame2ActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
