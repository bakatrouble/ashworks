//! Program indexing: same-file tables, base chains, script assembly and package emission.

use super::decls::{class_member_decls, interface_member_decls, ns_def_default};
use super::namespaces::{dotted_qname, qualify_pkg};
use super::{EmitStats, Result};
use ash_asc_parser::ast as A;
use std::collections::{HashMap, HashSet};

/// Package an outside-`package` definition indexes under: the
/// single package of the program when it has exactly one (the
/// absorb case in `emit_indexed`), else the empty package.
fn unit_package(prog: &A::Program) -> &str {
    if prog.packages.len() == 1 {
        prog.packages[0].name.as_deref().unwrap_or_default()
    } else {
        ""
    }
}

impl super::Emitter<'_> {
    /// Index one more program into the shared same-file tables without
    /// clearing (for multi-file units: index all inputs, then
    /// [`Emitter::emit_indexed`] each file separately so every file gets
    /// its own tag with cross-file inheritance resolved).
    pub fn index_program(&mut self, prog: &A::Program) {
        // Definitions outside any `package` block (`prog.statements`)
        // are file-internal definitions of this unit: index them
        // under the unit package a single-package program absorbs
        // them into at emission (`emit_indexed`), else under the
        // empty package of the statements script — bare references
        // from packaged classes in the same file then resolve to
        // the emitted trait's namespace instead of falling through
        // to a same-named library type or the empty package. (The
        // reference names them in the file-private namespace; the
        // absorbed script keeps the unit-package shape, so
        // resolution only has to agree with it.)
        let unit_pkg = unit_package(prog);
        for stmt in &prog.statements {
            self.index_definition(stmt, unit_pkg);
        }
        for pkg in &prog.packages {
            let uri = pkg.name.unwrap_or_default();
            for item in &pkg.items {
                if let A::PackageItem::Stmt(s) = item {
                    self.index_definition(s, &uri);
                }
            }
        }
    }

    /// Index the namespace side tables of one definition
    /// (`user_namespaces`/`namespace_values` from namespace
    /// definitions, `class_ns_defs` from class bodies): the AST
    /// scan fallback, used when no namespace facts drive the
    /// emission (the facts arm is `index_namespace_facts`).
    fn index_namespace_definition(&mut self, stmt: &A::Stmt, pkg_uri: &str) {
        match &stmt.kind {
            A::StmtKind::NamespaceDef { name, value, .. } => {
                self.user_namespaces.insert(name.to_string());
                if let Some(A::ExprKind::Str(uri)) = value.as_ref().map(|e| &e.kind) {
                    self.namespace_values
                        .entry(name.to_string())
                        .or_insert_with(|| uri.clone());
                }
            }
            A::StmtKind::Class(c) => {
                index_class_ns_defs(
                    &mut self.class_ns_defs,
                    &qualify_pkg(pkg_uri, &c.name),
                    pkg_uri,
                    &c.name,
                    &c.members,
                );
            }
            _ => {}
        }
    }

    /// Index one class/interface/namespace definition under `pkg_uri`
    /// (the empty package for outside-`package` definitions).
    fn index_definition(&mut self, stmt: &A::Stmt, pkg_uri: &str) {
        self.index_namespace_definition(stmt, pkg_uri);
        match &stmt.kind {
            A::StmtKind::Class(c) => {
                self.same_file
                    .entry(c.name.to_string())
                    .or_default()
                    .push(pkg_uri.to_string());
                let qname = qualify_pkg(pkg_uri, &c.name);
                if c.attrs.has_modifier(A::Modifiers::DYNAMIC) {
                    self.dynamic_classes.insert(qname.clone());
                }
                self.same_file_bases
                    .entry(qname.clone())
                    .or_insert_with(|| c.base.as_ref().map(A::TypeRef::head));
                self.same_file_members
                    .entry(qname.clone())
                    .or_insert_with(|| class_member_decls(&c.members));
            }
            A::StmtKind::Interface(i) => {
                self.same_file
                    .entry(i.name.to_string())
                    .or_default()
                    .push(pkg_uri.to_string());
                let qname = qualify_pkg(pkg_uri, &i.name);
                self.same_file_interfaces.insert(qname.clone());
                self.same_file_iface_bases
                    .entry(qname.clone())
                    .or_insert_with(|| i.bases.iter().map(A::TypeRef::head).collect());
                self.same_file_bases.entry(qname.clone()).or_insert(None);
                self.same_file_members
                    .entry(qname)
                    .or_insert_with(|| interface_member_decls(&i.members));
            }
            _ => {}
        }
    }

    /// Emit a program against the current same-file index (no clear or
    /// re-index; see [`Emitter::index_program`]).
    pub fn emit_indexed(&mut self, prog: &A::Program) -> Result<EmitStats> {
        // One script per compilation unit: the reference evaluates
        // every class definition of the program into the single
        // `$init` in source order (`CodeGenerator.java:3996-4000`
        // iterates `node.clsdefs`; file-internal definitions outside
        // any `package` block are part of the same program), so
        // their `cinit`s run at class creation before any
        // constructor body. A single-package program therefore
        // absorbs the outside-`package` statements (items and
        // imports) into that package's script; statements-only
        // programs keep their own script. Multi-package programs
        // keep the historical per-package scripts (the driver
        // rejects those files before emission).
        let absorb = prog.packages.len() == 1 && !prog.statements.is_empty();
        for pkg in &prog.packages {
            if absorb {
                emit_package_with_statements(self, pkg, &prog.statements)?;
            } else {
                self.emit_package(pkg)?;
            }
        }
        if !prog.statements.is_empty() && !absorb {
            let stmts = prog.statements.clone();
            let (explicit, bare, wildcards, last_import_line) =
                self.statements_import_tables(&stmts);
            self.emit_script(
                "",
                &stmts,
                explicit,
                bare,
                wildcards,
                last_import_line,
                None,
                None,
            )?;
        }
        self.chain_src = None;
        self.regions.clear();
        self.cur_members.clear();
        self.cur_class = None;
        self.cur_static = false;
        Ok(EmitStats {
            methods: self.methods.len(),
            metadata: self.metadata_count(),
            classes: self.classes.len(),
            scripts: self.scripts.len(),
            bodies: self.bodies.iter().filter(|b| b.is_some()).count(),
            pool_entries: self.pool.entry_count(),
            bytes: 0,
        })
    }

    /// Same-file class/interface index: short name → package uris, plus
    /// direct-base table (dotted qname → printed base or `None` for an
    /// implicit-`Object` base), plus member tables for inherited lookup.
    pub(super) fn collect_same_file(&mut self, prog: &A::Program) {
        self.same_file.clear();
        self.same_file_bases.clear();
        self.same_file_members.clear();
        self.same_file_interfaces.clear();
        self.same_file_iface_bases.clear();
        self.dynamic_classes.clear();
        self.namespace_values.clear();
        self.class_ns_defs.clear();
        // Facts arm (classes, namespaces): class
        // tables from the semantics index; namespace side tables
        // from namespace facts when supplied (their class-body
        // rows ride on the class facts), else the AST scan. The
        // fact vecs are taken out and restored so the facts stay
        // active for the rest of the emission.
        let classes = self
            .active_facts
            .as_mut()
            .and_then(|facts| facts.classes.take());
        let namespaces = self
            .active_facts
            .as_mut()
            .and_then(|facts| facts.namespaces.take());
        if let Some(classes) = classes {
            self.index_class_facts(&classes);
            if let Some(ns_facts) = &namespaces {
                self.index_namespace_facts(ns_facts, &classes);
            } else {
                self.index_namespace_tables(prog);
            }
            if let Some(active) = &mut self.active_facts {
                active.classes = Some(classes);
                active.namespaces = namespaces;
            }
        } else {
            if let Some(active) = &mut self.active_facts {
                active.namespaces = namespaces;
            }
            self.index_program(prog);
        }
    }

    /// Namespace side tables over a whole program (statements
    /// first, then packages — `index_program`'s walk order).
    fn index_namespace_tables(&mut self, prog: &A::Program) {
        let unit_pkg = unit_package(prog);
        for stmt in &prog.statements {
            self.index_namespace_definition(stmt, unit_pkg);
        }
        for pkg in &prog.packages {
            let uri = pkg.name.unwrap_or_default();
            for item in &pkg.items {
                if let A::PackageItem::Stmt(s) = item {
                    self.index_namespace_definition(s, &uri);
                }
            }
        }
    }

    /// Full base chain for `class` in `pkg_uri`: same-file walk first,
    /// then — when the walk leaves the indexed sources at an explicit
    /// external base — the driver-supplied compiled-library ancestors
    /// spliced ahead (`pushStaticScopesHelper` walks the same full chain
    /// in the reference). Most-ancestral first, direct base included, self
    /// excluded by callers. Implicit-`Object` roots terminate with the
    /// literal `Object` link and never consult the driver source.
    pub(super) fn class_chain(&self, pkg_uri: &str, class: &str) -> Vec<String> {
        let dotted = qualify_pkg(pkg_uri, class);
        if let Some(src) = self.chain_src
            && let Some(chain) = src.chain_for(pkg_uri, class)
            && !chain.is_empty()
        {
            return chain;
        }
        let mut tail = vec![dotted.clone()];
        let mut seen = HashSet::new();
        seen.insert(dotted.clone());
        let mut cursor = dotted;
        let mut terminal_external: Option<String> = None;
        for _ in 0..64 {
            let base = match self.same_file_bases.get(&cursor) {
                // Known same-file class: explicit base or implicit Object.
                Some(b) => b.clone().or_else(|| Some("Object".to_string())),
                // Off-path base (playerglobal, import): stop.
                None => break,
            };
            let Some(base) = base else { break };
            // Explicit imports resolve a bare base to its dotted path
            // (the reference resolves the same scope); same-file short
            // names then qualify locally, else the base passes through.
            let dot = if base.contains(['.', ':']) {
                dotted_qname(&base, pkg_uri, &self.same_file)
            } else {
                self.imports
                    .explicit
                    .get(&base)
                    .cloned()
                    .unwrap_or_else(|| dotted_qname(&base, pkg_uri, &self.same_file))
            };
            if !seen.insert(dot.clone()) {
                break;
            }
            tail.push(dot.clone());
            // Only same-file classes continue the walk.
            if !self.same_file_bases.contains_key(&dot) {
                // The walk left the indexed sources at an explicit
                // external base (`Object` stays literal: implicit roots
                // and `extends Object` open no link scope).
                if dot != "Object" {
                    terminal_external = Some(dot);
                }
                break;
            }
            cursor = dot;
        }
        tail.reverse();
        // Splice compiled-library ancestors ahead of the same-file tail
        // (the tail starts with the external base, like the ancestors end).
        if let (Some(external), Some(src)) = (terminal_external, self.chain_src) {
            // A same-compilation class compiled in another unit (e.g. a
            // generated skin subclass extending a user skin) is in the
            // driver's census, not this unit's same-file index. Follow its
            // printed base(s) until the chain reaches a compiled-library
            // class, then expand — mirroring the reference joint compile's
            // full `pushStaticScopesHelper` scope chain.
            let mut ext = external.clone();
            let mut seen_ext: HashSet<String> = HashSet::new();
            seen_ext.insert(ext.clone());
            while let Some(Some(base)) = self.ext_classes.bases.get(&ext.replace(':', ".")) {
                if !seen_ext.insert(base.clone()) {
                    break;
                }
                ext.clone_from(base);
            }
            if !ext.contains(['.', ':'])
                && let Some(candidate) = src.library_type_candidates(&ext).into_iter().next()
            {
                ext = candidate;
            }
            if let Some(mut ancestors) = src.chain_from_base(&ext) {
                // Only drop the last ancestor when the tail begins with
                // the same base (the direct-external case); a cross-unit
                // chain's tail starts at the subclass, so keep it.
                if ext == external && ancestors.last().is_some_and(|last| *last == ext) {
                    ancestors.pop();
                }
                ancestors.extend(tail);
                return ancestors;
            }
        }
        tail
    }

    pub(super) fn emit_package(&mut self, pkg: &A::Package) -> Result<()> {
        emit_package_with_extra_statements(self, pkg, &[])
    }
}

/// One package's script, optionally absorbing the program's
/// outside-`package` statements (items appended in source order,
/// imports merged innermost-first ahead of the package's own —
/// they textually follow the package block).
fn emit_package_with_statements(
    em: &mut super::Emitter<'_>,
    pkg: &A::Package,
    stmts: &[A::Stmt],
) -> Result<()> {
    emit_package_with_extra_statements(em, pkg, stmts)
}

fn emit_package_with_extra_statements(
    em: &mut super::Emitter<'_>,
    pkg: &A::Package,
    extra_stmts: &[A::Stmt],
) -> Result<()> {
    let uri = pkg.name.unwrap_or_default();
    // Import tables from semantics facts when supplied, else the
    // AST scan (outside-`package` imports textually follow the
    // block but win name collisions in both paths); items are the
    // package statements followed by the absorbed outside ones.
    let ((explicit, bare, wildcards, last_import_line), items) =
        em.package_import_tables(&uri, extra_stmts, pkg);
    em.emit_script(
        &uri,
        &items,
        explicit,
        bare,
        wildcards,
        last_import_line,
        em.source_name.clone(),
        Some(pkg.span.line),
    )
}

/// Index one class/interface body's namespace definitions by short
/// name (const-shaped defaults only; non-literal initializers keep
/// the slot fallback and never resolve statically).
fn index_class_ns_defs(
    table: &mut HashMap<String, HashMap<String, (u8, String)>>,
    dotted: &str,
    pkg_uri: &str,
    class: &str,
    members: &[A::Stmt],
) {
    let mut defs: HashMap<String, (u8, String)> = HashMap::new();
    for m in members {
        if let A::StmtKind::NamespaceDef {
            attrs, name, value, ..
        } = &m.kind
            && let Some(kv) = ns_def_default(attrs, pkg_uri, class, name, value.as_ref())
        {
            defs.entry(name.to_string()).or_insert(kv);
        }
    }
    if !defs.is_empty() {
        table.entry(dotted.to_string()).or_insert(defs);
    }
}
