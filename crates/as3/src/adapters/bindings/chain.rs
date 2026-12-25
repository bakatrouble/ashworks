//! Binding chain parsing and static typing.
//!
//! The reference analyzes every binding expression in the generated
//! binding functions (`ImplementationCompiler.analyzeBindings` →
//! ASC over the generated AST), so a chain segment that does not
//! exist on the receiver's static type is an ASC error:
//! `Call to a possibly undefined method <name> through a reference
//! with static type <T>.` / `Access of possibly undefined property
//! <name> through a reference with static type <T>.`
//! (`ErrorConstants.java:274,317`; raised at
//! `ConstantEvaluator.java:556-564`, gated on non-dynamic receivers).
//! Roots resolve the way the generated class declares them: Script
//! `var` types first, then component `id` classes. Chains through
//! untyped (`*`/no declaration) or catalog-unknown receivers stay
//! silent, mirroring the ASC open-world rule for dynamic receivers.

use std::collections::HashMap;

use ash_asc_parser::ast::{PackageItem, Stmt, StmtKind};
use ash_asc_parser::diag::AscCode;

/// One declared Script variable: resolved type spelling, `[Bindable]`
/// presence, and const-ness (the `DataBindingFirstPassEvaluator`
/// root-segment inputs, `DataBindingFirstPassEvaluator.java:903-960`).
#[derive(Clone, Debug)]
pub(crate) struct ScriptVar {
    /// Declared type as written (`String`, `mx.formatters.DateFormatter`),
    /// `None` when untyped.
    pub ty: Option<String>,
    pub bindable: bool,
    pub is_const: bool,
}

/// One `.name` / `.name(...)` step after the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Segment {
    Prop(String),
    Call(String),
}

/// A parsed member chain `root(.name | .name(args))*`.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub root: String,
    pub segments: Vec<Segment>,
}

/// Collect Script variables and import paths from the parsed Script
/// bodies (class-body fragments: declarations sit at top level).
pub(crate) fn script_vars(
    programs: &[ash_asc_parser::ast::Program],
) -> (HashMap<String, ScriptVar>, Vec<String>) {
    let mut vars: HashMap<String, ScriptVar> = HashMap::new();
    let mut imports: Vec<String> = Vec::new();
    let visit =
        |stmt: &Stmt, vars: &mut HashMap<String, ScriptVar>, imports: &mut Vec<String>| match &stmt
            .kind
        {
            StmtKind::Var(var) => {
                let bindable = var.metadata.iter().any(|m| m.id == "Bindable");
                for binding in &var.bindings {
                    vars.entry(binding.name.to_string()).or_insert(ScriptVar {
                        ty: binding.ty.as_ref().map(ash_asc_parser::ast::TypeRef::head),
                        bindable,
                        is_const: var.is_const,
                    });
                }
            }
            StmtKind::Import(import) => imports.push(import.path.to_string()),
            _ => {}
        };
    for program in programs {
        for pkg in &program.packages {
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    visit(stmt, &mut vars, &mut imports);
                }
            }
        }
        for stmt in &program.statements {
            visit(stmt, &mut vars, &mut imports);
        }
    }
    (vars, imports)
}

/// Resolve a declared type spelling to a dotted qname through the
/// Script imports (`import mx.formatters.DateFormatter;` →
/// `mx.formatters.DateFormatter`; wildcard imports qualify too).
/// Dotted spellings pass through; bare top-level names (`String`)
/// stay bare for the catalog to answer.
pub(crate) fn resolve_type_name(base: &str, imports: &[String]) -> Option<String> {
    if base.is_empty() || base == "*" || base == "void" {
        return None;
    }
    if base.contains('.') {
        return Some(base.to_string());
    }
    for import in imports {
        if let Some(pkg) = import.strip_suffix(".*") {
            return Some(format!("{pkg}.{base}"));
        }
        if import.rsplit('.').next() == Some(base) {
            return Some(import.clone());
        }
    }
    Some(base.to_string())
}

/// Parse `expr` as a member chain. Returns `None` for anything that
/// is not a plain `root(.name)*` spine (operators, literals, calls
/// on the root, E4X axes): those stay with the resolver passes.
/// A `[...]` step ends the chain (element types are not tracked);
/// a call step records [`Segment::Call`] and typing continues with
/// the method's return type.
pub(crate) fn parse_chain(expr: &str) -> Option<Chain> {
    let expr = strip_e4x_at(expr.trim());
    let bytes = expr.as_bytes();
    let mut i = 0usize;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
    {
        i += 1;
    }
    if i == 0 || !is_ident_start(bytes[0]) {
        return None;
    }
    let root = expr[..i].to_string();
    if i >= bytes.len() {
        return Some(Chain {
            root,
            segments: Vec::new(),
        });
    }
    if bytes[i] == b'[' {
        // `arr[0]`: the bracket step ends the chain, but the root
        // segment still roots a watcher (`{arr[0]}` warns on `arr`).
        return Some(Chain {
            root,
            segments: Vec::new(),
        });
    }
    if bytes[i] != b'.' {
        return None;
    }
    let mut segments = Vec::new();
    let mut rest = &expr[i..];
    loop {
        // rest starts at '.'
        let after_dot = &rest[1..];
        if after_dot.starts_with('.') || after_dot.is_empty() {
            return None;
        }
        // Segment name runs to the next top-level '.', '(', or '['.
        let (name, consumed, kind) = scan_segment(after_dot)?;
        if name.is_empty() || !is_ident_start(name.as_bytes()[0]) {
            return None;
        }
        segments.push(match kind {
            SegKind::Prop => Segment::Prop(name),
            SegKind::Call => Segment::Call(name),
        });
        rest = consumed;
        if rt_is_bracket_end(rest) {
            break;
        }
        if rest.is_empty() {
            break;
        }
        if !rest.starts_with('.') {
            return None;
        }
    }
    Some(Chain { root, segments })
}

fn rt_is_bracket_end(rest: &str) -> bool {
    rest.starts_with('[')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SegKind {
    Prop,
    Call,
}

/// Scan one segment head in `text` (just after a `.`): returns the
/// name, the unconsumed remainder, and whether a call follows.
/// Call arguments are skipped as one balanced group; a bracket
/// step leaves the remainder starting at `[`.
fn scan_segment(text: &str) -> Option<(String, &str, SegKind)> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len()
        && (bytes[i].is_ascii_alphanumeric()
            || bytes[i] == b'_'
            || bytes[i] == b'$'
            || bytes[i] == b':')
    {
        i += 1;
    }
    let name = text[..i].to_string();
    let tail = &text[i..];
    if let Some(args) = tail.strip_prefix('(') {
        let close = match_group(args)?;
        return Some((name, close, SegKind::Call));
    }
    if tail.starts_with('[') {
        return Some((name, tail, SegKind::Prop));
    }
    Some((name, tail, SegKind::Prop))
}

/// Remainder after the `)` matching the `(` just consumed, or `None`
/// when unbalanced (string-aware).
fn match_group(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut depth = 1usize;
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let byte = bytes[i];
        if let Some(q) = quote {
            if byte == b'\\' {
                i += 1;
            } else if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = Some(byte);
        } else if byte == b'(' || byte == b'[' {
            depth += 1;
        } else if byte == b')' || byte == b']' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(&text[i + 1..]);
            }
        }
        i += 1;
    }
    None
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
}

/// Strip a leading E4X `@` marker the way `normalized_expr` does in
/// `mod.rs` (`{@a}` validates as `a`).
fn strip_e4x_at(expr: &str) -> &str {
    if let Some(rest) = expr.strip_prefix('@')
        && rest.as_bytes().first().is_some_and(|b| is_ident_start(*b))
    {
        rest
    } else {
        expr
    }
}

/// Static type of a chain root: Script `var` type wins over the
/// component `id` class (the generated class keeps the Script
/// declaration when a name collides).
pub(crate) fn root_type_of(
    root: &str,
    vars: &HashMap<String, ScriptVar>,
    imports: &[String],
    id_classes: &HashMap<String, String>,
) -> Option<String> {
    if let Some(var) = vars.get(root) {
        return var
            .ty
            .as_deref()
            .and_then(|ty| resolve_type_name(ty, imports));
    }
    id_classes.get(root).cloned()
}

/// Static-type display the way ASC prints a qname in the
/// through-a-reference diagnostics: `mx.formatters:DateFormatter`
/// for packaged types, the bare name for top-level types.
pub(crate) fn display_type(qname: &str) -> String {
    let dotted = qname.replace(':', ".");
    match dotted.rsplit_once('.') {
        Some((pkg, local)) => format!("{pkg}:{local}"),
        None => dotted,
    }
}

/// Whether the catalog view for `owner` is a dynamic class
/// (`ConstantEvaluator.java:556` gates the through-a-reference
/// errors on `!base.isDynamic()`; e.g. `mx.rpc.AbstractService`,
/// `AbstractService.as:90` `public dynamic class`). Declared
/// segments on a dynamic owner still type-walk (their declared
/// types type the next segment); only a *missing* segment on a
/// dynamic owner stays silent.
fn owner_is_dynamic(owner: &str, tables: &ash_resolve::resolve::AbcMemberTables<'_>) -> bool {
    use ash_asc_semantics::typed::ClassCatalog;
    tables.class_view(owner).is_some_and(|view| view.is_dynamic)
}

/// The first undefined chain segment's diagnostic message, if the
/// root's static type is known to the catalog and a step is missing
/// on it (Java ASC `FlowAnalyzer` over the generated binding code).
pub(crate) fn chain_typing_error(
    chain: &Chain,
    root_type: Option<&str>,
    tables: &ash_resolve::resolve::AbcMemberTables<'_>,
    cache: &ash_resolve::resolve::AbcCache,
) -> Option<(String, AscCode)> {
    let mut current: Option<String> = root_type.map(ToString::to_string);
    for segment in &chain.segments {
        let owner = current?;
        // Dynamic receivers never diagnose (`ConstantEvaluator.java:556`
        // gates the through-a-reference errors on `!base.isDynamic()`);
        // `Object`/`*` are dynamic by definition here, and `XML`/
        // `XMLList` are the dynamic E4X receiver types
        // (`DataBindingFirstPassEvaluator.java:82,543-548`).
        if owner == "Object" || owner == "*" || owner == "XML" || owner == "XMLList" {
            return None;
        }
        let info = ash_resolve::resolve::component_info(tables, cache, &owner)?;
        match segment {
            Segment::Prop(name) => {
                if let Some(prop) = info.properties.get(name) {
                    current = prop.type_name.clone().map(|t| t.replace(':', "."));
                } else if info.methods.contains(name) || owner_is_dynamic(&owner, tables) {
                    return None;
                } else {
                    return Some((
                        format!(
                            "Access of possibly undefined property {name} through a reference \
                             with static type {}.",
                            display_type(&owner)
                        ),
                        AscCode::StrictUndefinedProperty,
                    ));
                }
            }
            Segment::Call(name) => {
                if info.methods.contains(name) {
                    current = info
                        .method_return_types
                        .get(name)
                        .cloned()
                        .map(|t| t.replace(':', "."));
                } else if let Some(prop) = info.properties.get(name) {
                    current = prop.type_name.clone().map(|t| t.replace(':', "."));
                } else if owner_is_dynamic(&owner, tables) {
                    return None;
                } else {
                    return Some((
                        format!(
                            "Call to a possibly undefined method {name} through a reference \
                             with static type {}.",
                            display_type(&owner)
                        ),
                        AscCode::UndefinedMethod,
                    ));
                }
            }
        }
    }
    None
}
