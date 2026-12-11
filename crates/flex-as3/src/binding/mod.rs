//! Bindable passes — the biggest code-shape changer.
//!
//! Java: `BindableFirstPassEvaluator` (collect: which classes/members
//! need wrappers, in `GenerativeExtension.parse1`) then
//! `BindableSecondPassEvaluator` (rewrite via `BindableProperty.vm`
//! template, in `parse2` after `TypeAnalyzer` reflection is ready).
//!
//! Rewrite summary per codegen'd accessor `p` of type `T`:
//! - instance `var p` → renamed backing `var _p` (static: same, plus
//!   static dispatcher); generated `get p():T { return this._p; }` and
//!   `set p(value:T):void { var oldValue:Object = this._p; if
//!   (oldValue !== value) { this._p = value;
//!   if (hasEventListener("propertyChange"))
//!   dispatchEvent(PropertyChangeEvent.createUpdateEvent(...)); } }`
//! - user getter/setter pair → keep getter, wrap setter body with the
//!   same oldValue/dispatch tail.
//! - class gains `implements IEventDispatcher` + private
//!   `_bindingEventDispatcher` + 5 delegating methods (or the static
//!   `_staticBindingEventDispatcher` + `staticEventDispatcher` getter
//!   when any accessor is static).

use crate::ast::{ClassDef, GetterDef, Member, Metadata, Program, VarDef};
use crate::passes::{ClassInfo, Diag};
use std::collections::HashMap;

mod dispatch;

/// One accessor selected for codegen.
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the Java Bindable accessor flags: static, prop-level, getter/setter-pair and user-managed are independent bits"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accessor {
    pub name: String,
    pub ty: String,
    pub is_static: bool,
    /// `true` when `[Bindable]` sat on the member itself.
    pub prop_level: bool,
    /// `true` when the user wrote their own getter/setter pair.
    pub is_getter_setter: bool,
    /// `true` when `[Bindable(event="…")]`: user-managed, no wrapper.
    pub user_managed: bool,
    pub backing_name: String,
}

/// Per-class collection result. Mirrors `BindableInfo` (+
/// `GenerativeClassInfo` accessor map).
#[derive(Debug, Clone, Default)]
pub struct BindableInfo {
    pub class_name: String,
    pub accessors: Vec<Accessor>,
    pub requires_static_dispatcher: bool,
    pub needs_iedispatcher: bool,
    pub needs_static_dispatcher: bool,
}

impl BindableInfo {
    #[must_use]
    pub fn backing(name: &str) -> String {
        format!("_{name}")
    }
}

/// First pass: collect [`BindableInfo`] per class.
///
/// Rules (from `BindableFirstPassEvaluator.evaluate`):
/// - class-level `[Bindable]` (no `event=`) registers every public,
///   non-const instance/static var + every getter/setter pair;
/// - member-level `[Bindable]` (no `event=`) registers that member;
/// - `[Bindable(event="…")]` marks user-managed: recorded, never
///   wrapped;
/// - `const` members and function-local vars are errors; `[Bindable]`
///   on a `[Managed]` class warns and is skipped (managed wins).
#[must_use]
pub fn first_pass(program: &Program) -> (HashMap<String, BindableInfo>, Vec<Diag>) {
    let mut map: HashMap<String, BindableInfo> = HashMap::new();
    let mut diags = vec![];

    for class in &program.classes {
        let managed = class.has_metadata("Managed");
        let class_bindable = class.metadata.iter().find(|m| m.id == "Bindable").cloned();
        if skip_class(
            class,
            managed,
            class_bindable.as_ref(),
            &mut map,
            &mut diags,
        ) {
            continue;
        }

        let mut info = BindableInfo {
            class_name: class.name.clone(),
            ..Default::default()
        };

        for member in &class.members {
            match member {
                Member::Var(v) => collect_var(
                    &mut info,
                    &mut diags,
                    &class.name,
                    class_bindable.is_some(),
                    managed,
                    v,
                ),
                Member::Getter(g) => {
                    collect_getter(&mut info, &mut diags, class, class_bindable.is_some(), g);
                }
                // Setters register via the Getter arm; methods are never bindable.
                Member::Setter(_) | Member::Method(_) => {}
            }
        }

        if keep_class(class_bindable.as_ref(), &info) {
            map.insert(class.name.clone(), info);
        }
    }

    ensure_class_entries(&mut map, program);

    (map, diags)
}

/// Class-level short-circuits: `[Bindable]` on a `[Managed]` class warns
/// and skips (managed wins); class-level `[Bindable(event=…)]` marks the
/// whole class user-managed with no codegen. Returns `true` when the
/// class is fully handled.
fn skip_class(
    class: &ClassDef,
    managed: bool,
    class_bindable: Option<&Metadata>,
    map: &mut HashMap<String, BindableInfo>,
    diags: &mut Vec<Diag>,
) -> bool {
    let Some(md) = class_bindable else {
        return false;
    };
    if managed {
        diags.push(Diag::warn(format!(
            "{}: [Bindable] on [Managed] class ignored",
            class.name
        )));
        return true;
    }
    if md.event_name().is_some() {
        // class-level with event: whole class user-managed, no codegen
        map.insert(
            class.name.clone(),
            BindableInfo {
                class_name: class.name.clone(),
                ..Default::default()
            },
        );
        return true;
    }
    false
}

/// One `var` member: const-with-`[Bindable]` is an error, `[Bindable(event=…)]`
/// records user-managed, otherwise class-level or member-level selection wraps.
fn collect_var(
    info: &mut BindableInfo,
    diags: &mut Vec<Diag>,
    class_name: &str,
    class_level: bool,
    managed: bool,
    v: &VarDef,
) {
    if v.is_const && dispatch::bindable_meta(&v.metadata).is_some() {
        diags.push(Diag::error(format!(
            "{class_name}::{}: [Bindable] not allowed on const",
            v.name
        )));
        return;
    }
    let prop = dispatch::bindable_meta(&v.metadata);
    let selected = if class_level {
        prop.is_none_or(|m| m.event_name().is_none()) && v.is_public && !v.is_const
    } else {
        prop.is_some_and(|m| m.event_name().is_none())
    };
    let user_managed = prop.is_some_and(|m| m.event_name().is_some());
    if user_managed {
        info.accessors.push(Accessor {
            name: v.name.clone(),
            ty: v.ty.clone(),
            is_static: v.is_static,
            prop_level: true,
            is_getter_setter: false,
            user_managed: true,
            backing_name: v.name.clone(),
        });
    } else if selected {
        if managed {
            diags.push(Diag::warn(format!(
                "{class_name}::{}: [Bindable] inside [Managed] class ignored",
                v.name
            )));
            return;
        }
        if v.is_static {
            info.requires_static_dispatcher = true;
        }
        info.accessors.push(Accessor {
            name: v.name.clone(),
            ty: v.ty.clone(),
            is_static: v.is_static,
            prop_level: prop.is_some(),
            is_getter_setter: false,
            user_managed: false,
            backing_name: BindableInfo::backing(&v.name),
        });
    }
}

/// One getter member: a selected getter with a setter registers the pair
/// (once); a lone `[Bindable]` getter warns.
fn collect_getter(
    info: &mut BindableInfo,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    class_level: bool,
    g: &GetterDef,
) {
    let has_setter = class
        .members
        .iter()
        .any(|m| matches!(m, Member::Setter(s) if s.name == g.name));
    let prop = dispatch::bindable_meta(&g.metadata);
    let selected = class_level || prop.is_some();
    if selected && has_setter {
        let user_managed = prop.is_some_and(|m| m.event_name().is_some());
        if !user_managed {
            if g.is_static {
                info.requires_static_dispatcher = true;
            }
            // avoid double-register when setter visited later
            if !info.accessors.iter().any(|a| a.name == g.name) {
                info.accessors.push(Accessor {
                    name: g.name.clone(),
                    ty: g.ty.clone(),
                    is_static: g.is_static,
                    prop_level: prop.is_some(),
                    is_getter_setter: true,
                    user_managed: false,
                    backing_name: BindableInfo::backing(&g.name),
                });
            }
        }
    } else if prop.is_some() && !has_setter {
        diags.push(Diag::warn(format!(
            "{}::{}: [Bindable] getter without setter ignored",
            class.name, g.name
        )));
    }
}

/// Keep classes that gained at least one codegen accessor, plus
/// class-level (possibly user-managed) markers.
fn keep_class(class_bindable: Option<&Metadata>, info: &BindableInfo) -> bool {
    class_bindable.is_some() || info.accessors.iter().any(|a| !a.user_managed)
}

/// Class-level `[Bindable]` guarantees infrastructure even with zero
/// properties (Java: `bindableInfo` created unconditionally).
fn ensure_class_entries(map: &mut HashMap<String, BindableInfo>, program: &Program) {
    for class in &program.classes {
        if class.has_metadata("Bindable")
            && !class.has_metadata("Managed")
            && !map.contains_key(&class.name)
        {
            map.insert(
                class.name.clone(),
                BindableInfo {
                    class_name: class.name.clone(),
                    ..Default::default()
                },
            );
        }
    }
}

/// Second pass: rewrite the tree from the first-pass plan. Mirrors
/// `BindableSecondPassEvaluator.evaluate(ClassDefinitionNode)` +
/// `GenerativeSecondPassEvaluator.modifySyntaxTree` (minus the
/// Velocity render: generated bodies are `body_summary` strings).
#[allow(
    clippy::implicit_hasher,
    reason = "driver-side reflection tables keyed by class name; the standard hasher is fixed"
)]
pub fn second_pass(
    program: &mut Program,
    plan: &HashMap<String, BindableInfo>,
    types: &HashMap<String, ClassInfo>,
) -> Vec<Diag> {
    let mut diags = vec![];
    for class in &mut program.classes {
        let Some(info) = plan.get(&class.name) else {
            continue;
        };
        let codegen: Vec<&Accessor> = info.accessors.iter().filter(|a| !a.user_managed).collect();
        if codegen.is_empty() {
            continue; // user-managed only: no tree change
        }

        let reflected = types.get(&class.name).cloned().unwrap_or_default();
        let already = reflected.implements("flash.events.IEventDispatcher")
            || class
                .interfaces
                .iter()
                .any(|i| i.contains("IEventDispatcher"));
        if !already {
            class
                .interfaces
                .push("flash.events.IEventDispatcher".into());
            for i in [
                "flash.events.Event",
                "flash.events.EventDispatcher",
                "flash.events.IEventDispatcher",
                "mx.events.PropertyChangeEvent",
            ] {
                if !class.imports.iter().any(|e| e == i) {
                    class.imports.push(i.into());
                }
            }
        }

        if info.requires_static_dispatcher {
            dispatch::ensure_static_dispatcher(class);
        } else {
            dispatch::ensure_instance_dispatcher(class);
        }

        for acc in codegen {
            dispatch::wrap_accessor(class, acc);
        }

        // warn on pre-existing IEventDispatcher methods we would clash with
        for m in ["addEventListener", "dispatchEvent"] {
            if reflected.defines_method(m)
                && !class
                    .members
                    .iter()
                    .any(|x| matches!(x, Member::Method(d) if d.name == m && d.generated))
            {
                diags.push(Diag::warn(format!(
                    "{}: existing {m} kept; dispatcher delegation skipped",
                    class.name
                )));
            }
        }
    }
    diags
}

/// Extension wiring: first pass on `parse1`, second on `parse2`
/// (needs `types` reflection, like Java's `TypeAnalyzer` step inside
/// `GenerativeExtension.parse2`).
pub struct BindableExtension {
    pub plan: HashMap<String, BindableInfo>,
}

impl BindableExtension {
    #[must_use]
    pub fn new() -> Self {
        Self {
            plan: HashMap::new(),
        }
    }
}

impl Default for BindableExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::passes::Extension for BindableExtension {
    fn slot(&self) -> crate::passes::Slot {
        crate::passes::Slot::Bindable
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let (plan, diags) = first_pass(program);
        self.plan = plan;
        diags
    }
    fn parse2(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        second_pass(program, &self.plan, types)
    }
}
