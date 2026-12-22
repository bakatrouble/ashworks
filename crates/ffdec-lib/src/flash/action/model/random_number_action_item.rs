// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.action.model.RandomNumberActionItem`
//! (`toSource` deferred with `ActionSourceGenerator`).
//!
//! Documented deviations: Java's shared
//! `java.util.Random` ports as a thread-local 48-bit
//! LCG with the same `nextInt(bound)` algorithm,
//! seeded from the system clock (Java's
//! `Random()` seeding mixes a uniquifier with
//! `nanoTime`; the values are nondeterministic either
//! way, only the range contract is observable).

use std::any::Any;
use std::cell::RefCell;

use crate::flash::EcmaValue;
use crate::graph::graph_target_item::{GraphTargetItem, PRECEDENCE_PRIMARY, TargetBase};
use crate::graph::graph_target_visitor_interface::GraphTargetVisitorInterface;
use crate::graph::item_tokens::ItemTokens;
use crate::graph::model::local_data::LocalData;
use crate::graph::simple_value::SimpleValue;
use crate::graph::type_item::TypeItem;

use super::action_item::{ActionItem, ActionItemBase};

/// `java.util.Random` 48-bit LCG (Java `Random.nextInt`).
struct JavaRandom {
    seed: u64,
}

impl JavaRandom {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java Random.next shifts the 48-bit seed; the top bits fit u32 by construction"
    )]
    fn next_bits(&mut self, bits: u32) -> u32 {
        self.seed = (self.seed.wrapping_mul(0x5DEE_CE66D).wrapping_add(0xB)) & ((1u64 << 48) - 1);
        (self.seed >> (48 - bits)) as u32
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java Random.nextInt int arithmetic wraps deliberately"
    )]
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound.isolate_lowest_one() == bound {
            return ((i64::from(bound) * i64::from(self.next_bits(31))) >> 31) as i32;
        }
        loop {
            let bits = self.next_bits(31).cast_signed();
            let value = bits % bound;
            // Java int overflow in the rejection test.
            if bits - value + (bound - 1) >= 0 {
                return value;
            }
        }
    }
}

thread_local! {
    static RANDOM: RefCell<JavaRandom> = RefCell::new(JavaRandom {
        seed: {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(0));
            (nanos ^ 0x5DEE_CE66D) & ((1u64 << 48) - 1)
        },
    });
}

/// Next `java.util.Random` value in `[0, bound)`
/// from the shared generator (Java
/// `Random.nextInt(bound)`; used by the random
/// renaming passes).
pub(crate) fn java_random_next_int(bound: i32) -> i32 {
    RANDOM.with(|random| random.borrow_mut().next_int(bound))
}

/// Random number item (Java `RandomNumberActionItem`).
#[derive(Debug)]
pub struct RandomNumberActionItem {
    action_item: ActionItemBase,
}

impl RandomNumberActionItem {
    /// Field-wise mapped copy (sub-item ids remapped
    /// via `ItemArena::copy_subtree`; engine of
    /// `GraphTargetItem::arena_deep_copy`).
    #[must_use]
    pub fn arena_copy_mapped(&self, _arena: &mut crate::graph::item_arena::ItemArena) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl RandomNumberActionItem {
    /// Field-wise copy (explicit arena copy primitive;
    /// replaces the deleted `Clone` derive).
    #[must_use]
    pub fn arena_copy(&self) -> Self {
        Self {
            action_item: self.action_item.clone(),
        }
    }
}

impl RandomNumberActionItem {
    /// Constructs the item (Java constructor).
    #[must_use]
    pub fn new(
        instruction: Option<crate::graph::item_arena::SourceId>,
        line_start_ins: Option<crate::graph::item_arena::SourceId>,
        maximum: crate::graph::item_arena::ItemId,
    ) -> Self {
        Self {
            action_item: ActionItemBase::with_value(
                instruction,
                line_start_ins,
                PRECEDENCE_PRIMARY,
                Some(maximum),
            ),
        }
    }

    /// The maximum operand (Java `value` field; always
    /// set by the constructor).
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "constructor always sets the wrapped value, as Java's super(value)"
    )]
    pub fn value(&self) -> crate::graph::item_arena::ItemRc {
        crate::graph::unit_arena::must_rc(
            self.action_item
                .base
                .value
                .expect("value set by constructor"),
        )
    }

    /// Java static result: `0` for non-positive maxima,
    /// else a random int below the maximum.
    #[must_use]
    pub fn java_get_result(maximum: &EcmaValue) -> EcmaValue {
        let maximum_int = maximum.to_int32();
        if maximum_int <= 0 {
            return EcmaValue::Number(0.0);
        }
        let value = RANDOM.with(|random| random.borrow_mut().next_int(maximum_int));
        EcmaValue::Number(f64::from(value))
    }
}

impl GraphTargetItem for RandomNumberActionItem {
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
        if let Some(value_id) = self.base().value {
            visitor.visit(value_id);
        }
    }

    fn tokens(&self, local_data: &LocalData) -> ItemTokens {
        ItemTokens::literal_as2(&format!(
            "random({})",
            self.value().tokens(local_data).render_as2()
        ))
    }

    fn get_result(&self) -> Option<EcmaValue> {
        let maximum = self.value().get_result()?;
        Some(Self::java_get_result(&maximum))
    }

    fn has_return_value(&self) -> bool {
        true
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
        other
            .as_any()
            .downcast_ref::<RandomNumberActionItem>()
            .is_some_and(|other_item| self.value().item_equals(&other_item.value()))
    }

    fn value_equals(&self, other: &crate::graph::item_arena::ItemRc) -> bool {
        other
            .as_any()
            .downcast_ref::<RandomNumberActionItem>()
            .is_some_and(|other_item| {
                crate::graph::graph_target_item::helpers::objects_value_equals_rc(
                    &self.value(),
                    &other_item.value(),
                )
            })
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

impl ActionItem for RandomNumberActionItem {
    fn action_item_base(&self) -> &ActionItemBase {
        &self.action_item
    }

    fn action_item_base_mut(&mut self) -> &mut ActionItemBase {
        &mut self.action_item
    }
}

impl SimpleValue for RandomNumberActionItem {
    fn is_simple_value(&self) -> bool {
        false
    }
}
