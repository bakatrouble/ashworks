//! `As3Compiler` adapter: real `asc-frontend` parse plus the eight extension passes.

mod class_file;
mod include;
mod strip_trace;

pub(crate) use class_file::check_class_filename;
pub(crate) use include::{IncludeSegment, expand_includes, expand_includes_mapped};

use super::asc_lower::{as3_phase, finish_generate_with, lower_asc_program, run_as3_extensions};
use super::{asc_dependency_qnames, dotted, fail, parse_asc_with};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};
use strip_trace::strip_trace_statements;

/// `As3Compiler` + the eight extension passes (slot [`CompilerSlot::Asc`]).
///
/// `parse1` runs the real `asc-frontend` parser and registers top-level
/// QNames + import/base dependencies. `analyze` runs the real
/// `semantics::Resolver` plus the matching `flex-as3` extension phase over
/// [`lower_asc_program`] output. `generate` runs the Generate-phase passes
/// and emits real ABC bytes via [`crate::abc_emit`].
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "strict/omit-trace/debug/keep-embed are independent compiler-configuration toggles, not a state machine"
)]
pub struct AscAdapter {
    /// `compiler.strict` (`-strict`, default true): undefined calls become
    /// `Call to a possibly undefined method …` errors.
    pub strict: bool,
    /// Mirror of `compiler.omit-trace-statements` (reference default on).
    pub omit_trace_statements: bool,
    /// Mirror of `compiler.debug` (reference mxmlc default off).
    pub debug: bool,
    /// `-compiler.keep-as3-metadata` names `Embed`
    /// (`BytecodeEmitter`'s `keepEmbed` gate; reference default off).
    pub keep_embed_metadata: bool,
    /// `-define=CONFIG::name,value` pairs: `CONFIG::name { … }` blocks
    /// splice only when truthy, undefined names error at parse.
    pub defines: Vec<(String, String)>,
    /// Player/framework ABC member tables (lazily parsed per defining
    /// SWC, cached per compile): inherited player members (`message`,
    /// `dispatchEvent`) resolve instead of erroring, while genuinely
    /// unknown names still error.
    abc: crate::resolve::AbcCache,
}

impl Default for AscAdapter {
    fn default() -> Self {
        AscAdapter {
            strict: false,
            omit_trace_statements: true,
            debug: false,
            keep_embed_metadata: false,
            defines: Vec::new(),
            abc: crate::resolve::AbcCache::new(),
        }
    }
}

impl AscAdapter {
    #[must_use]
    pub fn new() -> Self {
        AscAdapter::default()
    }

    /// Set `-strict` (undefined-call errors) for the resolver pass.
    #[must_use]
    pub fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Set `CONFIG::name` define values for parsing.
    #[must_use]
    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
        self
    }

    /// Expression deps the reference never records: bare SWC package functions.
    /// Java's `transferDependencies` moves only runtime-unresolved refs
    /// into `unit.expressions`; a resolved free-function call (imported
    /// or playerglobal) enters no dependency set, so the dep and its
    /// `ext` entry must not be harvested. Class-valued expression deps
    /// are unaffected.
    fn is_package_function_dep(
        &self,
        dep: &asc_frontend::semantics::Dependency,
        symbols: &crate::SymbolTable,
    ) -> bool {
        dep.kind == asc_frontend::semantics::DepKind::Expression
            && self.abc.is_package_function(symbols, &dep.qname)
    }
}

impl SubCompiler for AscAdapter {
    fn name(&self) -> &'static str {
        "asc"
    }

    fn slot(&self) -> CompilerSlot {
        CompilerSlot::Asc
    }

    fn is_supported(&self, mime: &str) -> bool {
        mime == crate::mime::AS
    }

    fn preprocess(&self, source: &Source) -> Result<(), CompileError> {
        parse_asc_with(source, Stage::Preprocess, &self.defines).map(|_| ())
    }

    fn parse1(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let program = parse_asc_with(source, Stage::Parse1, &self.defines)?;
        check_class_filename(source, &program)?;
        // QNames + per-use dependencies straight from the real tree (mirrors
        // `resolveInheritance` input: `findInheritance` over parse1 output).
        // Definitions only from the declaration walk — dependencies come
        // from name resolution below, never raw import specs (a bare
        // `import mx.controls.*` would otherwise pull the whole package at
        // link time).
        for pkg in &program.packages {
            let package = pkg.name.clone().unwrap_or_default();
            for item in &pkg.items {
                if let asc_frontend::ast::PackageItem::Stmt(stmt) = item {
                    collect_stmt_def(pkg_name_opt(&package), stmt, unit);
                }
            }
        }
        for stmt in &program.statements {
            collect_stmt_def(None, stmt, unit);
        }
        // Forward-reference census for the driver's placeholder fill.
        unit.defined_classes = abc::emitter::refs::defined_classes(&program);
        unit.referenced_names = abc::emitter::refs::referenced_names(&program);
        unit.implements_interfaces = crate::implements::implements_interfaces(&program);
        unit.class_census = abc::emitter::class_census(&program);
        let catalog = crate::resolve::SymbolCatalog::new(&*symbols);
        for dep in asc_dependency_qnames(&program, &source.name, Some(&catalog)) {
            if !self.is_package_function_dep(&dep, symbols) {
                unit.add_dependency_kinded(dep.qname, dep.kind.code());
            }
        }
        // `[ResourceBundle("…")]` / `[Mixin]` metadata feed the PreLink
        // resource-bundle and mixin lists (mirrors `SyntaxTreeEvaluator`
        // populating `resourceBundleHistory` / `mixins`). The AST drops
        // metadata, so the source text is scraped directly.
        if let Ok(text) = source.load_text() {
            for name in crate::codegen::scrape_resource_bundles(&text) {
                unit.add_resource_bundle(name);
            }
            for name in crate::codegen::scrape_mixins(&text) {
                unit.add_mixin(name);
            }
        }
        unit.context
            .set("asc.classes", unit.definitions.len().to_string());
        Ok(())
    }

    fn parse2(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        // `parse2` in Java re-enters the ASC parser for the second half;
        // the spike re-parses to validate (trees are released between
        // phases in `batch2`, same as Java's early tree release).
        parse_asc_with(source, Stage::Parse2, &self.defines).map(|_| {
            unit.context.set("asc.parse2", "ok");
        })
    }

    fn analyze(
        &self,
        source: &Source,
        pass: u8,
        unit: &mut CompilationUnit,
        symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let stage = match pass {
            1 => Stage::Analyze1,
            2 => Stage::Analyze2,
            3 => Stage::Analyze3,
            _ => Stage::Analyze4,
        };
        // `[Embed]` transcoding validation first (`EmbedEvaluator` runs in
        // parse2, ahead of analysis): reference-fidelity errors abort here.
        let program = parse_asc_with(source, stage, &self.defines)?;
        if pass == 1 {
            let text = source
                .load_text()
                .map_err(|message| fail(source, stage, message))?;
            super::embed::validate_embeds(source, &program, &text, symbols)?;
        }
        // Real name resolution (`FlowAnalyzer` fa_part1 + `resolveInheritance`).
        let mut lowered = lower_asc_program(&program);
        // Declarative per-use deps over the lowered skeleton (superclass /
        // interfaces / member types, `i`/`s` kinds) — the resolver's
        // expression-level names join the same list below.
        for dep in flex_as3::dependencies::program_dependencies(&lowered) {
            unit.add_dependency_kinded(dep.qname, dep.kind.code());
        }
        let mut resolver = asc_frontend::semantics::Resolver::new();
        resolver.set_strict(self.strict);
        resolver.add_source(&source.name, &program);
        // Per-use refresh with the full table (SWC seeds + every unit's
        // definitions via `resolveInheritance`): staged siblings resolve
        // here even though analysis stays per-unit.
        let catalog = crate::resolve::SymbolCatalog::new(&*symbols);
        for dep in resolver.referenced_definitions(Some(&catalog)) {
            if !crate::resolve::is_wildcard_spec(&dep.qname)
                && !self.is_package_function_dep(&dep, symbols)
            {
                unit.add_dependency_kinded(dep.qname, dep.kind.code());
            }
        }
        // The error check sees the same world as dependency collection:
        // SWC-seeded (and sibling) definitions resolve here, mirroring
        // `resolveImportStatements` running against the SWC context — plus
        // the member tables for SWC-defined bases, mirroring the
        // reference's ABC-backed inheritance checks.
        let tables = crate::resolve::AbcMemberTables::new(&*symbols, &self.abc);
        // Thin-config compiles (no SWC seeds for the generated
        // factory's bare framework references) provision minimal
        // stub definitions for the resolution check only, mirroring
        // the hermetic test provisioning in
        // `tests/generated_units.rs`; full catalogs take the
        // unchanged path and dependency collection above is
        // unaffected.
        let resolution = match augmented_symbols(symbols) {
            Some(augmented) => {
                let catalog = crate::resolve::SymbolCatalog::new(&augmented);
                let tables = crate::resolve::AbcMemberTables::new(&augmented, &self.abc);
                resolver.finish_with_catalog(Some(&catalog), Some(&tables))
            }
            None => resolver.finish_with_catalog(Some(&catalog), Some(&tables)),
        };
        let errors: Vec<String> = resolution
            .errors()
            .map(|diag| format!("{}: {}", diag.path, diag.message_with_position()))
            .collect();
        if !errors.is_empty() {
            return Err(fail(source, stage, errors.join("; ")));
        }
        // Real extension passes over the lowered skeleton.
        if let Some(phase) = as3_phase(stage) {
            run_as3_extensions(phase, &mut lowered)
                .map_err(|message| fail(source, stage, message))?;
        }
        unit.context.set(
            format!("asc.analyze{pass}"),
            lowered.classes.len().to_string(),
        );
        Ok(())
    }

    fn generate(
        &self,
        source: &Source,
        unit: &mut CompilationUnit,
        _symbols: &mut crate::SymbolTable,
    ) -> Result<(), CompileError> {
        let raw = source
            .load_text()
            .map_err(|message| fail(source, Stage::Generate, message))?;
        // Generate sees the same include-expanded text as every other phase
        // (included declarations must reach ABC, not just resolution).
        let text = expand_includes(source, &raw);
        let mut program = asc_frontend::parser::parse_with_defines(&text, &self.defines)
            .map_err(|err| fail(source, Stage::Generate, err.to_string()))?;
        // `omitTrace` (`!debug && omit-trace-statements`, both reference
        // defaults): bare `trace(...)` calls become empty statements
        // (reference `NodeFactory.callExpression`).
        if self.omit_trace_statements && !self.debug {
            strip_trace_statements(&mut program);
        }
        // Diagnostic render of the pass-rewritten program; link input is the
        // real ABC emitted below.
        let code = flex_as3::ast::render(&lower_asc_program(&program));
        unit.record_frame_metadata(&text);
        unit.generated_text = Some(code);
        finish_generate_with(
            source,
            unit,
            &program,
            &text,
            crate::abc_emit::EmitOptions {
                debug: self.debug,
                keep_embed_metadata: self.keep_embed_metadata,
                // Synthetic MXML renderer units (driver-flagged
                // `mxml.extra_document`) are MxmlCompiler documents in
                // Java, so their namespace-variable loads take the
                // MXML-document kind; plain .as / PreLink units keep
                // the package kind.
                mxml_document: unit.context.get("mxml.extra_document").is_some(),
                debug_line_map: None,
                source_eof_line: None,
                interface_first_dep: false,
                implements_entry_ordinal: unit.implements_entry_ordinal,
                debug_ops: None,
                debug_file_verbatim: false,
            },
        )
    }

    fn postprocess(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
        if unit.bytes.is_none() {
            return Err(fail(
                source,
                Stage::Postprocess,
                "no output bytes".to_string(),
            ));
        }
        Ok(())
    }
}

fn pkg_name_opt(package: &str) -> Option<&str> {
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
fn collect_stmt_def(
    package: Option<&str>,
    stmt: &asc_frontend::ast::Stmt,
    unit: &mut CompilationUnit,
) {
    use asc_frontend::ast::Stmt;
    let name = match stmt {
        Stmt::Class(class) => Some(class.name.clone()),
        Stmt::Interface(iface) => Some(iface.name.clone()),
        Stmt::NamespaceDef { name, .. } => Some(name.clone()),
        _ => None,
    };
    if let Some(name) = name {
        let qname = match package {
            Some(pkg) => dotted(pkg, &name),
            None => name,
        };
        unit.add_definition(qname);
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
fn augmented_symbols(symbols: &crate::SymbolTable) -> Option<crate::SymbolTable> {
    let mut augmented = crate::SymbolTable {
        definitions: symbols.definitions.clone(),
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
