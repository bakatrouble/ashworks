//! Semantics: Dependency queries and the definition-catalog boundary.

use super::core::{Resolver, Use, UseKind, is_external};
use super::symbols::{BindingKind, ScopeId, ScopeKind};
use super::util::package_has;
use ash_ids::QName;
use std::collections::HashSet;

/// Per-use dependency kind, mirroring `SwcDependencySet` catalog codes
/// (`i`/`n`/`s`/`e`) and `CompilationUnit` dependency sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DepKind {
    /// `extends` / `implements` (`unit.inheritance`, catalog `i`).
    Inheritance,
    /// `ns::` qualifiers (`unit.namespaces`, catalog `n`).
    Namespace,
    /// Type positions: annotations, `as`/`is`/`instanceof`, `Vector.<T>`
    /// (`unit.types`, catalog `s`).
    Signature,
    /// Value positions: loads and calls (`unit.expressions`, catalog `e`).
    Expression,
}

impl DepKind {
    /// Catalog `type` code (`i`/`n`/`s`/`e`, as in `catalog.xml`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            DepKind::Inheritance => "i",
            DepKind::Namespace => "n",
            DepKind::Signature => "s",
            DepKind::Expression => "e",
        }
    }

    /// Inverse of [`DepKind::code`].
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "i" => Some(DepKind::Inheritance),
            "n" => Some(DepKind::Namespace),
            "s" => Some(DepKind::Signature),
            "e" => Some(DepKind::Expression),
            _ => None,
        }
    }

    pub(crate) fn for_use(kind: UseKind) -> Self {
        match kind {
            UseKind::Base => DepKind::Inheritance,
            UseKind::Qualifier | UseKind::NamespaceQualifier | UseKind::UseDirective => {
                DepKind::Namespace
            }
            UseKind::Type | UseKind::CastAs | UseKind::CastIs | UseKind::CastInstanceOf => {
                DepKind::Signature
            }
            UseKind::Load
            | UseKind::BareCall
            | UseKind::NewCall
            | UseKind::CallBase
            | UseKind::MethodCall
            | UseKind::MemberAccess
            | UseKind::StoreMemberAccess
            | UseKind::LoadMember
            | UseKind::AssignTarget
            | UseKind::AssignTargetCompound
            | UseKind::AssignMember
            | UseKind::IncrementOperand
            | UseKind::DecrementOperand
            | UseKind::SuperExpression
            | UseKind::SuperStatement
            | UseKind::QualifiedLoad => DepKind::Expression,
        }
    }
}

/// One actually-referenced definition (resolved QName + referencing use kind).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Dependency {
    pub qname: String,
    pub kind: DepKind,
}

/// External definition source for name resolution (SWC catalog, driver table).
pub trait DefinitionCatalog {
    /// `true` when `qname` names a known definition (both folds).
    fn has_definition(&self, qname: &str) -> bool;

    /// `true` when `package` names a known package (for `a.b.*`).
    /// Defaults to `false` (existing implementors keep working;
    /// `SharedTables` overrides it).
    fn has_package(&self, _package: &str) -> bool {
        false
    }
}

impl DefinitionCatalog for () {
    fn has_definition(&self, _qname: &str) -> bool {
        false
    }
}

#[expect(
    clippy::implicit_hasher,
    reason = "test-only catalog over HashSet<String>; the hasher is irrelevant"
)]
impl DefinitionCatalog for HashSet<String> {
    fn has_definition(&self, qname: &str) -> bool {
        if self.contains(qname) {
            return true;
        }
        let dotted = qname.replace(':', ".");
        if self.contains(&dotted) {
            return true;
        }
        if let Some(i) = dotted.rfind('.') {
            let mut colon = dotted.clone();
            colon.replace_range(i..=i, ":");
            if self.contains(&colon) {
                return true;
            }
        }
        false
    }
}

/// Dotted normal form for dependency QNames (`:` → `.`).
pub(crate) fn normalize_qname(qname: &str) -> String {
    qname.replace(':', ".")
}

impl Resolver {
    pub(crate) fn resolve_use_qname(
        &self,
        use_: &Use,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Option<(String, DepKind)> {
        if matches!(
            use_.kind,
            UseKind::MethodCall
                | UseKind::MemberAccess
                | UseKind::StoreMemberAccess
                | UseKind::LoadMember
                | UseKind::AssignMember
        ) {
            // Receiver-typed accesses: the bare member name must not
            // resolve as a package/scope definition (a field named like
            // an imported class would mint a junk expression edge).
            return None;
        }
        if use_.kind == UseKind::CallBase {
            // Static-call receiver (`Helper.run()`): an expression-set
            // edge in Java's DependencyGraph when the receiver is an
            // imported class (`ObjectUtil.compare(…)` in generated
            // styles bodies). Locals/params record no edge.
            return self
                .resolve_call_base(&use_.path, use_.scope, catalog)
                .map(|qname| (qname, DepKind::Expression));
        }
        if use_.kind == UseKind::QualifiedLoad {
            let candidate = normalize_qname(&use_.path);
            if self.qualified_definition(&candidate, catalog) {
                return Some((candidate, DepKind::Expression));
            }
            return None;
        }
        let kind = DepKind::for_use(use_.kind);
        let qname = if use_.path.contains('.') || use_.path.contains(':') {
            self.resolve_dotted(use_.scope, &use_.path, catalog)
        } else {
            self.resolve_bare(&use_.path, use_.scope, catalog)
        }?;
        // Package-head-only resolutions (see `deps_harvest`) mint
        // no edge: the linker would expand the bare package.
        if self.is_package_only_resolution(&qname, kind, catalog) {
            return None;
        }
        Some((qname, kind))
    }

    /// Resolve a bare name to its definition QName, or `None` for locals,
    /// builtins, dynamic bodies, and unresolvable names.
    ///
    /// Bindings win over wildcards at any level (so the `trace` builtin
    /// beats `mx.controls.*`); wildcards apply innermost-first only when
    /// no scope binds the name.
    pub(crate) fn resolve_bare(
        &self,
        name: &str,
        scope: ScopeId,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Option<String> {
        let package = self.scopes[scope.0].package.clone();
        // 1. Scope bindings, innermost first (explicit imports included).
        let mut wildcards: Vec<String> = Vec::new();
        let mut current = scope;
        loop {
            let scoped = &self.scopes[current.0];
            if scoped.kind == ScopeKind::With {
                return None;
            }
            if let Some(binding) = scoped.lookup_any(name) {
                match &binding.kind {
                    BindingKind::Import { path, .. } => {
                        let candidate = normalize_qname(path);
                        return self
                            .candidate_known(&candidate, catalog)
                            .then_some(candidate);
                    }
                    // Explicit `XML`/`XMLList` references enter the
                    // reference unresolved sets (`As3Compiler.java:
                    // 606-609`); XML literals never reference the
                    // name, so they record nothing. Other builtins
                    // stay edge-free here (the report pass re-derives
                    // the implicit ones it keeps).
                    BindingKind::Builtin if matches!(name, "XML" | "XMLList") => {
                        return Some(name.to_string());
                    }
                    _ => return None,
                }
            }
            for wildcard in &scoped.wildcards {
                if !wildcards.contains(&wildcard.package) {
                    wildcards.push(wildcard.package.clone());
                }
            }
            if let Some(parent) = scoped.parent {
                current = parent;
            } else {
                break;
            }
        }
        // 2. Wildcards, innermost first — candidates verified against the
        // local package table or the catalog across *every* wildcard first,
        // so a name lands in the package that actually defines it instead of
        // the first implicit wildcard whose external prefix auto-accepts the
        // candidate (`flash.accessibility.*` heads the MXML implicit imports,
        // so bare `Binding`/`CSSCondition` junk-resolved there). The unverified
        // fallback below is catalog-less only: with a catalog, no verified
        // candidate means no dep guess in the first wildcard package
        // (`flash.display.*` + `flash.events.*` + bare `Event` recorded the
        // nonexistent `flash.display.Event`, poisoning downstream resolution).
        for pkg in &wildcards {
            let candidate = format!("{pkg}.{name}");
            if self.qualified_definition(&candidate, catalog) {
                return Some(candidate);
            }
        }
        // 2b. A catalog-verified same-package sibling beats the
        // unverified external fallback below: without this, a bare
        // `HelperDoc` in generated code (implicit `flash.*`
        // wildcards first) records a junk `flash.accessibility.
        // HelperDoc` edge and the same-package file never stages.
        {
            let pkg = package.clone().unwrap_or_default();
            if pkg.is_empty() {
                if catalog.is_some_and(|known| known.has_definition(name)) {
                    return Some(name.to_string());
                }
            } else {
                let candidate = format!("{pkg}.{name}");
                if self.candidate_known(&candidate, catalog) {
                    return Some(candidate);
                }
                // Default-package sibling, catalog-verified, beats
                // the unverified external wildcard fallback below.
                if self.candidate_known(name, catalog) {
                    return Some(name.to_string());
                }
            }
        }
        if catalog.is_none()
            && let Some(candidate) = self.unverified_wildcard_guess(&wildcards, name)
        {
            return Some(candidate);
        }
        // 3. Same-package sibling (another file): only when known — a
        // same-file sibling would have been a scope binding above. The
        // empty (top-level) package resolves the bare name itself against
        // the catalog (staged siblings, SWC seeds); builtins never reach
        // here (they bind in the global scope, step 1). File scope has
        // no package (`None`): outside-`package` (file-internal)
        // definitions resolve bare references in the empty package,
        // mirroring `resolve_in_package`.
        let pkg = package.unwrap_or_default();
        if !pkg.is_empty() {
            let candidate = format!("{pkg}.{name}");
            if self.candidate_known(&candidate, catalog) {
                return Some(candidate);
            }
            // Default-package fallback (see `resolve_in_package`):
            // a bare name defined in the empty package resolves
            // there from a named package.
            if self.candidate_known(name, catalog) {
                return Some(name.to_string());
            }
        } else if self.candidate_known(name, catalog) {
            return Some(name.to_string());
        }
        None
    }

    /// Resolve a dotted (`a.b.C`, possibly colon-form) path: the
    /// in-scope definition prefix (see
    /// [`Self::dotted_definition_qname`]) — catalog knowledge alone
    /// records no edge, matching the reference's per-file scope.
    pub(crate) fn resolve_dotted(
        &self,
        scope: ScopeId,
        path: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> Option<String> {
        let base = ash_asc_parser::ast::TypeRef::from_printed(
            path,
            ash_asc_parser::lexer::Span::default(),
        )
        .head();
        self.dotted_definition_qname(scope, &base, catalog)
    }

    /// `true` when the dotted `candidate` names a definition in a known
    /// package or the catalog (no external-prefix shortcut: a package path
    /// such as `spark.skins.spark` is not a definition).
    pub(crate) fn qualified_definition(
        &self,
        candidate: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if let Some(qname) = QName::try_parse_dotted(candidate)
            && self
                .packages
                .get(qname.package().as_str())
                .is_some_and(|symbols| package_has(symbols, qname.local().as_str()))
        {
            return true;
        }
        catalog.is_some_and(|known| known.has_definition(candidate))
    }

    /// `true` when `candidate` (dotted) names a definition visible here:
    /// external prefix, local package table, or the SWC/sibling catalog.
    /// Bare top-level names never count (dynamic, like `import Foo;`).
    pub(crate) fn candidate_known(
        &self,
        candidate: &str,
        catalog: Option<&dyn DefinitionCatalog>,
    ) -> bool {
        if candidate.contains('.') || candidate.contains(':') {
            if is_external(candidate) {
                return true;
            }
            if let Some(qname) = QName::try_parse_dotted(candidate)
                && self
                    .packages
                    .get(qname.package().as_str())
                    .is_some_and(|symbols| package_has(symbols, qname.local().as_str()))
            {
                return true;
            }
            if catalog.is_some_and(|known| known.has_definition(candidate)) {
                return true;
            }
        }
        // Top-level sibling: the catalog is the only authority (no
        // package table entry exists for the empty package, and builtins
        // bind in scope so they never reach this check unbound).
        catalog.is_some_and(|known| known.has_definition(candidate))
    }

    /// Bare names (or dotted-chain heads) with no visible binding in
    /// scope; the staging layer probes these against the source path.
    #[must_use]
    pub fn unbound_bare_names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for use_ in &self.uses {
            if matches!(
                use_.kind,
                UseKind::MemberAccess
                    | UseKind::StoreMemberAccess
                    | UseKind::LoadMember
                    | UseKind::AssignMember
            ) {
                // `this.x` / `recv.x =` names a member, never a
                // sibling source file.
                continue;
            }
            // Dotted chains probe by head segment (`ModElements.
            // BACKGROUND` may name a sibling via wildcard/package);
            // bound heads (locals, params, imports) never probe.
            let head = use_.path.split(['.', ':']).next().unwrap_or(&use_.path);
            if !head.is_empty()
                && self.binding_scope_of(use_.scope, head).is_none()
                && !out.iter().any(|name| name == head)
            {
                out.push(head.to_string());
            }
        }
        out
    }
}
