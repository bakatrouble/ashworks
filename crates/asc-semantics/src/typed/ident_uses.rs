//! Per-point declared-type facts for identifier uses (FLEX-341,
//! receiver facts S1 — evidence only).
//!
//! The emitter re-derives the declared type of every identifier
//! receiver from its flat per-function `local_types` table while
//! semantics walks the same scopes for diagnostics. This walker
//! publishes, for every `Ident` expression, the declared type the
//! emitter's table holds at that point, replicating its seeding
//! rules exactly (frame-entry first-non-null seeds — an untyped
//! first declaration adopts a later typed redeclaration's typeref,
//! FLEX-344 — typed declarations overwrite, untyped redeclarations
//! never clear, catch parameters seeded at the Catch site
//! (FLEX-342), script vars seeded into the script frame
//! (FLEX-343, `$init` uses only) — see the design doc §1/§7 for
//! the ASC comparison). Flow narrowing from
//! assignments is never applied. Unresolved names fall back to
//! the enclosing class's member declaration (bare-member shape),
//! then to no binding.
//!
//! S1 is additive evidence: the emitter does not consume these
//! facts yet. The dual-run tests compare them against the
//! emitter's own receiver lookups over the fabricated corpus.

use asc_parser::ast as A;
use serde::Serialize;
use std::collections::HashMap;

use crate::semantics::Resolver;
use crate::typed::ident_walk::{Frame, FrameKind, Walker, top_level_index};

/// Where an identifier use's binding lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum IdentSite {
    /// `var`/`const` in the current frame.
    Local,
    /// A formal parameter of the current function.
    Param,
    /// A `catch` parameter.
    Catch,
    /// A `var` in an activation frame (hoisted slot).
    Activation,
    /// Declared in an enclosing function frame.
    Captured,
    /// A member of the enclosing class (bare-member shape).
    Member,
    /// No binding resolved.
    None,
}

/// One identifier use: the declared type in effect at the use.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct IdentUse {
    /// Source path passed to `add_source`.
    pub file: String,
    /// The `Ident` expression's node id (per file).
    pub id: A::NodeId,
    /// The identifier name.
    pub name: String,
    /// Declaring node (binding, parameter, catch parameter or
    /// member declaration) when resolved.
    pub binding: Option<A::NodeId>,
    /// Declared type in effect; `None` = `*`/unannotated or no
    /// binding (declared-only: assignments never narrow).
    pub declared: Option<A::TypeRef>,
    pub site: IdentSite,
    pub span: asc_parser::lexer::Span,
}

impl Resolver {
    /// Per-point declared-type facts for every identifier use in
    /// the collected programs (FLEX-341 S1; additive). Walk order:
    /// packages then outside-package statements per file (absorbed
    /// into one script frame when a single package carries them,
    /// mirroring the emitter).
    #[must_use]
    pub(crate) fn ident_uses(&self) -> Vec<IdentUse> {
        fn script_frame(pkg: String) -> Frame {
            Frame {
                map: HashMap::new(),
                kind: FrameKind::Script,
                activation: false,
                pkg,
            }
        }
        fn pkg_stmts(pkg: &A::Package) -> Vec<&A::Stmt> {
            pkg.items
                .iter()
                .filter_map(|item| match item {
                    A::PackageItem::Stmt(stmt) => Some(&**stmt),
                    A::PackageItem::Import(_) => None,
                })
                .collect()
        }
        fn walk_package(walker: &mut Walker, pkg: &A::Package) {
            let pkg_uri = pkg.name.unwrap_or_default().to_string();
            walker.frames.push(script_frame(pkg_uri));
            let seeds = pkg_stmts(pkg);
            walker.seed_script_vars(&seeds);
            for item in &pkg.items {
                if let A::PackageItem::Stmt(stmt) = item {
                    walker.walk_stmt(stmt);
                }
            }
            walker.frames.pop();
        }
        let index = top_level_index(&self.programs);
        let mut all: Vec<IdentUse> = Vec::new();
        for (file, prog) in self.programs.iter().enumerate() {
            let mut walker = Walker {
                file_label: self.files[file].clone(),
                index: index.clone(),
                out: Vec::new(),
                frames: Vec::new(),
                classes: Vec::new(),
            };
            let absorb = prog.packages.len() == 1 && !prog.statements.is_empty();
            if absorb {
                let pkg_uri = prog.packages[0].name.unwrap_or_default().to_string();
                walker.frames.push(script_frame(pkg_uri));
                let mut seeds = pkg_stmts(&prog.packages[0]);
                seeds.extend(prog.statements.iter());
                walker.seed_script_vars(&seeds);
                for item in &prog.packages[0].items {
                    if let A::PackageItem::Stmt(stmt) = item {
                        walker.walk_stmt(stmt);
                    }
                }
                for stmt in &prog.statements {
                    walker.walk_stmt(stmt);
                }
                walker.frames.pop();
            } else {
                for pkg in &prog.packages {
                    walk_package(&mut walker, pkg);
                }
                walker.frames.push(script_frame(String::new()));
                let seeds: Vec<&A::Stmt> = prog.statements.iter().collect();
                walker.seed_script_vars(&seeds);
                for stmt in &prog.statements {
                    walker.walk_stmt(stmt);
                }
                walker.frames.pop();
            }
            all.extend(walker.out);
        }
        all
    }
}
