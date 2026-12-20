// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of the print command items
//! (`Print(NUM)`, `PrintAsBitmap(NUM)`, `CloneSprite`).
//! `toSource` deferred throughout.
//!
//! Documented deviations: `spaceBeforeCallParenthesis`
//! dropped (no plain-core writer equivalent).

use genco::quote;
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
                    self.$first.tokens(local_data).into_as2(),
                    self.$second.tokens(local_data).into_as2(),
                ];
                ItemTokens::As2(crate::flash::action::model::action_item::call_tokens(
                    $printed, &args,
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
    pub source: Box<dyn GraphTargetItem>,
    /// Target operand (Java `target`).
    pub target: Box<dyn GraphTargetItem>,
    /// Depth operand (Java `depth`).
    pub depth: Box<dyn GraphTargetItem>,
}

impl Clone for CloneSpriteActionItem {
    fn clone(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
            source: self.source.clone_box(),
            target: self.target.clone_box(),
            depth: self.depth.clone_box(),
        }
    }
}

impl CloneSpriteActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<Rc<dyn GraphSourceItem>>,
        line_start_ins: Option<Rc<dyn GraphSourceItem>>,
        source: Box<dyn GraphTargetItem>,
        target: Box<dyn GraphTargetItem>,
        depth: Box<dyn GraphTargetItem>,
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
        visitor.visit(self.source.as_ref());
        visitor.visit(self.target.as_ref());
        visitor.visit(self.depth.as_ref());
    }

    fn get_needed_sources(&self) -> Vec<GraphSourceItemPos> {
        needed(
            self,
            &[
                self.source.as_ref(),
                self.target.as_ref(),
                self.depth.as_ref(),
            ],
        )
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        let target_toks = self.target.tokens(local_data).into_as2();
        let source_toks = self.source.tokens(local_data).into_as2();
        let depth_toks = self.depth.tokens(local_data).into_as2();
        ItemTokens::As2(quote!(duplicateMovieClip($target_toks,$source_toks,$depth_toks)))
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
                self.source.item_equals(other_item.source.as_ref())
                    && self.target.item_equals(other_item.target.as_ref())
                    && self.depth.item_equals(other_item.depth.as_ref())
            }
            None => false,
        }
    }

    fn value_equals(&self, other: &dyn GraphTargetItem) -> bool {
        match other.as_any().downcast_ref::<CloneSpriteActionItem>() {
            Some(other_item) => {
                objects_value_equals(self.source.as_ref(), other_item.source.as_ref())
                    && objects_value_equals(self.target.as_ref(), other_item.target.as_ref())
                    && objects_value_equals(self.depth.as_ref(), other_item.depth.as_ref())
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
