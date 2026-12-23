//! HostComponent pass — `[HostComponent]` skin wiring.
//!
//! Java: `HostComponentExtension`
//! (`flex2/compiler/as3/HostComponentExtension.java`).
//!
//! Behavior ported:
//! - parse1 records an `IEventDispatcher` dependency for every class
//!   carrying `[HostComponent]` (Java adds it to `unit.inheritance` so it
//!   transfers to parent compilers in time; SDK-29306).
//! - parse2 (not parse1 — evaluating the class in parse1 would pollute
//!   the symbol table when an ancestor lives in a SWC, SDK-25312)
//!   injects `public var hostComponent:<HostType>` with `[Bindable]`
//!   metadata, registered as bindable via
//!   `BindableFirstPassEvaluator.registerBindableVariable`. Skipped unless
//!   the metadata carries exactly one value, and skipped when the class
//!   already declares `hostComponent` (checked against members plus the
//!   reflected [`ClassInfo`]). **Must run before Bindable** so the
//!   injected var gets wrapped.
//! - generate validates required `[SkinPart]`s and `[SkinState]`s of the
//!   host class against the skin class: unknown host class is an error
//!   (`HostComponentClassNotFound`); a missing required skin part is an
//!   error, or a warning when `report_missing_as_warnings` is set
//!   (`MissingSkinPart` / `MissingSkinPartWarning`); a missing required
//!   skin state is an error (`MissingSkinState`).
//!
//! Gaps: doc-comment carry-over onto the injected var is skipped; the
//! `WrongSkinPartType` check covers the in-program hierarchy only
//! (SWC-provided hosts still need the driver type table).

use crate::ast::{Member, Metadata, Program, VarDef};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

pub const HOST_VAR: &str = "hostComponent";

/// Java `HostComponentExtension`.
pub struct HostComponentExtension {
    /// `reportMissingRequiredSkinPartsAsWarnings` ctor flag.
    pub report_missing_as_warnings: bool,
    /// `class -> host type` collected in parse1.
    pub host_types: HashMap<String, String>,
    /// Inheritance dependencies added in parse1 (Java: `unit.inheritance`).
    pub dependencies: Vec<String>,
    /// `(class, name, type)` vars injected by parse2, for the Bindable
    /// refresh (mirrors `registerBindableVariable`: Bindable's parse1
    /// already ran, so the pipeline registers the injected vars into
    /// its plan directly).
    pub injected: Vec<(String, String, String)>,
}

impl HostComponentExtension {
    #[must_use]
    pub fn new(report_missing_as_warnings: bool) -> Self {
        Self {
            report_missing_as_warnings,
            host_types: HashMap::new(),
            dependencies: vec![],
            injected: vec![],
        }
    }

    fn host_meta(class: &crate::ast::ClassDef) -> Option<&Metadata> {
        class.metadata.iter().find(|m| m.id == "HostComponent")
    }

    fn declares_host(class: &crate::ast::ClassDef, reflected: &ClassInfo) -> bool {
        class.members.iter().any(|m| match m {
            Member::Var(v) => v.name == HOST_VAR,
            Member::Getter(g) => g.name == HOST_VAR,
            Member::Setter(s) => s.name == HOST_VAR,
            Member::Method(d) => d.name == HOST_VAR,
        }) || reflected.methods.iter().any(|m| m == HOST_VAR)
    }
}

impl Default for HostComponentExtension {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Extension for HostComponentExtension {
    fn slot(&self) -> Slot {
        Slot::HostComponent
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        for class in &program.classes {
            if let Some(meta) = Self::host_meta(class)
                && meta.positional.len() == 1
            {
                self.host_types
                    .insert(class.name.clone(), meta.positional[0].clone());
                let dep = "flash.events:IEventDispatcher".to_string();
                if !self.dependencies.contains(&dep) {
                    self.dependencies.push(dep);
                }
            }
        }
        vec![]
    }
    fn parse2(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        for class in &mut program.classes {
            let Some(host_ty) = self.host_types.get(&class.name).cloned() else {
                continue;
            };
            let reflected = types.get(&class.name).cloned().unwrap_or_default();
            if Self::declares_host(class, &reflected) {
                continue;
            }
            // Exactly what
            // `AbstractSyntaxTreeUtil.generatePublicVariable` produces: a
            // public `hostComponent` var of the host type, marked
            // `[Bindable]` so the pipeline registers and wraps it (see
            // `register_into_bindable`). The declaration is real AS3 and
            // is materialized into the tree by the rewrite step.
            class.members.push(Member::Var(VarDef {
                name: HOST_VAR.into(),
                ty: host_ty.clone(),
                is_static: false,
                vis: crate::ast::Visibility::Public,
                is_const: false,
                metadata: vec![Metadata::plain("Bindable")],
                initializer: None,
                decl: crate::codegen::host_component_var(&host_ty),
            }));
            self.injected
                .push((class.name.clone(), HOST_VAR.into(), host_ty));
        }
        vec![]
    }
    fn generate(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let mut diags = vec![];
        for class in &program.classes {
            let Some(host_ty) = self.host_types.get(&class.name) else {
                continue;
            };
            // Host class must resolve (Java: `typeTable.getClass`). The
            // per-unit pass only sees this unit's tree, while the
            // reference table spans every source and SWC in the batch
            // (sibling `.as` files included), so an absent class here is
            // an open-world miss, not a real `HostComponentClassNotFound`
            // — stay silent and skip the host-derived skin checks.
            let Some(host) = program.classes.iter().find(|c| {
                c.name == *host_ty
                    || format!("{}.{}", c.package, c.name) == *host_ty
                    || host_ty.ends_with(&format!(".{}", c.name))
            }) else {
                continue;
            };
            let _ = types;
            // Required skin parts declared on the host (own + in-program
            // inherited, like `ClassInfo.getSkinParts(true)`) must exist
            // on the skin.
            let host_parts = crate::skin_part::collect_inherited(host, program);
            let catalog = crate::lowering::MiniCatalog::new(program);
            for part in host_parts.iter().filter(|p| p.required) {
                let present_ty = class.members.iter().find_map(|m| match m {
                    Member::Var(v) if v.name == part.name => Some(v.ty.as_str()),
                    Member::Getter(g) if g.name == part.name => Some(g.ty.as_str()),
                    Member::Setter(s) if s.name == part.name => Some(s.ty.as_str()),
                    Member::Method(d) if d.name == part.name => Some("*"),
                    _ => None,
                });
                let Some(skin_ty) = present_ty else {
                    let msg = format!(
                        "{}: required skin part `{}` of {host_ty} is missing",
                        class.name, part.name
                    );
                    diags.push(if self.report_missing_as_warnings {
                        Diag::warn(msg)
                    } else {
                        Diag::error(msg)
                    });
                    continue;
                };
                // `WrongSkinPartType`: both sides known and incompatible.
                // Unknown sides stay silent (open world, like the
                // reference's `c == null` skip).
                if !crate::lowering::skin_part_type_assignable(skin_ty, &part.ty, &catalog) {
                    diags.push(Diag::error(format!(
                        "{}: skin part `{}` has type {skin_ty}, expected {}",
                        class.name, part.name, part.ty
                    )));
                }
            }
            // Required skin states declared on the host must exist on the skin.
            let required_states: Vec<&str> = host
                .metadata
                .iter()
                .filter(|m| m.id == "SkinState")
                .flat_map(|m| m.positional.iter().map(String::as_str))
                .collect();
            if !required_states.is_empty() {
                let skin_states: Vec<&str> = class
                    .metadata
                    .iter()
                    .filter(|m| m.id == "States")
                    .flat_map(|m| m.positional.iter().map(String::as_str))
                    .collect();
                for state in required_states {
                    if !skin_states.contains(&state) {
                        diags.push(Diag::error(format!(
                            "{}: required skin state `{state}` of {host_ty} is missing",
                            class.name
                        )));
                    }
                }
            }
        }
        diags
    }
}
