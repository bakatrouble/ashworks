//! Binding warning assembly: square-bracket accesses and per-segment
//! unwatchable chain steps (`DataBindingFirstPassEvaluator` parity),
//! rendered into `unit.diagnostics` by the caller.
//!
//! Java rule (`DataBindingFirstPassEvaluator.java:903-1045`): every
//! watcher segment whose owner property carries no change events
//! logs `UnableToDetectChanges` ("Data binding will not be able to
//! detect assignments to \"<name>\"") when the owner is strongly
//! typed (not `Object`/`*`), with exemptions for const members,
//! getter-only accessors (de-facto const), method-call segments
//! (`FunctionReturnWatcher`), and `[Bindable]`/`[ChangeEvent]`
//! metadata on the member or its owner class. The root segment of a
//! Script variable is watched against the document class, so a
//! non-`[Bindable]` Script `var` warns by its own name; component
//! `id` roots are direct references and never warn. `<fx:Binding>`
//! chains are analyzed before attribute bindings regardless of
//! document order (reference-verified); within one binding, segment
//! warnings precede the square-bracket warning.

use std::collections::HashMap;

use ash_asc_parser::ast::{PackageItem, Stmt, StmtKind};

use super::chain::{Chain, Segment, parse_chain, script_vars};
use super::scrape::Binding;
use super::text;
use ash_prelink::diag::DiagnosticBlock;
use ash_resolve::ReportedCode;

/// Binding warnings in reference order: `<fx:Binding>` chains first
/// (source, then destination when two-way), then attribute bindings
/// (segment warnings, then square-bracket warnings per binding).
pub(crate) fn binding_warnings(
    path: &str,
    lines: &[&str],
    text: &str,
    bindings: &[Binding],
    script_programs: &[ash_asc_parser::ast::Program],
    symbols: &ash_resolve::SymbolTable,
    show_binding_warnings: bool,
) -> Vec<DiagnosticBlock> {
    // `-compiler.show-binding-warnings=false` silences the whole
    // first pass's warning family (segment `UnableToDetectChanges`
    // at `DataBindingFirstPassEvaluator.java:1033` and the
    // square-bracket warning at `:543`, both gated on the flag
    // wired in at `ImplementationCompiler.java:111`).
    if !show_binding_warnings {
        return Vec::new();
    }
    let mut out = Vec::new();
    let warn = |out: &mut Vec<DiagnosticBlock>, line: u32, message: String| {
        out.push(
            DiagnosticBlock::generic(
                path,
                i32::try_from(line).unwrap_or(i32::MAX),
                true,
                &message,
                lines,
            )
            .with_code(ReportedCode::Binding),
        );
    };
    let mut xml_roots = text::scrape_xml_ids(text);
    for program in script_programs {
        collect_xml_vars(program, &mut xml_roots);
    }
    let (vars, imports) = script_vars(script_programs);
    let id_classes = text::id_classes(text);
    let cache = ash_resolve::resolve::AbcCache::new();
    let tables = ash_resolve::resolve::AbcMemberTables::new(symbols.snapshot_arc(), &cache);
    let ctx = ChainCtx {
        vars: &vars,
        imports: &imports,
        id_classes: &id_classes,
        tables: &tables,
        cache: &cache,
    };
    for fx in text::scrape_fx_bindings(text) {
        if let Some(chain) = parse_chain(&fx.source) {
            for name in ctx.segment_warnings(&chain) {
                warn(
                    &mut out,
                    fx.line,
                    format!("Data binding will not be able to detect assignments to \"{name}\"."),
                );
            }
            bracket_warnings(&mut out, &warn, fx.line, &fx.source, &xml_roots);
        }
        if fx.two_way
            && let Some(chain) = parse_chain(&fx.destination)
        {
            for name in ctx.segment_warnings(&chain) {
                warn(
                    &mut out,
                    fx.line,
                    format!("Data binding will not be able to detect assignments to \"{name}\"."),
                );
            }
        }
    }
    for binding in bindings {
        if let Some(chain) = parse_chain(&binding.expr) {
            for name in ctx.segment_warnings(&chain) {
                warn(
                    &mut out,
                    binding.line,
                    format!("Data binding will not be able to detect assignments to \"{name}\"."),
                );
            }
        }
        bracket_warnings(&mut out, &warn, binding.line, &binding.expr, &xml_roots);
    }
    out
}

/// One square-bracket warning per `[...]` access whose chain root is
/// not XML/XMLList-typed (`UnableToDetectSquareBracketChanges`,
/// `DataBindingFirstPassEvaluator.java:538-551`).
fn bracket_warnings(
    out: &mut Vec<DiagnosticBlock>,
    warn: &dyn Fn(&mut Vec<DiagnosticBlock>, u32, String),
    line: u32,
    expr: &str,
    xml_roots: &[String],
) {
    for root in text::bracket_roots(expr) {
        if !xml_roots.contains(&root) {
            warn(
                out,
                line,
                "Data binding will not be able to detect changes when using square \
                 bracket operator.  For Array, please use ArrayCollection.getItemAt() \
                 instead."
                    .to_string(),
            );
        }
    }
}

/// Chain-walk context: Script variables, imports, and component
/// `id` classes over the shared member tables.
struct ChainCtx<'a> {
    vars: &'a HashMap<String, super::chain::ScriptVar>,
    imports: &'a [String],
    id_classes: &'a HashMap<String, String>,
    tables: &'a ash_resolve::resolve::AbcMemberTables<'a>,
    cache: &'a ash_resolve::resolve::AbcCache,
}

impl ChainCtx<'_> {
    /// Static type of the chain root (Script `var` type wins over the
    /// component `id` class, mirroring the generated class where a
    /// Script declaration shadows the id slot).
    fn root_type(&self, chain: &Chain) -> Option<String> {
        super::chain::root_type_of(&chain.root, self.vars, self.imports, self.id_classes)
    }

    /// Unwatchable segment names in chain order (`findEvents`
    /// per-segment warning rule, see module doc).
    fn segment_warnings(&self, chain: &Chain) -> Vec<String> {
        let mut out = Vec::new();
        // XML-typed roots watch through XMLWatchers, which the
        // first pass never warns on (`DataBindingFirstPassEvaluator.java:82,543-548`).
        let xml_root = self
            .root_type(chain)
            .is_some_and(|t| t == "XML" || t == "XMLList");
        if let Some(var) = self.vars.get(&chain.root)
            && !var.bindable
            && !var.is_const
            && !xml_root
        {
            out.push(chain.root.clone());
        }
        let mut current = self.root_type(chain);
        for segment in &chain.segments {
            let Some(owner) = current.clone() else { break };
            if owner == "Object" || owner == "*" || owner == "XML" || owner == "XMLList" {
                break;
            }
            let Some(info) = ash_resolve::resolve::component_info(self.tables, self.cache, &owner)
            else {
                break;
            };
            match segment {
                Segment::Prop(name) => {
                    let Some(prop) = info.properties.get(name) else {
                        break;
                    };
                    if prop.writable
                        && !prop.is_const
                        && !prop.bindable
                        && !info.class_bindable
                        && prop.bindable_events.is_empty()
                    {
                        out.push(name.clone());
                    }
                    current = prop.type_name.clone().map(|t| t.replace(':', "."));
                }
                Segment::Call(name) => {
                    current = info
                        .method_return_types
                        .get(name)
                        .cloned()
                        .map(|t| t.replace(':', "."));
                }
            }
        }
        out
    }
}

/// Record names of `XML`/`XMLList`-typed script variables (their
/// bracket accesses are XML-context, warning-exempt).
fn collect_xml_vars(program: &ash_asc_parser::ast::Program, out: &mut Vec<String>) {
    for pkg in &program.packages {
        for item in &pkg.items {
            if let PackageItem::Stmt(stmt) = item {
                collect_xml_stmt(stmt, out);
            }
        }
    }
    for stmt in &program.statements {
        collect_xml_stmt(stmt, out);
    }
}

fn collect_xml_stmt(stmt: &Stmt, out: &mut Vec<String>) {
    match &stmt.kind {
        StmtKind::Var(var) => {
            for binding in &var.bindings {
                let xml_typed = binding
                    .ty
                    .as_ref()
                    .is_some_and(|ty| ty.head_is("XML") || ty.head_is("XMLList"));
                if xml_typed && !out.iter().any(|n| n == binding.name) {
                    out.push(binding.name.to_string());
                }
            }
        }
        StmtKind::Class(class) => {
            for member in &class.members {
                collect_xml_stmt(member, out);
            }
        }
        _ => {}
    }
}
