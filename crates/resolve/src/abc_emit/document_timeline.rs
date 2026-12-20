//! Document-timeline class generation (`<pkg>_fla.MainTimeline`):
//! qualified twin of [`super::timeline::emit_timeline_class`] —
//! see that module for the shared frame-script plumbing.

use ash_asc_parser::ast as A;

use super::EmitOptions;
use super::timeline::{
    FrameBodies, FrameScript, collect_imports, constructor, dummy_span, frame_statements,
    parse_frame,
};
use ash_asc_parser::ast::StmtKind;

/// One stage instance-name slot of a document timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceSlot<'a> {
    pub name: &'a str,
    /// Dotted type qname as authored/mapped, e.g.
    /// `"flash.display.MovieClip"` (empty = untyped).
    pub type_qname: &'a str,
}

/// Emit the document timeline class `<document_package>.MainTimeline`
/// (document-variant twin of [`emit_timeline_class`]): qualified
/// class identity with `Protected("{document_package}:MainTimeline")`,
/// frame methods in `PackageInternal(document_package)`, top-level
/// `var` declarations as slot traits interleaved with function
/// traits in declaration order (initializers become assignments in
/// the owning frame body), and `instance_slots` as slot traits
/// before all script traits. The constructor registers
/// `addFrameScript` pairs in frame order.
pub fn emit_document_timeline_class(
    document_package: &str,
    frames: &[FrameScript<'_>],
    instance_slots: &[InstanceSlot<'_>],
    opts: &EmitOptions,
) -> Result<Vec<u8>, String> {
    let mut ordered: Vec<&FrameScript<'_>> = frames.iter().collect();
    ordered.sort_by_key(|frame| frame.frame_index);
    let imports = collect_imports(&ordered)?;
    let (members, frame_bodies) = collect_document_members(&ordered)?;
    let mut program = build_document_program(
        document_package,
        &imports,
        instance_slots,
        &members,
        &frame_bodies,
    );
    let effective = super::trace_omit::prepare_timeline_program(&mut program, opts);
    super::emit_program_abc_with_placeholders_opts(
        &program,
        std::collections::HashSet::new(),
        &effective,
        Some("MainTimeline"),
        &std::sync::Arc::default(),
    )
}

/// Document-variant member collection: top-level functions and
/// `var` slot declarations interleaved in declaration order (frame
/// order, then source order); `var` initializers become assignment
/// statements in the owning frame body at the same position.
fn collect_document_members(
    frames: &[&FrameScript<'_>],
) -> Result<(Vec<A::Stmt>, FrameBodies), String> {
    let span = dummy_span();
    let mut members: Vec<A::Stmt> = Vec::new();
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
                    members.push(A::Stmt::new(StmtKind::Function(func)));
                }
                A::StmtKind::Var(def) => {
                    for binding in &def.bindings {
                        members.push(A::Stmt::new(StmtKind::Var(A::VarDef {
                            id: ash_asc_parser::ast::UNNUMBERED_NODE,
                            attrs: A::Attrs::from_strs(&["public"]),
                            metadata: Vec::new(),
                            is_const: def.is_const,
                            bindings: vec![A::VarBinding {
                                id: ash_asc_parser::ast::UNNUMBERED_NODE,
                                name: binding.name,
                                span: binding.span,
                                ty: binding.ty.clone(),
                                init: None,
                            }],
                            span: def.span,
                        })));
                        if let Some(init) = &binding.init {
                            body.push(A::Stmt::new(StmtKind::Expr(A::Expr::new(
                                A::ExprKind::Assign {
                                    op: A::AssignOp::Eq,
                                    target: Box::new(A::Expr::new(
                                        A::ExprKind::Ident(binding.name),
                                        span,
                                    )),
                                    value: Box::new(init.clone()),
                                },
                                span,
                            ))));
                        }
                    }
                }
                _other => body.push(stmt.clone()),
            }
        }
        bodies.push((frame.frame_index, body));
    }
    Ok((members, bodies))
}

fn build_document_program(
    document_package: &str,
    imports: &[A::Import],
    instance_slots: &[InstanceSlot<'_>],
    members: &[A::Stmt],
    frame_bodies: &FrameBodies,
) -> A::Program {
    let span = dummy_span();
    let mut all_members: Vec<A::Stmt> = Vec::new();
    all_members.push(A::Stmt::new(StmtKind::Function(constructor(
        "MainTimeline",
        frame_bodies,
        span,
    ))));
    for slot in instance_slots {
        all_members.push(A::Stmt::new(StmtKind::Var(A::VarDef {
            id: ash_asc_parser::ast::UNNUMBERED_NODE,
            attrs: A::Attrs::from_strs(&["public"]),
            metadata: Vec::new(),
            is_const: false,
            bindings: vec![A::VarBinding {
                id: ash_asc_parser::ast::UNNUMBERED_NODE,
                name: ash_asc_parser::Symbol::intern(slot.name),
                span,
                ty: if slot.type_qname.is_empty() {
                    None
                } else {
                    Some(A::TypeRef::simple(slot.type_qname, span))
                },
                init: None,
            }],
            span,
        })));
    }
    all_members.extend(members.iter().cloned());
    for (index, body) in frame_bodies {
        all_members.push(A::Stmt::new(StmtKind::Function(A::FunctionDef {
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
        name: ash_asc_parser::Symbol::intern("MainTimeline"),
        name_span: None,
        base: Some(A::TypeRef::simple("flash.display.MovieClip", span)),
        interfaces: Vec::new(),
        members: all_members,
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
            name: Some(ash_asc_parser::Symbol::intern(document_package)),
            items,
            span,
        }],
        statements: Vec::new(),
        span,
    }
}
