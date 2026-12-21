// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the print command items
//! (`Print(NUM)`, `PrintAsBitmap(NUM)`, `CloneSprite`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use std::any::Any;
use std::rc::Rc;

use crate::graph::graph_source_item::GraphSourceItem;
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

fn needed(
    item: &dyn GraphTargetItem,
    children: &[&dyn GraphTargetItem],
) -> Vec<GraphSourceItemPos> {
    let mut ret: Vec<GraphSourceItemPos> = Vec::new();
    if let Some(src) = &item.base().src {
        ret.push(GraphSourceItemPos::new(src.clone(), item.get_pos()));
    }
    ret.extend(
        item.base()
            .more_src
            .iter()
            .map(|pos| GraphSourceItemPos::new(pos.item.clone(), pos.pos)),
    );
    for child in children {
        ret.extend(child.get_needed_sources());
    }
    ret
}

macro_rules! two_operand {
    ($name:ident, $printed:expr, $first:ident, $second:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Debug)]
        pub struct $name {
            action_item: ActionItemBase,
            /// First operand (Java field).
            pub $first: Box<dyn GraphTargetItem>,
            /// Second operand (Java field).
            pub $second: Box<dyn GraphTargetItem>,
        }

        impl Clone for $name {
            fn clone(&self) -> Self {
                Self {
                    action_item: self.action_item.clone(),
                    $first: self.$first.clone_box(),
                    $second: self.$second.clone_box(),
                }
            }
        }

        impl $name {
            /// Constructs the item (Java constructor).
            #[must_use]
            pub fn new(
                instruction: Option<Rc<dyn GraphSourceItem>>,
                line_start_ins: Option<Rc<dyn GraphSourceItem>>,
                first: Box<dyn GraphTargetItem>,
                second: Box<dyn GraphTargetItem>,
            ) -> Self {
                Self {
                    action_item: ActionItemBase::with_precedence(
                        instruction,
                        line_start_ins,
                        PRECEDENCE_PRIMARY,
                    ),
                    $first: first,
                    $second: second,
                }
            }
        }

        impl GraphTargetItem for $name {
            fn as_any(&self) -> &dyn Any {
                self
            }

            fn as_any_mut(&mut self) -> &mut dyn Any {
                self
            }

            fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
                Some(self)
            }

            fn base(&self) -> &TargetBase {
                &self.action_item.base
            }

            fn base_mut(&mut self) -> &mut TargetBase {
                &mut self.action_item.base
            }

            fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
                visitor.visit(self.$first.as_ref());
                visitor.visit(self.$second.as_ref());
            }

            fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
                needed(self, &[self.$first.as_ref(), self.$second.as_ref()])
            }

            fn tokens(&self, local_data: &LocalData) -> ItemTokens {
                // Whole-template build lives in the shared
                // helper (quote! interpolation is unavailable
                // inside macro_rules on stable).
                let args = [
                    self.$first.tokens(local_data).render_as2(),
                    self.$second.tokens(local_data).render_as2(),
                ];
                ItemTokens::literal_as2(
                    &(crate::flash::action::model::action_item::call_tokens($printed, &args)),
                )
            }

            fn has_side_effect(&self) -> bool {
                true
            }

            fn has_return_value(&self) -> bool {
                false
            }

            fn return_type(&self) -> Box<dyn GraphTargetItem> {
                TypeItem::unbounded_boxed()
            }

            fn clone_box(&self) -> Box<dyn GraphTargetItem> {
                Box::new(self.clone())
            }

            fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        self.$first.item_equals(other_item.$first.as_ref())
                            && self.$second.item_equals(other_item.$second.as_ref())
                    }
                    None => false,
                }
            }

            fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
                match other.as_any().downcast_ref::<$name>() {
                    Some(other_item) => {
                        objects_value_equals(self.$first.as_ref(), other_item.$first.as_ref())
                            && objects_value_equals(
                                self.$second.as_ref(),
                                other_item.$second.as_ref(),
                            )
                    }
                    None => false,
                }
            }
        }

        impl ActionItem for $name {
            fn action_item_base(&self) -> &ActionItemBase {
                &self.action_item
            }

            fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
                &mut self.action_item
            }
        }

        impl SimpleValue for $name {
            fn is_simple_value(&self) -> bool {
                false
            }
        }
    };
}

two_operand!(
    PrintActionItem,
    "print",
    target,
    bounding_box,
    "Print (Java `PrintActionItem`)."
);
two_operand!(
    PrintNumActionItem,
    "printNum",
    num,
    bounding_box,
    "Print level (Java `PrintNumActionItem`)."
);
two_operand!(
    PrintAsBitmapActionItem,
    "printAsBitmap",
    target,
    bounding_box,
    "Print as bitmap (Java `PrintAsBitmapActionItem`)."
);
two_operand!(
    PrintAsBitmapNumActionItem,
    "printAsBitmapNum",
    num,
    bounding_box,
    "Print level as bitmap (Java `PrintAsBitmapNumActionItem`)."
);

/// Clone sprite (Java `CloneSpriteActionItem`): prints
/// `duplicateMovieClip(target, source, depth)`.
#[derive(Debug)]
pub struct CloneSpriteActionItem {
    action_item: ActionItemBase,
    /// Source operand (Java `source`).
    pub source: crate::graph::item_arena::ItemId,
    /// Target operand (Java `target`).
    pub target: crate::graph::item_arena::ItemId,
    /// Depth operand (Java `depth`).
    pub depth: crate::graph::item_arena::ItemId,
}

impl Clone for CloneSpriteActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            source: self.source,
            target: self.target,
            depth: self.depth,
        }
    }
}

impl CloneSpriteActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        source: crate::graph::item_arena::ItemId,
        target: crate::graph::item_arena::ItemId,
        depth: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_precedence(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
            ),
            source,
            target,
            depth,
        }
    }
}

impl GraphTargetItem for CloneSpriteActionItem {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn get_through_not_compilable<'a>(&'a self) -> Option<&'a (dyn GraphTargetItem + 'a)> {
        Some(self)
    }

    fn base(&self) -> &TargetBase {
        &self.action_item.base
    }

    fn base_mut(&mut self) -> &mut TargetBase {
        &mut self.action_item.base
    }

    fn visit_children(&self, visitor: &mut dyn GraphTargetVisitorInterface) {
        visitor.visit(&**crate::graph::unit_arena::must_rc(self.source));
        visitor.visit(&**crate::graph::unit_arena::must_rc(self.target));
        visitor.visit(&**crate::graph::unit_arena::must_rc(self.depth));
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        needed(
            self,
            &[
                &**crate::graph::unit_arena::must_rc(self.source),
                &**crate::graph::unit_arena::must_rc(self.target),
                &**crate::graph::unit_arena::must_rc(self.depth),
            ],
        )
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as2(&format!(
            "duplicateMovieClip({},{},{})",
            crate::graph::item_arena::with_item(self.target, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default(),
            crate::graph::item_arena::with_item(self.source, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default(),
            crate::graph::item_arena::with_item(self.depth, |item| item
                .tokens(local_data)
                .render_as2())
            .unwrap_or_default()
        ))
    }

    fn has_side_effect(&self) -> bool {
        true
    }

    fn has_return_value(&self) -> bool {
        false
    }

    fn return_type(&self) -> Box<dyn GraphTargetItem> {
        TypeItem::unbounded_boxed()
    }

    fn clone_box(&self) -> Box<dyn GraphTargetItem> {
        Box::new(self.clone())
    }

    fn item_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                crate::graph::item_arena::with_item(self.source, |item| {
                    item.item_equals(&**crate::graph::unit_arena::must_rc(other_item.source))
                })
                .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.target, |item| {
                        item.item_equals(&**crate::graph::unit_arena::must_rc(other_item.target))
                    })
                    .unwrap_or_default()
                    && crate::graph::item_arena::with_item(self.depth, |item| {
                        item.item_equals(&**crate::graph::unit_arena::must_rc(other_item.depth))
                    })
                    .unwrap_or_default()
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.source),
                    &**crate::graph::unit_arena::must_rc(other_item.source),
                ) && objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.target),
                    &**crate::graph::unit_arena::must_rc(other_item.target),
                ) && objects_value_equals(
                    &**crate::graph::unit_arena::must_rc(self.depth),
                    &**crate::graph::unit_arena::must_rc(other_item.depth),
                )
            }
            None => false,
        }
    }
}

impl ActionItem for CloneSpriteActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for CloneSpriteActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
