//! `As3Compiler` adapter: real `asc-frontend` parse plus the eight extension passes.

mod class_file;
mod include;

pub(crate) use class_file::check_class_filename;
pub(crate) use include::expand_includes;

use super::asc_lower::{as3_phase, finish_generate, lower_asc_program, run_as3_extensions};
use super::{asc_dependency_qnames, dotted, fail, parse_asc_with};
use crate::{CompilationUnit, CompileError, CompilerSlot, Source, Stage, SubCompiler};

/// `As3Compiler` + the eight extension passes (slot [`CompilerSlot::Asc`]).
///
/// `parse1` runs the real `asc-frontend` parser and registers top-level
/// QNames + import/base dependencies. `analyze` runs the real
/// `semantics::Resolver` plus the matching `flex-as3` extension phase over
/// [`lower_asc_program`] output. `generate` runs the Generate-phase passes
/// and emits real ABC bytes via [`crate::abc_emit`].
#[derive(Debug)]
pub struct AscAdapter {
    /// `compiler.strict` (`-strict`, default true): undefined calls become
    /// `Call to a possibly undefined method …` errors.
    pub strict: bool,
    /// Mirror of `compiler.omit-trace-statements` (reference default on).
    pub omit_trace_statements: bool,
    /// Mirror of `compiler.debug` (reference mxmlc default off).
    pub debug: bool,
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

    /// Set `CONFIG::name` define values for the parse passes.
    #[must_use]
    pub fn with_defines(mut self, defines: Vec<(String, String)>) -> Self {
        self.defines = defines;
        self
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
        let catalog = crate::resolve::SymbolCatalog::new(&*symbols);
        for dep in asc_dependency_qnames(&program, &source.name, Some(&catalog)) {
            unit.add_dependency(dep);
        }
        // `[ResourceBundle("…")]` / `[Mixin]` metadata feed the PreLink
        // resource-bundle and mixin lists (mirrors `SyntaxTreeEvaluator`
        // populating `resourceBundleHistory` / `mixins`). The AST drops
        // metadata, so the source text is scraped directly.
        if let Ok(text) = source.load_text() {
            for name in crate::generated::scrape_resource_bundles(&text) {
                unit.add_resource_bundle(name);
            }
            for name in crate::generated::scrape_mixins(&text) {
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
            unit.add_dependency(dep.qname);
        }
        let mut resolver = asc_frontend::semantics::Resolver::new();
        resolver.set_strict(self.strict);
        resolver.add_source(&source.name, &program);
        // Per-use refresh with the full table (SWC seeds + every unit's
        // definitions via `resolveInheritance`): staged siblings resolve
        // here even though analysis stays per-unit.
        let catalog = crate::resolve::SymbolCatalog::new(&*symbols);
        for dep in resolver.referenced_definitions(Some(&catalog)) {
            if !crate::resolve::is_wildcard_spec(&dep.qname) {
                unit.add_dependency(dep.qname);
            }
        }
        // The error check sees the same world as dependency collection:
        // SWC-seeded (and sibling) definitions resolve here, mirroring
        // `resolveImportStatements` running against the SWC context — plus
        // the member tables for SWC-defined bases, mirroring the
        // reference's ABC-backed inheritance checks.
        let tables = crate::resolve::AbcMemberTables::new(&*symbols, &self.abc);
        let resolution = resolver.finish_with_catalog(Some(&catalog), Some(&tables));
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

    fn generate(&self, source: &Source, unit: &mut CompilationUnit) -> Result<(), CompileError> {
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
        finish_generate(source, unit, &program, &text)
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

/// Drop bare `trace(...)` expression statements (reference
/// `NodeFactory.callExpression` with `omitTrace`: a bare-`trace` call —
/// member expression with null base and a `GetExpression(Identifier
/// "trace")` selector — becomes an empty statement). Only statement
/// position is rewritten; a `trace(...)` nested inside another expression
/// keeps its call (no fabricated case covers that corner).
fn strip_trace_statements(program: &mut asc_frontend::ast::Program) {
    use asc_frontend::ast::{Expr, ExprKind, PackageItem, Stmt};
    fn is_bare_trace(expr: &Expr) -> bool {
        matches!(
            &expr.kind,
            ExprKind::Call { callee, .. }
                if matches!(callee.as_ref().kind, ExprKind::Ident(ref name) if name == "trace")
        )
    }
    fn strip_block(stmts: &mut [Stmt]) {
        // The reference replaces the call with an empty statement, so the
        // statement count is preserved (`;` keeps its slot).
        for stmt in stmts.iter_mut() {
            strip_stmt(stmt);
            if let Stmt::Expr(expr) = stmt
                && is_bare_trace(expr)
            {
                *stmt = Stmt::Empty;
            }
        }
    }
    fn strip_stmt(stmt: &mut Stmt) {
        match stmt {
            Stmt::Block(stmts) => strip_block(stmts),
            Stmt::Function(function) => {
                if let Some(body) = function.body.as_mut() {
                    strip_block(body);
                }
            }
            Stmt::Class(class) => {
                for member in &mut class.members {
                    strip_stmt(member);
                }
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                strip_stmt(then_branch);
                if let Some(other) = else_branch {
                    strip_stmt(other);
                }
            }
            Stmt::While { body, .. }
            | Stmt::With { body, .. }
            | Stmt::Labeled { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::ForIn { body, .. } => {
                strip_stmt(body);
            }
            Stmt::Switch { cases, .. } => {
                for case in cases {
                    strip_block(&mut case.body);
                }
            }
            Stmt::Try {
                body,
                catches,
                finally,
            } => {
                strip_stmt(body);
                for catch in catches {
                    strip_stmt(&mut catch.body);
                }
                if let Some(last) = finally {
                    strip_stmt(last);
                }
            }
            Stmt::Expr(_)
            | Stmt::Empty
            | Stmt::Var(_)
            | Stmt::Return(_)
            | Stmt::Break { .. }
            | Stmt::Continue { .. }
            | Stmt::Throw(_)
            | Stmt::Import(_)
            | Stmt::Include(_)
            | Stmt::Interface(_)
            | Stmt::UseNamespace { .. }
            | Stmt::SuperCall(_)
            | Stmt::DefaultXmlNamespace(_)
            | Stmt::NamespaceDef { .. }
            | Stmt::UsePragma(_)
            | Stmt::BinaryDef(_)
            | Stmt::Error(_) => {}
        }
    }
    for package in &mut program.packages {
        for item in &mut package.items {
            if let PackageItem::Stmt(stmt) = item {
                strip_stmt(stmt);
            }
        }
    }
    strip_block(&mut program.statements);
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
