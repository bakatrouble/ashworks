// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `flash/action/deobfuscation/ActionDeobfuscator.java`:
//! the AS1/2 deobfuscator — symbolically executes
//! constant action prefixes (`executeActions`
//! interpreter in `execute`), folds them into
//! literal replacements (`replace`), and iterates
//! the passes (`passes`) until fixpoint.
//!
//! Split map: this module holds the driver +
//! listener hooks + shared helpers; `pools`
//! holds constant-pool tracking and fake-function
//! harvesting; `execute` the interpreter;
//! `results` the capture type; `replace` the
//! replacement construction; `passes` the
//! optimization passes.
//!
//! Documented deviations: Java `InterruptedException`
//! / `CancellableWorker` checks dropped; the
//! reader's catch-all around `actionListParsed`
//! is dropped (ported passes decline by returning
//! `false` instead of throwing); arena indices
//! replace Java `ActionItem` identity (sets/maps
//! keyed by index); Configuration values are
//! shipped-default stand-ins below.

/// Backward literal-run analysis (split).
pub mod analysis;
/// Interpreter (`executeActions`).
pub mod execute;
/// Optimization passes.
pub mod passes;
/// Constant-pool tracking + fake functions.
pub mod pools;
/// Result replacement construction.
pub mod replace;
/// Interpreter capture type.
pub mod results;
/// `executeActions` whitelist (split).
pub mod whitelist;

use crate::flash::action::action::Action;
use crate::flash::action::action_list::ActionList;
use crate::flash::action::fastactionlist::FastActionList;
use crate::flash::action::model::action_item::is_valid_name;
use crate::flash::action::reader::fix::store_size;
use crate::flash::action::reader::list::container_sizes;
use crate::flash::action::reader::pools::fix_constant_pools;
use crate::flash::action::swf4::push::PushValue;
use crate::flash::action::swf5::ActionWith;
use crate::flash::action::swf5::field::ActionDefineFunction;
use crate::flash::action::swf7::field::ActionDefineFunction2;
use crate::flash::action::swf7::try_action::ActionTry;
use crate::flash::helpers::swf_decompiler_plugin::SWFDecompilerListener;
use crate::flash::swf::container::Swf;
use crate::graph::model::false_item::FalseItem;
use crate::graph::model::push_item::PushItem;

/// Shipped default of
/// `Configuration.deobfuscateAs12RemoveInvalidNamesAssignments`
/// (`@ConfigurationDefaultBoolean(false)`).
pub const DEOBFUSCATE_AS12_REMOVE_INVALID_NAMES_ASSIGNMENTS: bool = false;

/// Shipped default of
/// `Configuration.as12DeobfuscatorExecutionLimit`
/// (`@ConfigurationDefaultInt(10000)`).
pub const AS12_DEOBFUSCATOR_EXECUTION_LIMIT: i32 = 10000;

/// ActionScript 1/2 deobfuscator (Java
/// `ActionDeobfuscator`).
pub struct ActionDeobfuscator;

impl Default for ActionDeobfuscator {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionDeobfuscator {
    /// Constructs the deobfuscator (Java constructor).
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Runs the deobfuscation passes over a parsed
    /// action list (Java `actionListParsed`).
    pub fn action_list_parsed(&self, actions: &mut ActionList) {
        let mut fast = FastActionList::new(actions);
        passes::remove_immediately_exited_try_headers(&mut fast);
        fast.remove_unknown_actions();
        fast.expand_pushes();
        let fake_functions = pools::get_fake_function_results(&mut fast);
        passes::remove_obfuscation_at_entry(&mut fast, &fake_functions);
        passes::remove_obfuscation_in_flow_order(&mut fast, &fake_functions);
        let mut changed = true;
        let mut use_variables = false;
        while changed {
            while changed {
                changed = passes::remove_get_times(&mut fast);
                changed |=
                    passes::remove_obfuscation_ifs(&mut fast, &fake_functions, use_variables);
                actions.set_actions(fast.to_action_list().actions);
                // Java shares action objects between
                // the fast list and the action list, so
                // pool stamps from fixConstantPools are
                // visible in both; the port's arena
                // clones, so rebuild the fast list
                // after a pool-changing fix.
                let fixed = fix_constant_pools(&mut actions.actions);
                if fixed {
                    fast = FastActionList::new(actions);
                }
                changed |= fixed;
                if !changed && !use_variables {
                    use_variables = true;
                    changed = true;
                }
            }
            if DEOBFUSCATE_AS12_REMOVE_INVALID_NAMES_ASSIGNMENTS {
                changed = analysis::remove_obfuscated_unused_variables(&mut fast);
                actions.set_actions(fast.to_action_list().actions);
            }
        }
    }

    /// Strips a leading `false` push from a fresh
    /// tree (Java `actionTreeCreated`).
    pub fn action_tree_created(&self, tree: &mut Vec<crate::graph::item_arena::ItemId>) {
        let is_false_push = tree.first().is_some_and(|&first| {
            crate::graph::item_arena::with_item(first, |item| {
                item.as_any()
                    .downcast_ref::<PushItem>()
                    .and_then(PushItem::value)
                    .is_some_and(|vid| {
                        crate::graph::item_arena::with_item(vid, |inner| {
                            inner.as_any().downcast_ref::<FalseItem>().is_some()
                        })
                        .unwrap_or(false)
                    })
            })
            .unwrap_or(false)
        });
        if is_false_push {
            tree.remove(0);
        }
    }

    /// IR-tree form of `action_tree_created` (step-7
    /// flip): strip a leading `§§push(false)`.
    pub fn action_tree_created_stmt(&self, tree: &mut Vec<crate::ir::Stmt>) {
        let is_false_push = tree.first().is_some_and(|first| {
            matches!(first, crate::ir::Stmt::Push { value: Some(value), .. } if matches!(value.kind, crate::ir::ExprKind::Lit(crate::ir::Lit::Bool(false))))
        });
        if is_false_push {
            tree.remove(0);
        }
    }
}

impl SWFDecompilerListener for ActionDeobfuscator {
    fn action_list_parsed(&self, actions: &mut ActionList, _swf: Option<&Swf>) {
        ActionDeobfuscator::action_list_parsed(self, actions);
    }

    fn action_tree_created(
        &self,
        tree: &mut Vec<crate::graph::item_arena::ItemId>,
        _swf: Option<&Swf>,
    ) {
        ActionDeobfuscator::action_tree_created(self, tree);
    }
}

/// Whether a name is obfuscated/fake (Java
/// `isFakeName` over `IdentifiersDeobfuscation`).
pub(super) fn is_fake_name(name: &str) -> bool {
    !is_valid_name(name, &[])
}

/// Whether a container header may be skipped at
/// script entry (Java
/// `canSkipContainerBoundaryAtScriptEntry`).
pub(super) fn can_skip_container_boundary_at_entry(action: &dyn Action) -> bool {
    let any = action.as_any();
    any.downcast_ref::<ActionWith>().is_some()
        || any.downcast_ref::<ActionDefineFunction>().is_some()
        || any.downcast_ref::<ActionDefineFunction2>().is_some()
        || any.downcast_ref::<ActionTry>().is_some()
}

/// Whether the action is a graph container
/// (Java `instanceof GraphSourceItemContainer`).
pub(super) fn is_container_action(action: &dyn Action) -> bool {
    container_sizes(action).is_some()
}

/// Whether the action stores following actions
/// (Java `instanceof ActionStore`).
pub(super) fn is_store_action(action: &dyn Action) -> bool {
    store_size(action).is_some()
}

/// String form of a push value (Java
/// `EcmaScript.toString(value, constantPool)`:
/// resolved pool string or the literal form).
pub(super) fn push_value_to_string(value: &PushValue, pool: Option<&[String]>) -> String {
    if let PushValue::Constant(index) = value
        && let Some(pooled) =
            pool.and_then(|pool| usize::try_from(index.index).ok().and_then(|i| pool.get(i)))
    {
        return pooled.clone();
    }
    crate::flash::action::execute::literal_to_ecma(value).to_string_value()
}
