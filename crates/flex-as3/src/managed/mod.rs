//! Managed pass — `[Managed]` data-services wrappers.
//!
//! Java: `ManagedExtension` + `ManagedFirstPassEvaluator` +
//! `ManagedSecondPassEvaluator` (`ManagedProperty.vm`)
//! (`flex2/compiler/as3/managed/*.java`). Same `GenerativeExtension`
//! two-phase shape as Bindable.
//!
//! Behavior ported:
//! - parse1 registers every `[Managed]` class (class metadata first,
//!   then member-level modes — the Java evaluator forces that order by
//!   iterating the metadata set twice). Public, non-static, non-const
//!   vars and getter/setter pairs become accessors; `uid` must be
//!   `String` (`InvalidUIDType`), anything else is an error.
//!   `[Managed(destination="…")]` with lazy associations marks those
//!   props transient (they gain `[Transient]` instead of being
//!   serialized); without a services configuration it is a warning
//!   (`LazyAssociationsRequireServicesConfiguration`).
//! - Member-level `[Managed(mode=…)]` sets hierarchical (default) /
//!   association / manual; an unknown mode is an error
//!   (`InvalidManagedModeError`), conflicting modes on one property are
//!   errors (`ManagedModeConflictError`), manual-mode accessors are
//!   pruned (no codegen).
//! - `[Managed]` on a member of a non-`[Managed]` class is an error
//!   (`ManagedOnNonClassError`); `[Bindable]` inside a `[Managed]`
//!   class is a warning and skipped (same rule as [`crate::binding`]).
//! - parse2 adds `IManaged` + `IEventDispatcher` interfaces plus the
//!   managed imports, then wraps each accessor: the backing var is
//!   renamed `_<name>` and generated get/set delegate to
//!   `Managed.getProperty/setProperty` with uid/association bookkeeping
//!   (mirrors `ManagedProperty.vm`: `uid` special-casing, the
//!   `override` attribute check, transient/association predicates).
//!
//! Gap: `ManagedProperty.vm`'s full `IManaged` method surface
//! (`getUID/setUID`, association event wiring) is summarized in the
//! generated body strings, not emitted as real AS3 — the Codegen phase
//! owns real emitters.

use crate::ast::Program;
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

mod wrap;

/// Per-property codegen mode. Mirrors `ManagedClassInfo`
/// `MODE_HIER / MODE_ASSOC / MODE_MANUAL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ManagedMode {
    #[default]
    Hier,
    Assoc,
    Manual,
}

impl ManagedMode {
    fn from_str(mode: &str) -> Option<Self> {
        match mode {
            "hierarchical" => Some(ManagedMode::Hier),
            "association" => Some(ManagedMode::Assoc),
            "manual" => Some(ManagedMode::Manual),
            _ => None,
        }
    }
}

/// One wrapped property. Mirrors `GenerativeClassInfo.AccessorInfo` +
/// the `ManagedClassInfo` mode/transient bookkeeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedAccessor {
    pub name: String,
    pub ty: String,
    pub is_getter_setter: bool,
    pub mode: ManagedMode,
    /// Lazy-association props are `[Transient]`: not serialized.
    pub is_transient: bool,
    pub backing_name: String,
}

/// Per-class collection. Mirrors `ManagedClassInfo`.
#[derive(Debug, Clone, Default)]
pub struct ManagedInfo {
    pub class_name: String,
    pub accessors: Vec<ManagedAccessor>,
    pub destination: Option<String>,
}

/// First pass: collect [`ManagedInfo`] per `[Managed]` class.
///
/// `lazy` maps `destination -> association props` (Java:
/// `ServicesDependenciesWrapper.getLazyAssociations`); `None` means no
/// `--services` configuration was given.
#[allow(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
#[must_use]
pub fn first_pass(
    program: &Program,
    lazy: Option<&HashMap<String, Vec<String>>>,
) -> (HashMap<String, ManagedInfo>, Vec<Diag>) {
    let mut map: HashMap<String, ManagedInfo> = HashMap::new();
    let mut diags = vec![];

    // Class-level metadata first (Java iterates the metadata set twice).
    for class in &program.classes {
        wrap::register_class(&mut map, &mut diags, class, lazy);
    }

    // …then members.
    for class in &program.classes {
        // Member-level scan for wayward `[Managed]` tags.
        for member in &class.members {
            wrap::scan_member(&mut map, &mut diags, class, lazy, member);
        }
    }

    // Prune manual-mode accessors (Java drops them from the map).
    for info in map.values_mut() {
        info.accessors.retain(|a| a.mode != ManagedMode::Manual);
    }
    (map, diags)
}

/// One class-level `[Managed]` registration (destination + lazy warning).
/// Second pass: rewrite the tree from the first-pass plan. Mirrors
/// `ManagedSecondPassEvaluator` + `ManagedProperty.vm`.
#[allow(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn second_pass(
    program: &mut Program,
    plan: &HashMap<String, ManagedInfo>,
    types: &HashMap<String, ClassInfo>,
) -> Vec<Diag> {
    let diags = vec![];
    for class in &mut program.classes {
        let Some(info) = plan.get(&class.name) else {
            continue;
        };
        if info.accessors.is_empty() {
            continue;
        }
        let reflected = types.get(&class.name).cloned().unwrap_or_default();
        for (iface, short) in [
            ("flash.events.IEventDispatcher", "IEventDispatcher"),
            ("mx.data.IManaged", "IManaged"),
        ] {
            if !reflected.interfaces.iter().any(|i| i == iface)
                && !class.interfaces.iter().any(|i| i.contains(short))
            {
                class.interfaces.push(iface.into());
            }
        }
        for import in [
            "flash.events.Event",
            "flash.events.EventDispatcher",
            "mx.events.PropertyChangeEvent",
            "mx.data.IManaged",
            "mx.data.utils.Managed",
            "mx.utils.UIDUtil",
        ] {
            if !class.imports.iter().any(|e| e == import) {
                class.imports.push(import.into());
            }
        }
        wrap::ensure_managed_dispatcher(class);
        for acc in &info.accessors {
            wrap::wrap_managed(class, acc);
        }
    }
    diags
}

/// Java `ManagedExtension` (+`ManagedFirst/SecondPassEvaluator`).
pub struct ManagedExtension {
    pub plan: HashMap<String, ManagedInfo>,
    /// `destination -> lazy association props` (Java:
    /// `ServicesDependenciesWrapper`). `None` = no `--services`.
    pub lazy: Option<HashMap<String, Vec<String>>>,
}

impl ManagedExtension {
    #[must_use]
    pub fn new() -> Self {
        Self {
            plan: HashMap::new(),
            lazy: None,
        }
    }

    #[must_use]
    pub fn with_lazy(lazy: HashMap<String, Vec<String>>) -> Self {
        Self {
            plan: HashMap::new(),
            lazy: Some(lazy),
        }
    }
}

impl Default for ManagedExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl Extension for ManagedExtension {
    fn slot(&self) -> Slot {
        Slot::Managed
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let (plan, diags) = first_pass(program, self.lazy.as_ref());
        self.plan = plan;
        diags
    }
    fn parse2(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        second_pass(program, &self.plan, types)
    }
}
