//! ASC adapter symbol helpers (split from `asc` for the line cap).

use super::super::dotted;
use crate::{CompilationUnit, MultiName};

pub(super) fn pkg_name_opt(package: &str) -> Option<&str> {
    if package.is_empty() {
        None
    } else {
        Some(package)
    }
}

/// Record top-level definitions from one statement. Dependencies are NOT
/// collected here — they come from per-use resolution
/// ([`asc_dependency_qnames`]), so unused imports and bare base names never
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
    use asc_frontend::ast::Stmt;
    let mut names: Vec<String> = Vec::new();
    match stmt {
        Stmt::Class(class) => names.push(class.name.clone()),
        Stmt::Interface(iface) => names.push(iface.name.clone()),
        Stmt::NamespaceDef { name, .. } => names.push(name.clone()),
        Stmt::Function(func) => {
            if let Some(name) = &func.name {
                names.push(name.clone());
            }
        }
        Stmt::Var(var) => {
            for binding in &var.bindings {
                names.push(binding.name.clone());
            }
        }
        _ => {}
    }
    for name in names {
        let qname = match package {
            Some(pkg) => dotted(pkg, &name),
            None => name,
        };
        unit.add_definition(qname);
    }
}

/// Record unresolved MultiNames of the given categories on the unit —
/// the port's `transferDependencies` harvest
/// (`As3Compiler.java:1155-1208`): parse1 inheritance
/// (`InheritanceEvaluator` input, `As3Compiler.java:418-424`), analyze1
/// namespaces (`As3Compiler.java:544`), analyze2 types + namespaces
/// (`As3Compiler.java:606-608`). The driver's resolve phases promote
/// them (`CompilerAPI.java:3127-3175`, `:3177-3225`, `:3561-3660`);
/// history-skip/dedup live in [`crate::UnitResolveState`].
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
        let name = MultiName::new(use_.namespaces, use_.local);
        match use_.kind {
            DepKind::Inheritance => unit.resolve_state.add_inheritance(name),
            DepKind::Namespace => unit.resolve_state.add_namespace(name),
            DepKind::Signature => unit.resolve_state.add_type(name),
            DepKind::Expression => {}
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
pub(super) fn augmented_symbols(symbols: &crate::SymbolTable) -> Option<crate::SymbolTable> {
    let mut augmented = crate::SymbolTable {
        definitions: symbols.definitions.clone(),
        multi_names: symbols.multi_names.clone(),
    };
    seed_factory_stubs(&mut augmented).then_some(augmented)
}

/// Register minimal stub definitions for the generated factory
/// template's bare framework references (`addEventListener` and
/// the `allow*` getters through the SystemManager chain, plus
/// `ISWFContext`) into `symbols`, only where absent (stub sources
/// are written to a scratch dir for the member tables). Returns
/// whether anything was seeded; full SWC catalogs are untouched.
pub fn seed_factory_stubs(symbols: &mut crate::SymbolTable) -> bool {
    const STUBS: &str = "mx.events.EventDispatcher|EventDispatcher.as|package mx.events{public class EventDispatcher{public function addEventListener(t:String,l:Function,u:Boolean=false,p:int=0,w:Boolean=true):void{}}}\nmx.core.FlexModuleFactory|FlexModuleFactory.as|package mx.core{import mx.events.EventDispatcher;public class FlexModuleFactory extends EventDispatcher{public function get allowDomainsInNewRSLs():Boolean{return true;}public function get allowInsecureDomainsInNewRSLs():Boolean{return true;}}}\nmx.managers.SystemManager|SystemManager.as|package mx.managers{import mx.core.FlexModuleFactory;public class SystemManager extends FlexModuleFactory{}}\nflashx.textLayout.compose.ISWFContext|ISWFContext.as|package flashx.textLayout.compose{public interface ISWFContext{function callInContext(fn:Function,thisArg:Object,argArray:Array,returns:Boolean=true):*;}}";
    let mut needed: Vec<(&str, &str, &str)> = Vec::new();
    for line in STUBS.lines() {
        let mut parts = line.splitn(3, '|');
        if let (Some(qname), Some(file), Some(text)) = (parts.next(), parts.next(), parts.next())
            && symbols.lookup(qname).is_none()
        {
            needed.push((qname, file, text));
        }
    }
    if needed.is_empty() {
        return false;
    }
    let dir = std::env::temp_dir().join(format!("flex-gen-stubs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mut seeded = false;
    for (qname, file, text) in needed {
        let path = dir.join(file);
        if std::fs::write(&path, text).is_ok() {
            seeded |= symbols.define(qname, &path.to_string_lossy());
        }
    }
    seeded
}
