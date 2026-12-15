//! Bindable passes — the biggest code-shape changer.
//!
//! Java: `BindableFirstPassEvaluator` (collect, in `parse1`) then
//! `BindableSecondPassEvaluator` (`BindableProperty.vm` template
//! spliced into the class in `parse2`). Per accessor: var → backing
//! slot (mangled `_hashname`) plus generated get/set; getter/setter
//! pair → user setter renamed to the mangled name (kept, invoked by
//! the generated setter), user getter kept. Classes gaining
//! accessors implement `IEventDispatcher` (unless already) with the
//! `_bindingEventDispatcher` delegation (plus static dispatcher).

use crate::ast::{ClassDef, GetterDef, Member, Metadata, Program, VarDef, Visibility};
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
    pub vis: Visibility,
    /// `true` when `[Bindable]` sat on the member itself.
    pub prop_level: bool,
    /// `true` when the user wrote their own getter/setter pair.
    pub is_getter_setter: bool,
    /// `true` when `[Bindable(event="…")]`: user-managed, no wrapper.
    pub user_managed: bool,
    pub backing_name: String,
    /// Getter/setter pairs: the first-registered node (`definitionNode`
    /// in Java) whose `[Bindable]` the second pass strips.
    pub definition_is_getter: bool,
}

/// Per-class collection result. Mirrors `BindableInfo` (+
/// `GenerativeClassInfo` accessor map).
#[allow(
    clippy::struct_excessive_bools,
    reason = "mirrors the Java BindableInfo flags: class-level, static-required, and the two second-pass need bits are independent"
)]
#[derive(Debug, Clone, Default)]
pub struct BindableInfo {
    pub class_name: String,
    pub accessors: Vec<Accessor>,
    /// Class-level empty `[Bindable]`: infrastructure is generated
    /// even with zero codegen accessors (Java creates `bindableInfo`
    /// unconditionally for such classes).
    pub class_level: bool,
    pub requires_static_dispatcher: bool,
    pub needs_iedispatcher: bool,
    pub needs_static_dispatcher: bool,
    /// Java's ASC graph carries an `IEventDispatcher` inheritance edge
    /// for this class (its shallow implements check fails) even though
    /// flattened reflection already sees the interface and no trait is
    /// emitted — recorded for report pres synthesis, never added to
    /// `class.interfaces`.
    pub pres_iedispatcher: bool,
}

impl BindableInfo {
    /// Mangled backing-field prefix: `"_" + Math.abs(name.hashCode())
    /// + name` (`GenerativeClassInfo.mangledPrefix`,
    /// `GenerativeClassInfo.java:450`, used for both
    /// `AccessorInfo.getBackingPropertyName` and the static
    /// `mangledName`, `:458`).
    ///
    /// The hash is the Java `String.hashCode()` over UTF-16 code
    /// units with wrapping `i32` arithmetic, rendered via Java
    /// `Math.abs` semantics (`i32::MIN` maps to itself, so that one
    /// name keeps the `-` sign Java would emit). Reproducing the
    /// exact digits — not just the shape — keeps generated ABC
    /// string-pool entries byte-length-identical to the reference,
    /// so link-report script sizes match without masking. The
    /// property suffix keeps backing names distinct even if two
    /// hashes collide, and the leading `_` + digits keeps the name
    /// from colliding with the property itself.
    #[must_use]
    pub fn backing(name: &str) -> String {
        let hash = flex_css::java_hash::java_string_hash(name);
        format!("_{}{name}", flex_css::java_hash::java_abs(hash))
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
            class_level: class_bindable.is_some(),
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
                Member::Setter(s) => {
                    collect_setter(&mut info, class, class_bindable.is_some(), s);
                }
                Member::Method(_) => {}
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
        prop.is_none_or(|m| m.event_name().is_none()) && v.is_public() && !v.is_const
    } else {
        prop.is_some_and(|m| m.event_name().is_none())
    };
    let user_managed = prop.is_some_and(|m| m.event_name().is_some());
    if user_managed {
        info.accessors.push(Accessor {
            name: v.name.clone(),
            ty: v.ty.clone(),
            is_static: v.is_static,
            vis: v.vis,
            prop_level: true,
            is_getter_setter: false,
            user_managed: true,
            backing_name: v.name.clone(),
            definition_is_getter: false,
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
            vis: v.vis,
            prop_level: prop.is_some(),
            is_getter_setter: false,
            user_managed: false,
            backing_name: BindableInfo::backing(&v.name),
            definition_is_getter: false,
        });
    }
}

/// Getter/setter pair registration, driven from either arm (Java
/// registers on whichever of getter/setter is seen first). A lone
/// explicit `[Bindable]` getter warns; user-managed pairs record
/// once so the rewrite can strip their metadata.
fn collect_getter(
    info: &mut BindableInfo,
    diags: &mut Vec<Diag>,
    class: &ClassDef,
    class_level: bool,
    g: &GetterDef,
) {
    let Some(spos) = class
        .members
        .iter()
        .position(|m| matches!(m, Member::Setter(s) if s.name == g.name))
    else {
        if dispatch::bindable_meta(&g.metadata).is_some() {
            diags.push(Diag::warn(format!(
                "{}::{}: [Bindable] getter without setter ignored",
                class.name, g.name
            )));
        }
        return;
    };
    collect_pair(info, class, class_level, g, spos);
}

fn collect_setter(
    info: &mut BindableInfo,
    class: &ClassDef,
    class_level: bool,
    s: &crate::ast::SetterDef,
) {
    let Some(gpos) = class
        .members
        .iter()
        .position(|m| matches!(m, Member::Getter(g) if g.name == s.name))
    else {
        return;
    };
    let Member::Getter(g) = &class.members[gpos] else {
        return;
    };
    let spos = class
        .members
        .iter()
        .position(|m| matches!(m, Member::Setter(x) if x.name == s.name))
        .unwrap_or(usize::MAX);
    dispatch::collect_pair_at(info, class, class_level, g, gpos, spos);
}

fn collect_pair(
    info: &mut BindableInfo,
    class: &ClassDef,
    class_level: bool,
    g: &GetterDef,
    spos: usize,
) {
    let gpos = class
        .members
        .iter()
        .position(|m| matches!(m, Member::Getter(x) if x.name == g.name))
        .unwrap_or(0);
    dispatch::collect_pair_at(info, class, class_level, g, gpos, spos);
}

/// Keep classes with any recorded accessor (user-managed included:
/// the rewrite strips their Bindable metadata) or a class marker.
fn keep_class(class_bindable: Option<&Metadata>, info: &BindableInfo) -> bool {
    class_bindable.is_some() || !info.accessors.is_empty()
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
                    class_level: class
                        .metadata
                        .iter()
                        .find(|m| m.id == "Bindable")
                        .is_some_and(|m| m.event_name().is_none()),
                    ..Default::default()
                },
            );
        }
    }
}

/// Second pass: see `dispatch::second_pass` (template order).
pub use dispatch::second_pass;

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
        second_pass(program, &mut self.plan, types)
    }
}
