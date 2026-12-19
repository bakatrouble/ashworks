//! ASC adapter symbol helpers (split from `asc` for the line cap).

use super::super::dotted;
use flex_resolve::{CompilationUnit, MultiName};

pub(super) fn pkg_name_opt(package: &str) -> Option<&str> {
    if package.is_empty() {
        None
    } else {
        Some(package)
    }
}

/// Record top-level definitions from one statement. Dependencies are NOT
/// collected here — they come from per-use resolution
/// ([`flex_resolve::resolve::asc_dependency_qnames`]), so unused imports and bare base names never
/// become link roots.
///
/// Namespaces join the class/interface entries: `use namespace nsA`
/// resolves through the same definition catalog (`resolveInheritance`
/// registers every top-level definition, and the reference pulls a
/// namespace file off the source path exactly like a class file).
///
/// The recorded kinds mirror `As3Compiler.transferDefinitions`
/// (`As3Compiler.java:1051-1096`): classes/interfaces, named
/// functions, each `var`/`const` binding, and namespaces become
/// top-level definitions of the unit.
pub(super) fn collect_stmt_def(
    package: Option<&str>,
    stmt: &asc_frontend::ast::Stmt,
    unit: &mut CompilationUnit,
) {
    use asc_frontend::ast::StmtKind;
    let mut names: Vec<String> = Vec::new();
    match &stmt.kind {
        StmtKind::Class(class) => names.push(class.name.to_string()),
        StmtKind::Interface(iface) => names.push(iface.name.to_string()),
        StmtKind::NamespaceDef { name, .. } => names.push(name.to_string()),
        StmtKind::Function(func) => {
            if let Some(name) = &func.name {
                names.push(name.to_string());
            }
        }
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                names.push(binding.name.to_string());
            }
        }
        _ => {}
    }
    for name in names {
        let qname = match package {
            Some(pkg) => dotted(pkg, &name),
            None => name,
        };
        unit.defs.add_top_level(flex_ids::QName::parse_any(&qname));
    }
}

/// Record unresolved MultiNames of the given categories on the unit —
/// the port's `transferDependencies` harvest: parse1 inheritance
/// (`InheritanceEvaluator` input), analyze1 namespaces, analyze2
/// types + namespaces (Java sites in `driver/resolve.rs` module docs).
/// The driver's resolve phases promote them; history-skip/dedup live
/// in [`flex_resolve::UnitResolveState`].
pub(super) fn harvest_multi_names(
    resolver: &asc_frontend::semantics::Resolver,
    unit: &mut CompilationUnit,
    kinds: &[asc_frontend::semantics::DepKind],
) {
    use asc_frontend::semantics::DepKind;
    for use_ in resolver.multi_name_uses() {
        if !kinds.contains(&use_.kind) {
            continue;
        }
        let name = MultiName::new(
            use_.namespaces
                .iter()
                .map(|ns| flex_ids::Symbol::intern(ns))
                .collect(),
            flex_ids::Symbol::intern(&use_.local),
        );
        match use_.kind {
            DepKind::Inheritance => unit.resolve_state.add_inheritance(name),
            DepKind::Namespace => unit.resolve_state.add_namespace(name),
            DepKind::Signature => unit.resolve_state.add_type(name),
            DepKind::Expression => unit.resolve_state.add_expression(name),
        }
    }
}

/// Clone of `symbols` with minimal stub definitions for the
/// generated factory template's bare framework references
/// (`mx.events.EventDispatcher.addEventListener`, the
/// `FlexModuleFactory.allow*` getters through the SystemManager
/// chain, `ISWFContext`) filled in only where the catalog lacks
/// them; `None` when already complete (full SWC catalogs take the
/// unmodified path). Stub sources are written to a scratch dir on
/// demand — the same provisioning shape as the hermetic
/// generated-unit tests.
pub(crate) fn augmented_symbols(
    symbols: &flex_resolve::SymbolTable,
) -> Option<flex_resolve::SymbolTable> {
    let mut augmented = symbols.clone();
    seed_factory_stubs(&mut augmented).then_some(augmented)
}

/// Register minimal stub definitions for the generated factory
/// template's bare framework references (`addEventListener` and
/// the `allow*` getters through the SystemManager chain, plus
/// `ISWFContext`) into `symbols`, only where absent (stub sources
/// are written to a scratch dir for the member tables). Returns
/// whether anything was seeded; full SWC catalogs are untouched.
pub fn seed_factory_stubs(symbols: &mut flex_resolve::SymbolTable) -> bool {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function create(...params):Object{return null;}public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let mut needed: Vec<(&str, &str, &str)> = Vec::new();
    // (stable dir name below: the stub texts are constants, and
    // the seeded source paths enter symbol-table fingerprints —
    // a per-process dir would make cache keys process-relative)
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next())
            && symbols.lookup_str(qname).is_none()
        {
            needed.push((qname, file, text));
        }
    }
    if needed.is_empty() {
        return false;
    }
    let dir = std::env::temp_dir().join("flex-gen-stubs");
    let _ = std::fs::create_dir_all(&dir);
    let mut seeded = false;
    for (qname, file, text) in needed {
        let path = dir.join(file);
        // Atomic publish: the stable dir is shared across
        // processes (and threads — concurrent Drivers in one
        // process must not share a staging path), so stage beside
        // it under a pid+thread-unique name and rename into place.
        // A lost rename is not a lost define: the stub texts are
        // constants, so a winner's published file at `path` is
        // byte-identical — define against it instead of skipping
        // (skipping moved every later symbol-keyed cache key,
        // FLEX-212).
        let thread = std::thread::current().id();
        let staged = dir.join(format!("{file}.tmp-{}-{thread:?}", std::process::id()));
        let published = std::fs::write(&staged, text).is_ok()
            && (std::fs::rename(&staged, &path).is_ok() || path.is_file());
        let _ = std::fs::remove_file(&staged);
        if published {
            seeded |= symbols.define_str(qname, &path.to_string_lossy());
        }
    }
    if seeded {
        symbols.publish_snapshot();
    }
    seeded
}
