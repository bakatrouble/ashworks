//! SkinPart pass — `[SkinPart]` accessor synthesis.
//!
//! Java: `SkinPartExtension` (parse2) + `SkinPartEvaluator`
//! (`flex2/compiler/as3/SkinPartExtension.java`,
//! `SkinPartEvaluator.java`).
//!
//! Behavior ported:
//! - parse2 collects `[SkinPart(required=…)]` vars/getters (own members
//!   plus the in-program superclass chain, mirroring
//!   `ClassInfo.getSkinParts(true)` for the single-unit case) and
//!   appends the generated AST (`genSkinPartsAST`):
//!   a private static `_skinParts:Object` var holding the
//!   `{"name": required}` map (string-literal keys, as Java's
//!   `literalString` does) plus a `protected override` getter
//!   `skinParts` returning it.
//! - Idempotent: a class that already declares `_skinParts` is left
//!   alone (Java would regenerate, but double emission is never valid
//!   input to this pass twice — the guard keeps `parse2` re-runs safe).
//!
//! Gap: cross-file parents. The chain walk covers the same lowered
//! program only; parents from SWCs still need the driver type table,
//! and HostComponent's generate-side validation shares the limit.

use crate::ast::{Member, MethodDef, Program, VarDef, Visibility};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

/// One collected skin part. Mirrors a `ClassInfo.getSkinParts` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkinPart {
    pub name: String,
    pub required: bool,
    /// Declared member type (`*` when unannotated).
    pub ty: String,
}

/// Collects `[SkinPart]` members of one class, in member order (Java
/// iterates a `Map`; insertion order is preserved here like everywhere
/// else per `spike-templates.md`).
#[must_use]
pub fn collect_parts(class: &crate::ast::ClassDef) -> Vec<SkinPart> {
    let mut parts = vec![];
    for m in &class.members {
        let (metas, name, ty) = match m {
            Member::Var(v) => (&v.metadata, v.name.as_str(), v.ty.as_str()),
            Member::Getter(g) => (&g.metadata, g.name.as_str(), g.ty.as_str()),
            Member::Setter(_) | Member::Method(_) => continue,
        };
        if let Some(meta) = metas.iter().find(|m| m.id == "SkinPart") {
            parts.push(SkinPart {
                name: name.to_string(),
                required: meta.value("required") == Some("true"),
                ty: ty.to_string(),
            });
        }
    }
    parts
}

/// Own parts plus inherited ones, walking the in-program superclass
/// chain (mirrors `ClassInfo.getSkinParts(true)` for the single-unit
/// case). A subclass member with the same name shadows the parent
/// entry; the map stays in discovery order (own first).
#[must_use]
pub fn collect_inherited(
    class: &crate::ast::ClassDef,
    program: &crate::ast::Program,
) -> Vec<SkinPart> {
    let mut parts = collect_parts(class);
    let mut cursor = class.super_class.as_deref();
    let mut seen = 0;
    while let Some(base) = cursor {
        seen += 1;
        if seen > 64 {
            break;
        }
        let short = base.rsplit('.').next().unwrap_or(base);
        let Some(parent) = program
            .classes
            .iter()
            .find(|c| c.name == base || c.name == short)
        else {
            break;
        };
        for part in collect_parts(parent) {
            if !parts.iter().any(|p| p.name == part.name) {
                parts.push(part);
            }
        }
        cursor = parent.super_class.as_deref();
    }
    parts
}

/// Java `SkinPartExtension` (+`SkinPartEvaluator`).
#[derive(Debug, Default)]
pub struct SkinPartExtension;

impl SkinPartExtension {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Extension for SkinPartExtension {
    fn slot(&self) -> Slot {
        Slot::SkinPart
    }
    fn parse2(&mut self, program: &mut Program, types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        // Own + in-program inherited parts per class, then any
        // driver-augmented compiled-library parts from the type table
        // (collected first: the push below mutates the same vec).
        let plans: Vec<(String, Vec<SkinPart>)> = program
            .classes
            .iter()
            .map(|c| {
                let mut parts = collect_inherited(c, program);
                if let Some(info) = types.get(&c.name) {
                    for part in &info.skin_parts {
                        if !parts.iter().any(|p| p.name == part.name) {
                            parts.push(part.clone());
                        }
                    }
                }
                (c.name.clone(), parts)
            })
            .collect();
        for (name, parts) in plans {
            let Some(class) = program.classes.iter_mut().find(|c| c.name == name) else {
                continue;
            };
            if parts.is_empty() {
                continue;
            }
            if class
                .members
                .iter()
                .any(|m| matches!(m, Member::Var(v) if v.name == "_skinParts"))
            {
                continue;
            }
            // `private static var _skinParts:Object = {"name": required, …}`
            // Java `SkinPartEvaluator.genSkinPartsAST` builds each field
            // with `nodeFactory.literalString(key)` (SkinPartEvaluator.java:140),
            // so the key is a string literal, not an identifier. ASC's
            // `CodeGenerator.evaluate(LiteralFieldNode)` emits `ToString`
            // (`convert_s`) for a literal-string key but pushes the bare
            // name for a resolved identifier key (CodeGenerator.java:347-355).
            // Quote the name so the emitter takes the same path; the map
            // text stays order-sensitive. The declaration is real AS3 and
            // flows into the tree through the rewrite step.
            let map = parts
                .iter()
                .map(|p| format!("\"{}\": {}", p.name, p.required))
                .collect::<Vec<_>>()
                .join(", ");
            class.members.push(Member::Var(VarDef {
                name: "_skinParts".into(),
                ty: "Object".into(),
                is_static: true,
                vis: Visibility::Private,
                is_const: false,
                metadata: vec![],
                initializer: Some(format!("{{{map}}}")),
                decl: crate::codegen::skin_parts_var(&map),
            }));
            // `protected override function get skinParts():Object`
            class.members.push(Member::Method(MethodDef {
                name: "get skinParts".into(),
                body_summary: "return _skinParts;".into(),
                is_static: false,
                generated: true,
                decl: crate::codegen::skin_parts_getter(),
            }));
        }
        vec![]
    }
}
