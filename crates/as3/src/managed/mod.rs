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
//! - parse2 mirrors the `ManagedProperty.vm` template order:
//!   non-uid wrappers, the IManaged section (generated `uid` pair
//!   over the hash-mangled backing plus `referencedIds`/
//!   `destination`), then the IEventDispatcher delegation section
//!   (`_eventDispatcher`). Both interface sections generate for
//!   every `[Managed]` class even with zero accessors; only
//!   `mx.data.IManaged` joins the class's interface list (the
//!   dispatcher surface arrives through it). Backings reuse the
//!   Bindable Java-hash mangling (`_<hash><name>`); pair originals
//!   rename (never drop) on both sides and the generated accessors
//!   invoke them. Class-level `[Managed]` metadata stays on the
//!   class trait; member `[Managed]` strips only from the pair's
//!   definition node and patches onto the generated accessor.
//!
//! Gap: with destination/lazy associations in play, the
//! `ManagedExtension.lazy` wiring (transient-via-services) is not
//! driven by the driver yet, as before.

use crate::ast::Program;
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

mod gen_surface;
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
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors the Java ManagedClassInfo flags: pair, explicit-mode, transient and definition-side are independent bits"
)]
pub struct ManagedAccessor {
    pub name: String,
    pub ty: String,
    pub is_getter_setter: bool,
    pub mode: ManagedMode,
    /// An explicit member-level `[Managed(mode=…)]` was recorded
    /// (conflict detection across a getter/setter pair).
    pub mode_explicit: bool,
    /// Lazy-association props are `[Transient]`: not serialized.
    pub is_transient: bool,
    pub backing_name: String,
    /// Pairs: the first-registered node (`definitionNode`) whose
    /// `[Managed]` marker the second pass strips.
    pub definition_is_getter: bool,
}

/// Per-class collection. Mirrors `ManagedClassInfo`.
#[derive(Debug, Clone, Default)]
pub struct ManagedInfo {
    pub class_name: String,
    pub accessors: Vec<ManagedAccessor>,
    pub destination: Option<String>,
    /// Second-pass decisions (template sections to generate).
    pub needs_imanaged: bool,
    pub needs_event_dispatcher: bool,
}

/// First pass: collect [`ManagedInfo`] per `[Managed]` class.
///
/// `lazy` maps `destination -> association props` (Java:
/// `ServicesDependenciesWrapper.getLazyAssociations`); `None` means no
/// `--services` configuration was given.
#[expect(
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

    // …then registration (manageable members join the plan)…
    for class in &program.classes {
        for member in &class.members {
            wrap::register_member(&mut map, &mut diags, class, lazy, member);
        }
    }

    // …then the member-mode loop (wayward tags error here).
    for class in &program.classes {
        for member in &class.members {
            wrap::scan_mode_member(&mut map, &mut diags, class, member);
        }
    }

    // Prune manual-mode accessors (Java drops them from the map).
    for info in map.values_mut() {
        info.accessors.retain(|a| a.mode != ManagedMode::Manual);
    }
    (map, diags)
}

/// Whether `class` already implements `iface` — own/reflected
/// interfaces plus the intra-unit superclass chain at its current
/// (possibly already-rewritten) state, mirroring Java's
/// second-pass-ordered `TypeAnalyzer` reflection.
fn already_implements(
    class: &crate::ast::ClassDef,
    program: &Program,
    types: &HashMap<String, ClassInfo>,
    iface: &str,
    short: &str,
) -> bool {
    if class.interfaces.iter().any(|i| i.contains(short)) {
        return true;
    }
    if types.get(&class.name).is_some_and(|r| r.implements(iface)) {
        return true;
    }
    let by_name: HashMap<&str, &crate::ast::ClassDef> = program
        .classes
        .iter()
        .map(|c| (c.name.as_str(), c))
        .collect();
    let mut cursor = class.super_class.as_deref();
    for _ in 0..64 {
        let Some(base) = cursor else { break };
        let short_base = base.rsplit('.').next().unwrap_or(base);
        let Some(parent) = by_name.get(base).or_else(|| by_name.get(short_base)) else {
            break;
        };
        if parent.interfaces.iter().any(|i| i.contains(short)) {
            return true;
        }
        if types.get(&parent.name).is_some_and(|r| r.implements(iface)) {
            return true;
        }
        cursor = parent.super_class.as_deref();
    }
    false
}

/// Second pass: rewrite the tree from the first-pass plan. Mirrors
/// `ManagedSecondPassEvaluator` + `ManagedProperty.vm` template
/// order: non-uid wrappers, IManaged section (uid pair + internal
/// vars) when the interface must be implemented, then the
/// IEventDispatcher section. Infrastructure is generated for every
/// `[Managed]` class, even with zero accessors.
#[expect(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn second_pass(
    program: &mut Program,
    plan: &mut HashMap<String, ManagedInfo>,
    types: &HashMap<String, ClassInfo>,
) -> Vec<Diag> {
    let mut diags = vec![];
    // Snapshot superclass links: `already_implements` needs the
    // program, while the loop mutates it class by class.
    for idx in 0..program.classes.len() {
        let class_name = program.classes[idx].name.clone();
        let Some(info) = plan.get_mut(&class_name) else {
            continue;
        };
        let reflected = types.get(&class_name).cloned().unwrap_or_default();
        let (already_dispatcher, already_managed) = {
            let class = &program.classes[idx];
            (
                already_implements(
                    class,
                    program,
                    types,
                    "flash.events.IEventDispatcher",
                    "IEventDispatcher",
                ),
                already_implements(class, program, types, "mx.data.IManaged", "IManaged"),
            )
        };
        info.needs_event_dispatcher = !already_dispatcher;
        info.needs_imanaged = !already_managed;
        if info.needs_event_dispatcher
            && let Some(m) = [
                "addEventListener",
                "dispatchEvent",
                "hasEventListener",
                "removeEventListener",
                "willTrigger",
            ]
            .iter()
            .find(|m| reflected.defines_method(m))
        {
            diags.push(Diag::error(format!(
                "{class_name}: existing method {m} conflicts with IEventDispatcher implementation"
            )));
            info.needs_event_dispatcher = false;
            info.needs_imanaged = false;
            continue;
        }
        let needs_imanaged = info.needs_imanaged;
        let needs_dispatcher = info.needs_event_dispatcher;
        let uid_acc = info.accessors.iter().find(|a| a.name == "uid").cloned();
        let class = &mut program.classes[idx];
        if needs_imanaged && !class.interfaces.iter().any(|i| i.contains("IManaged")) {
            class.interfaces.push("mx.data.IManaged".into());
        }
        for import in [
            "flash.events.Event",
            "flash.events.EventDispatcher",
            "flash.events.IEventDispatcher",
            "mx.events.PropertyChangeEvent",
            "mx.data.IManaged",
            "mx.data.utils.Managed",
            "mx.utils.UIDUtil",
            "mx.core.mx_internal",
        ] {
            if !class.imports.iter().any(|e| e == import) {
                class.imports.push(import.into());
            }
        }
        let wrappers: Vec<ManagedAccessor> = info
            .accessors
            .iter()
            .filter(|a| a.name != "uid")
            .cloned()
            .collect();
        for acc in &wrappers {
            gen_surface::wrap_managed(class, acc);
        }
        if let Some(uid) = &uid_acc {
            gen_surface::rename_managed_originals(class, uid);
        }
        if needs_imanaged {
            gen_surface::add_imanaged_section(class, uid_acc.as_ref());
        }
        if needs_dispatcher {
            gen_surface::ensure_managed_dispatcher(class);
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
        second_pass(program, &mut self.plan, types)
    }
}
