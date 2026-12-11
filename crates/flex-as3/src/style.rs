//! Style pass — `[Style]` metadata registration.
//!
//! Java: `StyleExtension` (parse1) + `StyleEvaluator`
//! (`flex2/compiler/as3/StyleExtension.java`,
//! `StyleEvaluator.java`).
//!
//! Behavior ported:
//! - parse1 walks class-level `[Style(name=…, type=…)]` metadata into a
//!   unit-wide style list (`unit.styles.addStyle`); a `type=` value adds
//!   a `MultiName` type dependency (`unit.expressions`).
//! - `[Style]` on anything but a class definition is an error
//!   (`StyleMustAnnotateAClass`); a missing `name=` is an error
//!   (`StyleHasMissingName`).
//! - A duplicate style name is a warning, not an error (Java catches
//!   `StyleConflictException` and logs a warning).
//! - Nothing is rewritten: the tree is untouched.
//!
//! Gap: `StylesContainer` conflict details (which source first declared
//! the style) are reduced to a plain name in the warning.

use crate::ast::{Member, Program};
use crate::passes::{ClassInfo, Diag, Extension, Slot};
use std::collections::HashMap;

/// One registered style. Mirrors a `unit.styles` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleDecl {
    pub name: String,
    pub type_name: Option<String>,
    pub owner: String,
}

/// Insertion-ordered registry. Mirrors `CompilationUnit.styles`.
#[derive(Debug, Clone, Default)]
pub struct StyleRegistry {
    pub styles: Vec<StyleDecl>,
}

impl StyleRegistry {
    /// Returns `false` when `name` was already registered (conflict).
    pub fn add(&mut self, decl: StyleDecl) -> bool {
        if self.styles.iter().any(|s| s.name == decl.name) {
            return false;
        }
        self.styles.push(decl);
        true
    }
}

/// Java `StyleExtension` (+`StyleEvaluator`).
#[derive(Debug, Default)]
pub struct StyleExtension {
    pub registry: StyleRegistry,
    /// `MultiName` type dependencies from `type=` values, in `a:b` colon
    /// form (`NameFormatter.toColon`). Mirrors `unit.expressions` adds.
    pub type_deps: Vec<String>,
}

impl StyleExtension {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn to_colon(dotted: &str) -> String {
        match dotted.rfind('.') {
            Some(i) => format!("{}:{}", &dotted[..i], &dotted[i + 1..]),
            None => dotted.to_string(),
        }
    }
}

impl Extension for StyleExtension {
    fn slot(&self) -> Slot {
        Slot::Style
    }
    fn parse1(&mut self, program: &mut Program, _types: &HashMap<String, ClassInfo>) -> Vec<Diag> {
        let mut diags = vec![];
        for class in &program.classes {
            for meta in class.metadata.iter().filter(|m| m.id == "Style") {
                let Some(name) = meta.value("name") else {
                    diags.push(Diag::error(format!(
                        "{}: [Style] is missing required name",
                        class.name
                    )));
                    continue;
                };
                if let Some(ty) = meta.value("type") {
                    let dep = Self::to_colon(ty);
                    if !self.type_deps.contains(&dep) {
                        self.type_deps.push(dep);
                    }
                }
                let decl = StyleDecl {
                    name: name.to_string(),
                    type_name: meta.value("type").map(str::to_string),
                    owner: class.name.clone(),
                };
                if !self.registry.add(decl) {
                    diags.push(Diag::warn(format!(
                        "{}: [Style({name})] conflicts with an earlier declaration",
                        class.name
                    )));
                }
            }
            // `[Style]` on a member is an error: styles annotate classes.
            for member in &class.members {
                let metas: &[crate::ast::Metadata] = match member {
                    Member::Var(v) => &v.metadata,
                    Member::Getter(g) => &g.metadata,
                    Member::Setter(s) => &s.metadata,
                    Member::Method(_) => &[],
                };
                if metas.iter().any(|m| m.id == "Style") {
                    diags.push(Diag::error(format!(
                        "{}: [Style] must annotate a class",
                        class.name
                    )));
                    break;
                }
            }
        }
        diags
    }
}
