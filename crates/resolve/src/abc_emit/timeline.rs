//! XFL timeline/sprite class generation: frame scripts publish as
//! traits on a `flash.display.MovieClip` subclass (one method per
//! top-level function declaration, one `frame<N>` method per scripted
//! frame, `addFrameScript` registration in the constructor), matching
//! the paired-SWF evidence pack (`timeline-class-evidence.md` §2).
//!
//! The generator is deliberately driver-free: callers hand it the
//! simple class name plus verbatim frame-script texts (frame order
//! decides trait order) and it emits one ABC image through the same
//! [`super`] EmitOptions wrapping as joint compilation. Wiring into
//! flex-media's Lowerer is a separate slice (the writer API lands
//! there); nothing here depends on the sprite conversion path.

use ash_asc_parser::ast as A;
use ash_asc_parser::lexer::Span;

use super::EmitOptions;
use ash_asc_parser::ast::StmtKind;

/// Per-frame statement bodies (imports/function declarations removed).
pub(super) type FrameBodies = Vec<(u32, Vec<A::Stmt>)>;

/// One timeline frame script (XFL `Actionscript` CDATA, verbatim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameScript<'a> {
    /// 0-based DOMFrame index (ABC frame method is `frame{index+1}`).
    pub frame_index: u32,
    /// Script source text.
    pub source: &'a str,
}

/// Emit the timeline class ABC for `class_name` (simple, unqualified
/// name; the class lands in the default package) from its frame
/// scripts in frame order. Scriptless frames are simply absent from
/// `frames`; an empty list yields the bare scriptless twin shape.
pub fn emit_timeline_class(
    class_name: &str,
    frames: &[FrameScript<'_>],
    opts: &EmitOptions,
) -> Result<Vec<u8>, String> {
    let mut ordered: Vec<&FrameScript<'_>> = frames.iter().collect();
    ordered.sort_by_key(|frame| frame.frame_index);
    let imports = collect_imports(&ordered)?;
    let (functions, frame_bodies) = collect_functions_and_bodies(&ordered)?;
    let mut program = build_program(class_name, &imports, &functions, &frame_bodies);
    let effective = super::trace_omit::prepare_timeline_program(&mut program, opts);
    super::emit_program_abc_with_placeholders_opts(
        &program,
        std::collections::HashSet::new(),
        &effective,
        Some(class_name),
        &std::sync::Arc::default(),
    )
}

pub(super) fn dummy_span() -> Span {
    Span {
        offset: 0,
        len: 0,
        line: 1,
        column: 1,
    }
}

/// Union of frame-script imports, first-seen order.
pub(super) fn collect_imports(frames: &[&FrameScript<'_>]) -> Result<Vec<A::Import>, String> {
    let mut imports: Vec<A::Import> = Vec::new();
    for frame in frames {
        let program = parse_frame(frame)?;
        for stmt in frame_statements(&program) {
            if let A::StmtKind::Import(import) = &stmt.kind
                && !imports.iter().any(|seen| seen.path == import.path)
            {
                imports.push(import.clone());
            }
        }
    }
    Ok(imports)
}

/// Top-level function declarations (frame order, then source order)
/// and per-frame statement bodies (imports/function decls removed).
fn collect_functions_and_bodies(
    frames: &[&FrameScript<'_>],
) -> Result<(Vec<A::FunctionDef>, FrameBodies), String> {
    let mut functions: Vec<A::FunctionDef> = Vec::new();
    let mut bodies: Vec<(u32, Vec<A::Stmt>)> = Vec::new();
    for frame in frames {
        let program = parse_frame(frame)?;
        let mut body: Vec<A::Stmt> = Vec::new();
        for stmt in frame_statements(&program) {
            match &stmt.kind {
                A::StmtKind::Import(_) => {}
                A::StmtKind::Function(func) if func.name.is_some() => {
                    let mut func = func.clone();
                    func.attrs.retain_words(|attr| {
                        !matches!(
                            attr.as_str(),
                            "static" | "private" | "protected" | "internal"
                        )
                    });
                    if !func.attrs.has_modifier(A::Modifiers::PUBLIC) {
                        func.attrs
                            .insert_word_first(ash_ids::Symbol::intern("public"));
                    }
                    functions.push(func);
                }
                _other => body.push(stmt.clone()),
            }
        }
        bodies.push((frame.frame_index, body));
    }
    Ok((functions, bodies))
}

pub(super) fn parse_frame(frame: &FrameScript<'_>) -> Result<A::Program, String> {
    ash_asc_parser::parser::parse(frame.source)
        .map_err(|err| format!("frame {} script parse failed: {err}", frame.frame_index + 1))
}

/// Top-level statements of one parsed frame script (script-style
/// programs carry them in `statements`; a `package {}`-wrapped script
/// contributes its package items in order).
pub(super) fn frame_statements(program: &A::Program) -> Vec<&A::Stmt> {
    let mut out: Vec<&A::Stmt> = Vec::new();
    for pkg in &program.packages {
        for item in &pkg.items {
            if let A::PackageItem::Stmt(stmt) = item {
                out.push(stmt);
            }
        }
    }
    out.extend(program.statements.iter());
    out
}

fn build_program(
    class_name: &str,
    imports: &[A::Import],
    functions: &[A::FunctionDef],
    frame_bodies: &FrameBodies,
) -> A::Program {
    let span = dummy_span();
    let mut members: Vec<A::Stmt> = Vec::new();
    members.push(A::Stmt::new(StmtKind::Function(constructor(
        class_name,
        frame_bodies,
        span,
    ))));
    members.extend(
        functions
            .iter()
            .cloned()
            .map(|f| A::Stmt::new(A::StmtKind::Function(f))),
    );
    for (index, body) in frame_bodies {
        members.push(A::Stmt::new(StmtKind::Function(A::FunctionDef {
            id: ash_asc_parser::ast::UNNUMBERED_NODE,
            attrs: A::Attrs::default(),
            metadata: Vec::new(),
            name: Some(ash_asc_parser::Symbol::intern(&format!(
                "frame{}",
                index + 1
            ))),
            name_span: None,
            sig: A::FunctionSig {
                params: Vec::new(),
                return_type: None,
                no_return_span: None,
            },
            body: Some(body.clone()),
            close_span: None,
            is_getter: false,
            is_setter: false,
            span,
        })));
    }
    let class = A::ClassDef {
        id: ash_asc_parser::ast::UNNUMBERED_NODE,
        attrs: A::Attrs::from_strs(&["public"]),
        metadata: Vec::new(),
        name: ash_asc_parser::Symbol::intern(class_name),
        name_span: None,
        base: Some(A::TypeRef::simple("flash.display.MovieClip", span)),
        interfaces: Vec::new(),
        members,
        span,
    };
    let mut items: Vec<A::PackageItem> = imports
        .iter()
        .cloned()
        .map(A::PackageItem::Import)
        .collect();
    items.push(A::PackageItem::Stmt(Box::new(A::Stmt::new(
        StmtKind::Class(class),
    ))));
    A::Program {
        id: A::UNNUMBERED_NODE,
        packages: vec![A::Package {
            id: A::UNNUMBERED_NODE,
            name: None,
            items,
            span,
        }],
        statements: Vec::new(),
        span,
    }
}

/// `public function <class>() { addFrameScript(0, frame1, 94, frame95); }`
/// (bare `ConstructSuper` when no frame is scripted).
pub(super) fn constructor(
    class_name: &str,
    frame_bodies: &FrameBodies,
    span: Span,
) -> A::FunctionDef {
    let body = if frame_bodies.is_empty() {
        None
    } else {
        let mut args: Vec<A::Expr> = Vec::with_capacity(frame_bodies.len() * 2);
        for (index, _) in frame_bodies {
            args.push(A::Expr::new(A::ExprKind::Number(index.to_string()), span));
            args.push(A::Expr::new(
                A::ExprKind::Ident(ash_asc_parser::Symbol::intern(&format!(
                    "frame{}",
                    index + 1
                ))),
                span,
            ));
        }
        Some(vec![A::Stmt::new(A::StmtKind::Expr(A::Expr::new(
            A::ExprKind::Call {
                callee: Box::new(A::Expr::new(
                    A::ExprKind::Ident(ash_asc_parser::Symbol::intern("addFrameScript")),
                    span,
                )),
                args,
            },
            span,
        )))])
    };
    A::FunctionDef {
        id: ash_asc_parser::ast::UNNUMBERED_NODE,
        attrs: A::Attrs::from_strs(&["public"]),
        metadata: Vec::new(),
        name: Some(ash_asc_parser::Symbol::intern(class_name)),
        name_span: None,
        sig: A::FunctionSig {
            params: Vec::new(),
            return_type: None,
            no_return_span: None,
        },
        body,
        close_span: None,
        is_getter: false,
        is_setter: false,
        span,
    }
}
