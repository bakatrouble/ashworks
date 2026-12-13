//! Semantics: Resolver driver: sources in, diagnostics out.

use super::core::{ImportUse, Resolver, Use, UseKind, is_external, is_external_head, split_dotted};
use super::deps::{DefinitionCatalog, normalize_qname};
use super::symbols::{Diagnostic, Resolution, ScopeId, ScopeKind, Severity};
use super::util::{package_has, position_trailer};
use crate::ast::Program;
use crate::typed::ClassCatalog;
use std::collections::HashSet;

impl Resolver {
    /// Add one compilation unit. `path` only labels diagnostics.
    pub fn add_source(&mut self, path: &str, program: &Program) {
        let file = self.files.len();
        self.files.push(path.to_string());
        let file_scope = self.push_scope(ScopeKind::File, ScopeId(0), None);
        for pkg in &program.packages {
            self.collect_package(file, file_scope, pkg);
        }
        self.collect_block(file, file_scope, &program.statements);
    }

    /// Resolve every recorded use and import. Consumes the resolver.
    ///
    /// Method-call uses are checked before imports, mirroring the
    /// reference phase split: ASC strict-method errors
    /// (`ConstantEvaluator`, `kError_Strict_PlainUndefinedMethod` /
    /// `kError_Strict_UndefinedMethod`) are logged during flow analysis
    /// while `Definition … could not be found.` comes from the later
    /// flex2 `resolveImportStatements` pass. Within each group,
    /// diagnostics stay in source order.
    #[must_use]
    pub fn finish(self) -> Resolution {
        self.finish_with_catalog(None, None)
    }

    /// Resolve with cross-unit tables: `catalog` answers "is this QName
    /// defined anywhere" (SWC seeds, staged siblings) and `classes` answers
    /// member/base queries for classes outside this resolver's own sources.
    /// Trait boundary: neither table is read as SWC or driver state — both
    /// come through [`DefinitionCatalog`] / [`ClassCatalog`], which the
    /// driver implements over its symbol table (or over a merged
    /// [`crate::typed::SharedTables`]).
    ///
    /// With both `None` this is exactly [`Resolver::finish`]: per-unit
    /// isolation. The driver should resolve every unit, merge the finished
    /// [`Resolution`]s into one [`crate::typed::SharedTables`], and
    /// re-check each unit through this entry so staged siblings resolve
    /// instead of warning.
    #[must_use]
    pub fn finish_with_catalog(
        mut self,
        catalog: Option<&dyn DefinitionCatalog>,
        classes: Option<&dyn ClassCatalog>,
    ) -> Resolution {
        self.closed_world = catalog.is_some();
        let mut uses = std::mem::take(&mut self.uses);
        // Stable: collection already walks in source order; the sort only
        // guards against future out-of-order collectors.
        uses.sort_by_key(|u| (u.span.line, u.span.column));
        let (methods, rest): (Vec<Use>, Vec<Use>) = uses.into_iter().partition(|u| {
            matches!(
                u.kind,
                UseKind::BareCall | UseKind::NewCall | UseKind::MethodCall | UseKind::MemberAccess
            )
        });
        for use_ in &methods {
            self.check_use(use_, catalog, classes);
        }
        let mut seen_imports = HashSet::new();
        let imports = std::mem::take(&mut self.imports);
        for import in &imports {
            // Same import recorded once per file (script + package dupes).
            if !seen_imports.insert((import.file, import.path.clone())) {
                continue;
            }
            self.check_import(import, catalog);
        }
        for use_ in &rest {
            self.check_use(use_, catalog, classes);
        }
        Resolution {
            packages: self.packages,
            diagnostics: self.diagnostics,
        }
    }

    // ---------- resolution ----------

    pub(crate) fn check_import(
        &mut self,
        import: &ImportUse,
        catalog: Option<&dyn DefinitionCatalog>,
    ) {
        if is_external(&import.path) {
            return;
        }
        if !self.import_ok(&import.path, import.wildcard, catalog) {
            // Dotted imports carry the separator position for the
            // reference `(line): col:` block; undotted ones keep the
            // position-free shape.
            let message = match import.dot {
                Some(dot) => {
                    format!(
                        "unresolved import `{}`{}",
                        import.path,
                        position_trailer(&dot)
                    )
                }
                None => format!("unresolved import `{}`", import.path),
            };
            self.diagnostics.push(Diagnostic {
                path: self.files[import.file].clone(),
                message,
                span: import.span,
                severity: Severity::Error,
            });
        }
    }

    /// Shared import-resolvability test: external prefixes always resolve;
    /// explicit paths need a known package item (local tables or the shared
    /// catalog); wildcards need a known package (local tables or the
    /// catalog's package index); top-level `import Foo;` is accepted as
    /// dynamic.
    pub(crate) fn import_ok(
        &self,
        path: &str,
        wildcard: bool,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if is_external(path) {
            return true;
        }
        if wildcard {
            let package = path.trim_end_matches(".*");
            self.packages.contains_key(package) || catalog.is_some_and(|c| c.has_package(package))
        } else if let Some((pkg, item)) = split_dotted(path) {
            self.packages.get(pkg).is_some_and(|p| package_has(p, item))
                || catalog.is_some_and(|c| c.has_definition(&normalize_qname(path)))
        } else {
            // `import Foo;` — a top-level name; accept (dynamic).
            true
        }
    }

    pub(crate) fn check_use(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
        classes: Option<&dyn ClassCatalog>,
    ) {
        match use_.kind {
            UseKind::BareCall | UseKind::NewCall => {
                self.check_call_use(use_, catalog, classes);
                return;
            }
            UseKind::MethodCall | UseKind::MemberAccess => {
                if self.method_resolves(use_, classes) {
                    return;
                }
                self.unresolved(use_, &use_.path);
                return;
            }
            UseKind::UseDirective => {
                self.check_use_directive(use_, catalog);
                return;
            }
            // Qualified value paths are dependencies only; never diagnostics.
            UseKind::QualifiedLoad => return,
            _ => {}
        }
        // Dotted paths (`flash.utils.Foo`) resolve as packages first.
        if use_.path.contains('.') {
            self.check_dotted_use(use_, catalog);
            return;
        }
        if self.resolve_name(use_.scope, &use_.path) {
            return;
        }
        if self.resolve_in_package(use_.scope, &use_.path, catalog) {
            return;
        }
        // Wildcard-imported names defined by staged siblings / SWC
        // seeds: the driver catalog knows `pkg.Name` even though no
        // local package table does (`import helpers.*;` plus
        // `var x:Util` with a staged `helpers/Util.as`).
        // `resolve_for_call` carries the shared wildcard walk.
        if self.resolve_for_call(use_.scope, &use_.path, catalog) {
            return;
        }
        // A bare name matching a known package (`helpers` in
        // `helpers.Util.run(…)`, recorded as a plain load of the head):
        // silent when the driver catalog knows the package (staged
        // siblings, SWC seeds) or when it is a well-known external
        // package head (`mx` in `preloader:
        // mx.preloaders.SparkDownloadProgressBar`, emitted by
        // `PreLink.codegenModuleFactory` and mirrored by the generated
        // loader; the hermetic generated-unit tests run with an empty
        // symbol table, so no catalog seed can answer there — the same
        // rule the dotted branch applies via `is_external`, extended to
        // the recorded head). Gap: a bare package used as a value
        // (`var x = helpers;`) is quieted too — no fabricated case
        // covers it, and qualifier heads are the only observed shape.
        if catalog.is_some_and(|c| c.has_package(&use_.path))
            || (matches!(use_.kind, UseKind::Load | UseKind::CallBase)
                && is_external_head(&use_.path))
        {
            return;
        }
        // Bare member reads in a class resolve through the instance chain
        // (inherited player properties like `message` are found through
        // the SWC member tables). Outside classes the strict open-world
        // rule stands.
        if matches!(use_.kind, UseKind::Load | UseKind::CallBase)
            && let Some(class) = self.enclosing_class(use_.scope)
            && self.bare_member_found(use_, &class, classes)
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// Bare/new calls: interface instantiation is strict, call slots
    /// ignore broken imports, same-package siblings count, and bare calls
    /// in a class resolve through the instance chain (inherited player
    /// methods like `dispatchEvent` are found through the SWC member
    /// tables); anything else stays a strict-method error.
    fn check_call_use(
        &mut self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
        classes: Option<&dyn ClassCatalog>,
    ) {
        // Instantiating a known interface is a strict error even
        // though an unbound UpperCamel `new` target stays a
        // warning (`kError_InterfacesCannotBeInstantiated`). A
        // class with the same name wins (constructing it is
        // fine); otherwise any visible interface fires.
        if use_.kind == UseKind::NewCall {
            let binds_class = matches!(
                self.binding_scope_of(use_.scope, &use_.path),
                Some((_, super::symbols::BindingKind::Class))
            ) || self
                .packages
                .values()
                .any(|symbols| symbols.classes.contains_key(&use_.path));
            let knows_interface = matches!(
                self.binding_scope_of(use_.scope, &use_.path),
                Some((_, super::symbols::BindingKind::Interface))
            ) || self
                .packages
                .values()
                .any(|symbols| symbols.interfaces.contains_key(&use_.path));
            if !binds_class && knows_interface {
                self.diagnostics.push(super::symbols::Diagnostic {
                    path: self.files[use_.file].clone(),
                    message: "Interfaces cannot be instantiated with the new operator.".to_string(),
                    span: use_.span,
                    severity: super::symbols::Severity::Error,
                });
                return;
            }
        }
        // Call slots ignore bindings from imports that resolve
        // nowhere (mirroring `ConstantEvaluator` slot lookup: a
        // broken import contributes no slot). Value/type positions
        // keep the open-world rule — only calls are strict.
        if self.resolve_for_call(use_.scope, &use_.path, catalog) {
            return;
        }
        if self.resolve_in_package(use_.scope, &use_.path, catalog) {
            return;
        }
        if use_.kind == UseKind::BareCall
            && let Some(class) = self.enclosing_class(use_.scope)
            && self.bare_member_found(use_, &class, classes)
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// `use namespace N`: scope bindings (definitions and imports) win;
    /// otherwise the namespace tables, external prefixes, and the driver
    /// catalog decide.
    fn check_use_directive(&mut self, use_: &Use, catalog: Option<&dyn DefinitionCatalog>) {
        if self.resolve_name(use_.scope, &use_.path) {
            return;
        }
        let known = self
            .packages
            .values()
            .any(|symbols| symbols.namespaces.contains_key(&use_.path));
        if known
            || is_external(&use_.path)
            || catalog.is_some_and(|c| c.has_definition(&normalize_qname(&use_.path)))
        {
            return;
        }
        self.unresolved(use_, &use_.path);
    }

    /// One dotted path (`flash.utils.Foo`, `helpers.Util.run`): package
    /// tables first, then the scope head, then the same-package rule and
    /// the driver catalog (staged siblings, SWC seeds).
    fn check_dotted_use(&mut self, use_: &Use, catalog: Option<&dyn DefinitionCatalog>) {
        if let Some((pkg, item)) = split_dotted(&use_.path) {
            if self.packages.get(pkg).is_some_and(|p| package_has(p, item)) {
                return;
            }
            if is_external(&use_.path) {
                return;
            }
            // Fall back to the first segment as a plain name.
            let first = use_.path.split('.').next().unwrap_or(&use_.path);
            if self.resolve_name(use_.scope, first) {
                return;
            }
            // Same-package rule on the full path's package.
            if self.resolve_in_package(use_.scope, &use_.path, catalog) {
                return;
            }
            // Staged siblings and SWC seeds (the driver catalog):
            // `helpers.Util` resolves when another unit defines it.
            if self.candidate_known(&normalize_qname(&use_.path), catalog) {
                return;
            }
            self.unresolved(use_, &use_.path);
        }
    }

    /// Scope chain + wildcard imports + `with` short-circuit.
    pub(crate) fn resolve_name(&self, mut scope: ScopeId, name: &str) -> bool {
        loop {
            let s = &self.scopes[scope.0];
            if s.kind == ScopeKind::With {
                return true;
            }
            if s.names.contains_key(name) {
                return true;
            }
            for w in &s.wildcards {
                if w.external {
                    return true;
                }
                if self
                    .packages
                    .get(&w.package)
                    .is_some_and(|p| package_has(p, name))
                {
                    return true;
                }
            }
            if let Some(parent) = s.parent {
                scope = parent;
            } else {
                return false;
            }
        }
    }

    /// Same-package names may live in another source file — or in the
    /// shared cross-unit tables (staged siblings, SWC seeds) the driver
    /// passes to [`Resolver::finish_with_catalog`].
    pub(crate) fn resolve_in_package(
        &self,
        scope: ScopeId,
        name: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if let Some(pkg) = self.scopes[scope.0].package.clone() {
            if let Some(symbols) = self.packages.get(&pkg)
                && package_has(symbols, name)
            {
                return true;
            }
            if pkg.is_empty() {
                // Top-level siblings (`P.as` next to the target) register
                // their bare name as a unit definition; the catalog sees
                // them once `resolveInheritance` runs (staged-sibling and
                // SWC-seed lookups share this path).
                if catalog.is_some_and(|c| c.has_definition(name)) {
                    return true;
                }
            } else {
                let qname = format!("{pkg}.{name}");
                if catalog.is_some_and(|c| c.has_definition(&qname)) {
                    return true;
                }
            }
        }
        false
    }
}
