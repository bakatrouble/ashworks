//! Strict-mode undefined bare calls (`#1180`) for names the
//! open-world resolver treats as builtins: the flex-driver
//! resolver binds playerglobal/shell globals (`trace`, `print`,
//! `parseInt`, `Array`, …), but the asc-alone reference runs
//! with an empty global scope, so a bare call (or `new`) to a
//! name defined nowhere in the compile is
//! `kError_Strict_PlainUndefinedMethod` (`ConstantEvaluator`
//! invoke handling). This scan synthesizes those rows with a
//! lexical scope walk; the resolver's own `#1180` rows (for
//! names outside its builtin set) merge by position.

use std::collections::BTreeSet;

use asc_frontend::ast::{
    Expr, ForInBinding, ForInit, InterfaceMember, PackageItem, Program, Stmt, StmtKind,
};

use crate::asc::compile::{Imported, Included};
use crate::asc::report::DiagRow;
use crate::asc::strict_walk::{declare_var, walk_expr, walk_stmt, walk_stmts, walk_var_inits};

/// Synthesize `#1180` rows for bare calls/`new` to names not
/// defined in any enclosing scope, per program in
/// imports/includes/main order.
/// Rows are tagged with whether the call sits inside a
/// function body: the reference's constant-evaluator phase
/// evaluates function definitions (and their bodies) before
/// the strict auto-import, but top-level calls after it.
#[must_use]
pub fn undefined_calls(
    imported: &[Imported],
    included: &[Included],
    main_program: &Program,
    main_display: &str,
    main_text: &str,
) -> Vec<(DiagRow, bool)> {
    // `-import`ed programs' top-level names (source or `.abc`
    // traits) are in scope for every other program: the
    // reference registers them before evaluating any body.
    let mut external: BTreeSet<String> = BTreeSet::new();
    for imp in imported {
        if let Some(program) = &imp.program {
            external.extend(program_scope(program));
        }
        if let Some(abc) = &imp.abc {
            external.extend(abc.names.iter().cloned());
            external.extend(abc.types.iter().cloned());
        }
    }
    let mut rows = Vec::new();
    for imp in imported {
        if let Some(program) = &imp.program {
            scan_program(program, &imp.display, &imp.text, &external, &mut rows);
        }
    }
    for (spec, inc_text, program) in included {
        if let Some(program) = program {
            scan_program(program, spec, inc_text, &external, &mut rows);
        }
    }
    scan_program(main_program, main_display, main_text, &external, &mut rows);
    rows
}

fn scan_program(
    program: &Program,
    file: &str,
    text: &str,
    external: &BTreeSet<String>,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    let mut base = program_scope(program);
    base.extend(external.iter().cloned());
    let mut scopes = vec![base];
    walk_stmts(&program.statements, &mut scopes, file, text, false, rows);
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                walk_stmts(
                    std::slice::from_ref(stmt.as_ref()),
                    &mut scopes,
                    file,
                    text,
                    false,
                    rows,
                );
            }
        }
    }
}

/// Names defined at program level: top-level and package-level
/// classes/interfaces, functions, vars, and import last
/// segments (hoisted, so collected before walking).
fn program_scope(program: &Program) -> BTreeSet<String> {
    let mut scope = BTreeSet::new();
    collect_defs(&program.statements, &mut scope);
    for pkg in &program.packages {
        for item in &pkg.items {
            match item {
                PackageItem::Stmt(stmt) => {
                    collect_defs(std::slice::from_ref(stmt.as_ref()), &mut scope);
                }
                PackageItem::Import(imp) => match imp.path.name() {
                    Some(last) => {
                        scope.insert(last.to_string());
                    }
                    None => {
                        scope.insert("*".to_string());
                    }
                },
            }
        }
    }
    scope
}

fn collect_defs(stmts: &[Stmt], scope: &mut BTreeSet<String>) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Class(def) => {
                scope.insert(def.name.to_string());
            }
            StmtKind::Interface(def) => {
                scope.insert(def.name.to_string());
            }
            StmtKind::Function(def) => {
                if let Some(name) = &def.name {
                    scope.insert(name.to_string());
                }
            }
            StmtKind::Var(def) => {
                for binding in &def.bindings {
                    scope.insert(binding.name.to_string());
                }
            }
            StmtKind::Import(imp) => match imp.path.name() {
                Some(last) => {
                    scope.insert(last.to_string());
                }
                None => {
                    scope.insert("*".to_string());
                }
            },
            StmtKind::Block(inner) => collect_defs(inner, scope),
            _ => {}
        }
    }
}

/// Hoisted `var` names of a function body (AS3 vars are
/// function-scoped), not crossing nested function boundaries.
pub(crate) fn hoisted_vars(stmts: &[Stmt], scope: &mut BTreeSet<String>) {
    for stmt in stmts {
        match &stmt.kind {
            StmtKind::Var(def) => {
                for binding in &def.bindings {
                    scope.insert(binding.name.to_string());
                }
            }
            StmtKind::Function(def) => {
                if let Some(name) = &def.name {
                    scope.insert(name.to_string());
                }
            }
            StmtKind::Block(inner) => hoisted_vars(inner, scope),
            StmtKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                hoisted_vars(std::slice::from_ref(then_branch.as_ref()), scope);
                if let Some(else_branch) = else_branch {
                    hoisted_vars(std::slice::from_ref(else_branch.as_ref()), scope);
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::Labeled { body, .. }
            | StmtKind::With { body, .. } => {
                hoisted_vars(std::slice::from_ref(body.as_ref()), scope);
            }
            StmtKind::For { init, body, .. } => {
                if let Some(ForInit::Var(def)) = init {
                    for binding in &def.bindings {
                        scope.insert(binding.name.to_string());
                    }
                }
                hoisted_vars(std::slice::from_ref(body.as_ref()), scope);
            }
            StmtKind::ForIn { binding, body, .. } => {
                if let ForInBinding::Var(def) = binding {
                    for b in &def.bindings {
                        scope.insert(b.name.to_string());
                    }
                }
                hoisted_vars(std::slice::from_ref(body.as_ref()), scope);
            }
            StmtKind::Switch { cases, .. } => {
                for case in cases {
                    hoisted_vars(&case.body, scope);
                }
            }
            StmtKind::Try { body, catches, .. } => {
                hoisted_vars(std::slice::from_ref(body.as_ref()), scope);
                for catch in catches {
                    hoisted_vars(std::slice::from_ref(catch.body.as_ref()), scope);
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn is_defined(scopes: &[BTreeSet<String>], name: &str) -> bool {
    scopes.iter().any(|scope| scope.contains(name))
}

pub(crate) fn walk_class(
    def: &asc_frontend::ast::ClassDef,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    let mut scope: BTreeSet<String> = BTreeSet::new();
    scope.insert(def.name.to_string());
    for member in &def.members {
        match &member.kind {
            StmtKind::Function(m) => {
                if let Some(name) = &m.name {
                    scope.insert(name.to_string());
                }
            }
            StmtKind::Var(v) => {
                for binding in &v.bindings {
                    scope.insert(binding.name.to_string());
                }
            }
            _ => {}
        }
    }
    scopes.push(scope);
    walk_stmts(&def.members, scopes, file, text, in_function, rows);
    scopes.pop();
}

pub(crate) fn walk_interface(
    def: &asc_frontend::ast::InterfaceDef,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    let mut scope: BTreeSet<String> = BTreeSet::new();
    scope.insert(def.name.to_string());
    for member in &def.members {
        if let InterfaceMember::Method { sig, name, .. } = member {
            if let Some(name) = name {
                scope.insert(name.to_string());
            }
            for param in &sig.params {
                if let Some(default) = &param.default {
                    walk_expr(default, scopes, file, text, in_function, rows);
                }
            }
        }
    }
    scopes.push(scope);
    for member in &def.members {
        if let InterfaceMember::Init(body) = member {
            walk_stmts(body, scopes, file, text, in_function, rows);
        }
    }
    scopes.pop();
}

#[expect(
    clippy::too_many_arguments,
    reason = "walker helpers share the scan context tuple"
)]
pub(crate) fn walk_for(
    init: Option<&ForInit>,
    cond: Option<&Expr>,
    step: Option<&Expr>,
    body: &Stmt,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    match init {
        Some(ForInit::Var(def)) => {
            walk_var_inits(def, scopes, file, text, in_function, rows);
            declare_var(def, scopes);
        }
        Some(ForInit::Expr(expr)) => walk_expr(expr, scopes, file, text, in_function, rows),
        None => {}
    }
    if let Some(cond) = cond {
        walk_expr(cond, scopes, file, text, in_function, rows);
    }
    if let Some(step) = step {
        walk_expr(step, scopes, file, text, in_function, rows);
    }
    walk_stmt(body, scopes, file, text, in_function, rows);
}

#[expect(
    clippy::too_many_arguments,
    reason = "walker helpers share the scan context tuple"
)]
pub(crate) fn walk_for_in(
    binding: &ForInBinding,
    target: &Expr,
    body: &Stmt,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    match binding {
        ForInBinding::Var(def) => {
            walk_var_inits(def, scopes, file, text, in_function, rows);
            declare_var(def, scopes);
        }
        ForInBinding::Expr(expr) => walk_expr(expr, scopes, file, text, in_function, rows),
    }
    walk_expr(target, scopes, file, text, in_function, rows);
    walk_stmt(body, scopes, file, text, in_function, rows);
}

#[expect(
    clippy::too_many_arguments,
    reason = "walker helpers share the scan context tuple"
)]
pub(crate) fn walk_try(
    body: &Stmt,
    catches: &[asc_frontend::ast::Catch],
    finally: Option<&Stmt>,
    scopes: &mut Vec<BTreeSet<String>>,
    file: &str,
    text: &str,
    in_function: bool,
    rows: &mut Vec<(DiagRow, bool)>,
) {
    walk_stmt(body, scopes, file, text, in_function, rows);
    for catch in catches {
        if let Some(default) = &catch.param.default {
            walk_expr(default, scopes, file, text, in_function, rows);
        }
        let mut scope = BTreeSet::new();
        scope.insert(catch.param.name.to_string());
        scopes.push(scope);
        walk_stmt(&catch.body, scopes, file, text, in_function, rows);
        scopes.pop();
    }
    if let Some(finally) = finally {
        walk_stmt(finally, scopes, file, text, in_function, rows);
    }
}
