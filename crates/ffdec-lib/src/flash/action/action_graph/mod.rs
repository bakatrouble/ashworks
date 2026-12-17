// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `ActionGraph` (AS1/2 graph): the `Graph`
//! subclass hooks/state for action code, mirroring
//! the `AVM2Graph` shape (state struct installed as
//! the `GraphHooks` object).
//!
//! Documented deviations:
//! - `ActionScript2ClassDetector` (DoInitAction class
//!   detection in `translate`) is deferred with the
//!   AS2 class-model slice; the post-detection
//!   push promotion still runs.
//! - `maxTempIndex` is mirrored into the hooks state
//!   at translation start (AllocateFrameLoadedFlag
//!   names stay unique via the reserved-name set;
//!   the counter is not written back into the local
//!   data cell).
//! - Register-usage read identity compares by
//!   action address (port actions are cloned at
//!   boundaries), as elsewhere.

pub mod before_loops;
pub mod chains;
pub mod check_hook;
pub mod container;
pub mod copied_key;
pub mod final_process;
pub mod for_in;
pub mod frame_loaded;
pub mod hooks;
pub mod make_commands;
pub mod parts_to_tree;
pub mod registers_up;
pub mod second_pass;
pub mod short_circuit;
pub mod tell_target;
pub mod translate;
pub mod wait_body;

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use crate::graph::graph::Graph;
use crate::graph::graph::print_state::format_address;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::GraphTargetItem;

use super::action_graph_source::{
    ActionGraphSource, SharedActionItems, SharedActions, SharedRegNames,
};
use super::action_graph_target_dialect::ActionGraphTargetDialect;
use super::action_list::ActionList;
use super::action_list::adr2ip;
use super::action_local_data::UninitializedClassTraits;
use super::action_register_usage::ActionRegisterUsage;
use super::action_second_pass::ActionSecondPassData;
use super::swf5::field::ActionDefineFunction;
use super::swf7::field::ActionDefineFunction2;

/// AS1/2 graph hooks/state (Java `ActionGraph extends
/// Graph`; the port's `Graph` carries this as its
/// `GraphHooks` object).
pub struct ActionGraph {
    /// Graph source (Java `code` narrowed).
    pub source: Rc<ActionGraphSource>,
    /// Needs uninitialized class fields detection
    /// (Java constructor arg).
    pub needs_uninitialized_class_fields_detection: bool,
    /// Uninitialized class traits (Java
    /// `uninitializedClassTraits`).
    pub uninitialized_class_traits: Rc<RefCell<UninitializedClassTraits>>,
    /// Inside DoInitAction (Java `insideDoInitAction`).
    pub inside_do_init_action: bool,
    /// Inside a function (Java `insideFunction`).
    pub inside_function: bool,
    /// With/try sections share the operand stack
    /// (Java `sharesOperandStack`).
    pub shares_operand_stack: RefCell<bool>,
    labels_of_removed_gotos: RefCell<HashSet<String>>,
    register_usage: RefCell<Option<Rc<ActionRegisterUsage>>>,
    max_temp_index: RefCell<i32>,
    frame_loaded_scope: RefCell<Option<Vec<Box<dyn GraphTargetItem>>>>,
    frame_loaded_reserved_names: RefCell<Option<HashSet<String>>>,
    recursive_function_entries: RefCell<Vec<GraphPartRef>>,
    prepared_second_pass: RefCell<Option<ActionSecondPassData>>,
}

impl std::fmt::Debug for ActionGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionGraph")
            .field("inside_do_init_action", &self.inside_do_init_action)
            .field("inside_function", &self.inside_function)
            .field(
                "has_register_usage",
                &self.register_usage.borrow().is_some(),
            )
            .finish_non_exhaustive()
    }
}

impl ActionGraph {
    /// Builds the graph (Java constructor): source +
    /// hooks installed.
    #[must_use]
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java ActionGraph constructor"
    )]
    pub fn make_graph(
        needs_uninitialized_class_fields_detection: bool,
        uninitialized_class_traits: UninitializedClassTraits,
        path: &str,
        inside_do_init_action: bool,
        inside_function: bool,
        code: SharedActions,
        register_names: SharedRegNames,
        variables: SharedActionItems,
        functions: SharedActionItems,
        version: i32,
        charset: &str,
        start_ip: i32,
    ) -> (Graph, Rc<Self>) {
        let source = Rc::new(ActionGraphSource::new(
            path,
            inside_do_init_action,
            code,
            version,
            register_names,
            variables,
            functions,
            charset,
            start_ip,
        ));
        let state = Rc::new(Self {
            source: source.clone(),
            needs_uninitialized_class_fields_detection,
            uninitialized_class_traits: Rc::new(RefCell::new(uninitialized_class_traits)),
            inside_do_init_action,
            inside_function,
            shares_operand_stack: RefCell::new(false),
            labels_of_removed_gotos: RefCell::new(HashSet::new()),
            register_usage: RefCell::new(None),
            max_temp_index: RefCell::new(0),
            frame_loaded_scope: RefCell::new(None),
            frame_loaded_reserved_names: RefCell::new(None),
            recursive_function_entries: RefCell::new(Vec::new()),
            prepared_second_pass: RefCell::new(None),
        });
        let hooks: Rc<dyn crate::graph::graph::hooks_trait::GraphHooks> = state.clone();
        let graph = Graph::new_with_hooks(
            Some(ActionGraphTargetDialect::instance()),
            Some(source as Rc<dyn GraphSource>),
            Vec::new(),
            start_ip,
            hooks,
        );
        (graph, state)
    }

    /// Whether uninitialized-class-fields detection
    /// is needed (Java `doesNeedUninitializedClassFieldsDetection`).
    #[must_use]
    pub fn does_need_uninitialized_class_fields_detection(&self) -> bool {
        self.needs_uninitialized_class_fields_detection
    }

    /// Uninitialized class traits (Java
    /// `getUninitializedClassTraits`).
    #[must_use]
    pub fn get_uninitialized_class_traits(&self) -> UninitializedClassTraits {
        self.uninitialized_class_traits.borrow().clone()
    }

    /// Inside DoInitAction (Java `isInsideDoInitAction`).
    #[must_use]
    pub fn is_inside_do_init_action(&self) -> bool {
        self.inside_do_init_action
    }

    /// Register usage (Java `getRegisterUsage`).
    #[must_use]
    pub fn get_register_usage(&self) -> Option<Rc<ActionRegisterUsage>> {
        self.register_usage.borrow().clone()
    }

    /// Installs register usage (Java field write in
    /// `translateViaGraphOnce`).
    pub fn set_register_usage(&self, usage: Option<Rc<ActionRegisterUsage>>) {
        *self.register_usage.borrow_mut() = usage;
    }

    /// Seeds the mirrored max-temp counter (Java
    /// `translate` reads `localData.maxTempIndex`).
    pub fn seed_max_temp_index(&self, value: i32) {
        *self.max_temp_index.borrow_mut() = value;
    }

    /// Next frame-loaded temp flag name (Java
    /// `allocateFrameLoadedFlag`).
    pub fn allocate_frame_loaded_flag(&self) -> String {
        if self.frame_loaded_reserved_names.borrow().is_none() {
            let mut reserved: HashSet<String> = HashSet::new();
            if let Some(scope) = self.frame_loaded_scope.borrow().as_ref() {
                for item in scope {
                    collect_direct_strings(item.as_ref(), &mut reserved);
                }
            }
            *self.frame_loaded_reserved_names.borrow_mut() = Some(reserved);
        }
        loop {
            let mut counter = self.max_temp_index.borrow_mut();
            *counter += 1;
            let name = format!("_temp_{counter}");
            drop(counter);
            let mut reserved = self.frame_loaded_reserved_names.borrow_mut();
            if let Some(set) = reserved.as_mut()
                && set.insert(name.clone())
            {
                return name;
            }
        }
    }

    /// Records the frame-loaded scope output (Java
    /// `finalProcessStack` field write).
    pub fn set_frame_loaded_scope(&self, output: Vec<Box<dyn GraphTargetItem>>) {
        *self.frame_loaded_scope.borrow_mut() = Some(output);
    }

    /// Whether a part is a recursive function entry
    /// (Java `recursiveFunctionEntries`).
    pub fn is_recursive_function_entry(&self, part: &GraphPartRef) -> bool {
        self.recursive_function_entries
            .borrow()
            .iter()
            .any(|candidate| Rc::ptr_eq(candidate, part))
    }

    /// Adds a recursive function entry; returns true
    /// when newly added (Java `Set.add`).
    pub fn add_recursive_function_entry(&self, part: &GraphPartRef) -> bool {
        let mut entries = self.recursive_function_entries.borrow_mut();
        if entries.iter().any(|candidate| Rc::ptr_eq(candidate, part)) {
            false
        } else {
            entries.push(part.clone());
            true
        }
    }

    /// Labels of removed gotos (Java
    /// `labelsOfRemovedGotos`).
    pub fn labels_of_removed_gotos(&self) -> RefCellGuardLabels<'_> {
        RefCellGuardLabels(self.labels_of_removed_gotos.borrow_mut())
    }

    /// Stashes prepared second-pass data (Java
    /// `prepareSecondPass` return payload, carried
    /// beside the base `SecondPassData`).
    pub fn stash_prepared_second_pass(&self, data: ActionSecondPassData) {
        *self.prepared_second_pass.borrow_mut() = Some(data);
    }

    /// Takes stashed prepared second-pass data.
    pub fn take_prepared_second_pass(&self) -> Option<ActionSecondPassData> {
        self.prepared_second_pass.borrow_mut().take()
    }

    /// Sub-graphs for function containers (Java
    /// `getSubGraphs`).
    #[must_use]
    pub fn build_sub_graphs(&self) -> Vec<(String, Graph)> {
        let mut ret: Vec<(String, Graph)> = Vec::new();
        let complete = self.source.get_complete_actions();
        let charset = self.source.get_charset().to_string();
        let version = self.source.version;
        let actions = self.source.get_actions();
        let borrowed_actions = actions.borrow();
        let borrowed_complete = complete.borrow();
        let mut ip: i32 = 0;
        for action in borrowed_actions.iter() {
            let any = action.as_any();
            let function_name = any
                .downcast_ref::<ActionDefineFunction>()
                .map(|df| df.function_name.clone())
                .or_else(|| {
                    any.downcast_ref::<ActionDefineFunction2>()
                        .map(|df2| df2.function_name.clone())
                });
            if let Some(function_name) = function_name
                && let Some((header, sizes)) = action.action_container_window()
            {
                let mut end_addr = action.get_address() + header;
                let mut outs: Vec<Vec<Box<dyn super::action::Action>>> = Vec::new();
                let mut start_ips: Vec<i32> = Vec::new();
                for size in &sizes {
                    if *size == 0 {
                        outs.push(Vec::new());
                        start_ips.push(0);
                        continue;
                    }
                    let start_ip = adr2ip(&borrowed_complete, end_addr);
                    let end_ip = adr2ip(&borrowed_complete, end_addr + size);
                    assert!(
                        start_ip >= 0 && end_ip >= start_ip,
                        "Invalid action container range {}-{}",
                        end_addr,
                        end_addr + size
                    );
                    start_ips.push(start_ip);
                    let end_index = usize::try_from(end_ip).unwrap_or(borrowed_complete.len());
                    let slice: Vec<Box<dyn super::action::Action>> = borrowed_complete
                        .iter()
                        .take(end_index)
                        .map(|item| item.clone_box())
                        .collect();
                    outs.push(slice);
                    end_addr += size;
                }
                for (index, slice) in outs.into_iter().enumerate() {
                    // Java wraps the slice in an ActionList
                    // (charset carried, version from subList ctor).
                    let list = ActionList {
                        actions: slice,
                        charset: charset.clone(),
                        version,
                        deobfuscation_mode: 0,
                        file_data: Vec::new(),
                    };
                    let (subgraph, subgraph_state) = Self::make_graph(
                        self.needs_uninitialized_class_fields_detection,
                        self.uninitialized_class_traits.borrow().clone(),
                        "",
                        false,
                        false,
                        std::rc::Rc::new(RefCell::new(list.actions)),
                        std::rc::Rc::new(RefCell::new(std::collections::HashMap::new())),
                        std::rc::Rc::new(RefCell::new(std::collections::HashMap::new())),
                        std::rc::Rc::new(RefCell::new(std::collections::HashMap::new())),
                        version,
                        &charset,
                        start_ips[index],
                    );
                    subgraph_state
                        .source
                        .set_complete_actions(std::rc::Rc::new(RefCell::new(
                            borrowed_complete
                                .iter()
                                .map(|item| item.clone_box())
                                .collect(),
                        )));
                    let label = format!(
                        "loc{}: function {}",
                        format_address(self.source.pos2adr(ip)),
                        function_name
                    );
                    ret.push((label, subgraph));
                }
            }
            ip += 1;
        }
        ret
    }
}

/// Borrow guard over the removed-goto labels set.
pub struct RefCellGuardLabels<'a>(std::cell::RefMut<'a, HashSet<String>>);

impl std::ops::Deref for RefCellGuardLabels<'_> {
    type Target = HashSet<String>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for RefCellGuardLabels<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Collects direct-value string constants under an
/// item (Java allocateFrameLoadedFlag visitor, which
/// checks each item and recurses into its subs).
fn collect_direct_strings(item: &dyn GraphTargetItem, reserved: &mut HashSet<String>) {
    if let Some(dv) = item
        .as_any()
        .downcast_ref::<super::model::direct_value_action_item::DirectValueActionItem>()
        && dv.is_string()
        && let Some(text) = dv.get_as_string()
    {
        reserved.insert(text);
    }
    for sub in item.get_all_sub_items() {
        collect_direct_strings(sub.as_ref(), reserved);
    }
}
