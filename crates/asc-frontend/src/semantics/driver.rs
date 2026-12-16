//! Semantics: Resolver driver: sources in, diagnostics out.

use super::core::{Resolver, Use, UseKind, is_external_head};
use super::deps::DefinitionCatalog;
use super::symbols::{Diagnostic, Resolution, ScopeId, ScopeKind, Severity};
use super::util::position_trailer;
use crate::ast::Program;
use crate::diag::AscCode;
use crate::lexer::Span;
use crate::typed::ClassCatalog;
use std::collections::{HashMap, HashSet};

impl Resolver {
    /// Add one compilation unit. `path` only labels diagnostics.
    pub fn add_source(&mut self, path: &str, program: &Program) {
        let file = self.files.len();
        self.files.push(path.to_string());
        self.namespace_uris_by_file.push(HashMap::new());
        self.programs.push(program.clone());
        let file_scope = self.push_scope(ScopeKind::File, ScopeId(0), None, file);
        for pkg in &program.packages {
            self.collect_package(file, file_scope, pkg);
        }
        self.collect_block(file, file_scope, &program.statements);
    }

    /// Folded `-define` const types for qualified cast types
    /// (`as CONFIG::N`): the same evaluation the parsers splice
    /// with, retained here for the strict-gated coercion check
    /// (`ConstantEvaluator.java:1782-1787`).
    pub fn set_config_defines(&mut self, defines: &[(String, String)]) {
        self.config_cast_types =
            crate::parser::define_parse::eval_define_values(defines).const_types;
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
        // FlowAnalyzer inherited-conflict pass precedes the
        // ConstantEvaluator-shaped use checks (`As3Compiler.java:598`
        // analyze2 before `:789` analyze4). When it fires, the
        // reference driver skips analyze4 entirely (workflow gating
        // in `CompilerAPI.java:780-855`): strict use errors,
        // coercions, and the literal-coercion pair collected during
        // the walk all stay silent (reference-verified against
        // 1152 + undefined/coercion shapes).
        let flow_errors = self.check_inherited_conflicts(classes);
        let mut uses = std::mem::take(&mut self.uses);
        // Stable: collection already walks in source order; the sort only
        // guards against future out-of-order collectors.
        uses.sort_by_key(|u| (u.span.line, u.span.column));
        // `super`-context errors are FlowAnalyzer-shaped (same
        // phase as the inherited-conflict pass above): they fire
        // even when that pass did, unlike the ConstantEvaluator
        // groups below.
        let (supers, uses): (Vec<Use>, Vec<Use>) = uses
            .into_iter()
            .partition(|u| matches!(u.kind, UseKind::SuperExpression | UseKind::SuperStatement));
        for use_ in &supers {
            self.check_use(use_, catalog, classes);
        }
        let (methods, rest): (Vec<Use>, Vec<Use>) = uses.into_iter().partition(|u| {
            matches!(
                u.kind,
                UseKind::BareCall
                    | UseKind::NewCall
                    | UseKind::MethodCall
                    | UseKind::MemberAccess
                    | UseKind::LoadMember
                    | UseKind::AssignMember
            )
        });
        if !flow_errors {
            for use_ in &methods {
                self.check_use(use_, catalog, classes);
            }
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
        if flow_errors {
            // Collection-time literal coercions are analyze4-shaped
            // too (`ConstantEvaluator` binding evaluation): drop
            // them with the rest of the pass.
            self.diagnostics.retain(|d| {
                !matches!(
                    d.code,
                    AscCode::ImplicitCoercion
                        | AscCode::ImplicitCoercionToSubtype
                        | AscCode::IncompatibleDefaultValue
                )
            });
        } else {
            for use_ in &rest {
                self.check_use(use_, catalog, classes);
            }
            // ConstantEvaluator-shaped coercion pass over the finished
            // tree (`As3Compiler.java:789` analyze4), then the
            // member-initializer double-evaluation duplication
            // (`ConstantEvaluator.java:2636` + `:3611`).
            self.check_coercions(classes);
            self.duplicate_member_init_diagnostics();
        }
        Resolution {
            packages: self.packages,
            diagnostics: self.diagnostics,
        }
    }

    // ---------- resolution ----------

    /// Qualified cast type against the folded define table.
    /// Returns `true` when the use is fully handled (diagnostic
    /// emitted or deliberately silent). Mirrors
    /// `ConstantEvaluator.java:1782-1787` (`cx.coerce(rhs, typeType())`
    /// for `as`/`is`): a folded const type operand coerces its
    /// *value* type to `Class` — unrelated, error 1067 at the
    /// generated literal's 1:1 (`Context.java:765-788`,
    /// strict-gated). `instanceof` has no coerce call there; the
    /// reference crashes in its logger for bare folded types
    /// (`Cannot load from int array … "this.lineMap" is null`),
    /// so the port emits the underlying coercion diagnostic
    /// unconditionally. Dotted tails (`CONFIG::N.foo`) read a
    /// member off the folded literal: possibly-undefined access
    /// (`FlowAnalyzer`, strict-gated) at the segment span.
    pub(crate) fn check_config_cast(&mut self, use_: &Use) -> bool {
        let Some((head, rest)) = use_.path.split_once("::") else {
            return false;
        };
        let ns = head.rsplit('.').next().unwrap_or(head);
        let (name, dotted) = match rest.split_once('.') {
            Some((n, d)) => (n, Some(d)),
            None => (rest, None),
        };
        let Some(type_name) = self
            .config_cast_types
            .get(&(ns.to_string(), name.to_string()))
            .copied()
        else {
            return false;
        };
        let path = self.files[use_.file].clone();
        if let Some(tail) = dotted {
            if !self.strict {
                return true;
            }
            let seg = tail.split('.').next().unwrap_or(tail);
            let skip = u32::try_from(head.len() + 2 + name.len() + 1).unwrap_or(u32::MAX);
            let span = Span {
                offset: use_.span.offset + usize::try_from(skip).unwrap_or(usize::MAX),
                len: seg.len(),
                line: use_.span.line,
                column: use_.span.column + skip,
            };
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Access of possibly undefined property {seg} through a reference with static type {type_name}.{}",
                    position_trailer(&span),
                ),
                span,
                severity: Severity::Error,
                code: AscCode::StrictUndefinedProperty,
            });
            return true;
        }
        if use_.kind == UseKind::CastInstanceOf || self.strict {
            let span = Span {
                offset: 0,
                len: 0,
                line: 1,
                column: 1,
            };
            self.diagnostics.push(Diagnostic {
                path,
                message: format!(
                    "Implicit coercion of a value of type {type_name} to an unrelated type Class.{}",
                    position_trailer(&span),
                ),
                span,
                severity: Severity::Error,
                code: AscCode::ImplicitCoercion,
            });
        }
        true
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
            UseKind::MethodCall | UseKind::MemberAccess | UseKind::LoadMember => {
                self.check_member_load_use(use_, classes);
                return;
            }
            // Getter-only member stores (`assign_readonly.rs`):
            // silent unless the receiver chain positively proves
            // a getter-only trait over a complete base chain.
            UseKind::AssignMember => {
                self.check_assign_member_use(use_, classes);
                return;
            }
            // `super` context (`FlowAnalyzer.java:5791-5851`):
            // decided at collection (see `super_context.rs`).
            UseKind::SuperExpression | UseKind::SuperStatement => {
                self.push_super_context(use_);
                return;
            }
            UseKind::UseDirective => {
                self.check_use_directive(use_, catalog);
                return;
            }
            UseKind::NamespaceQualifier => {
                self.check_namespace_qualifier(use_, catalog);
                return;
            }
            // Qualified value paths are dependencies only; never diagnostics.
            UseKind::QualifiedLoad => return,
            UseKind::AssignTarget | UseKind::AssignTargetCompound => {
                self.check_assign_target_use(use_, catalog, classes);
                return;
            }
            _ => {}
        }
        // Qualified config cast types (`as CONFIG::N`): folded-const
        // coercion / possibly-undefined outcomes decided here.
        if matches!(
            use_.kind,
            UseKind::CastAs | UseKind::CastIs | UseKind::CastInstanceOf
        ) && self.check_config_cast(use_)
        {
            return;
        }
        // Dotted paths (`flash.utils.Foo`) resolve as packages first.
        if use_.path.contains('.') {
            self.check_dotted_use(use_, catalog);
            return;
        }
        // In strict mode the sloppy implicit-global binding never
        // counts as a resolution (the reference creates no global
        // under static semantics, so every access re-errors).
        let resolved = if self.strict {
            self.resolve_name_real(use_.scope, &use_.path)
        } else {
            self.resolve_name(use_.scope, &use_.path)
        };
        if resolved {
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
        let call_resolved = if self.strict {
            self.resolve_for_call_real(use_.scope, &use_.path, catalog)
        } else {
            self.resolve_for_call(use_.scope, &use_.path, catalog)
        };
        if call_resolved {
            return;
        }
        // A bare known-package name used as a value is an error
        // (`kError_IllegalPackageReference`); a dotted qualifier head stays
        // silent. `package_value_is_error` carries the Java citations.
        if self.package_value_is_error(use_, catalog) {
            return;
        }
        // A known package head (`helpers` in `helpers.Util.run(…)`) stays
        // silent, as does a well-known external package head (`mx` in
        // `preloader:mx.preloaders.SparkDownloadProgressBar`, emitted by
        // `PreLink.codegenModuleFactory`; no catalog seed exists in the
        // hermetic generated-unit tests). The dotted `is_external` rule is
        // extended to the recorded head.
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
        // Instantiating a known interface is strict even though an unbound
        // UpperCamel `new` target stays a warning. A same-named class wins;
        // otherwise any visible interface fires.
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
                    code: AscCode::Uncoded,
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
}
