//! Validation-scope augmentation for `[HostComponent]` vars (see
//! `host_scope_program`).

use ash_asc_parser::ast::{MetaData, TypeRef, VarBinding, VarDef};

/// Validation-scope view of `program` with the parse2-injected
/// `hostComponent` vars declared (`HostComponentExtension.parse2`
/// injects `public var hostComponent:<HostType>` with `[Bindable]`
/// before flow analysis, `HostComponentExtension.java` via
/// `flex-as3`'s `host_component` pass; the injection itself
/// materializes later, in the `generate` rewrite, so generated
/// text carries only the `[HostComponent(…)]` metadata). Resolver
/// runs over the raw program therefore see `hostComponent` loads
/// as undefined unless the injected member is declared here.
/// Mirrors the pass exactly: exactly one positional metadata
/// value, skipped when the class already declares the name.
/// Borrowed unchanged when no class needs injection.
#[must_use]
pub fn host_scope_program(
    program: &ash_asc_parser::ast::Program,
) -> std::borrow::Cow<'_, ash_asc_parser::ast::Program> {
    use ash_asc_parser::ast::{PackageItem, Stmt, StmtKind};
    fn host_type(class: &ash_asc_parser::ast::ClassDef) -> Option<String> {
        let meta = class.metadata.iter().find(|m| m.id == "HostComponent")?;
        let [item] = meta.items.as_slice() else {
            return None;
        };
        (item.key.is_none() && !item.value.is_empty()).then(|| item.value.clone())
    }
    fn declares_host(class: &ash_asc_parser::ast::ClassDef) -> bool {
        class.members.iter().any(|m| match &m.kind {
            StmtKind::Var(var) => var.bindings.iter().any(|b| b.name == "hostComponent"),
            StmtKind::Function(func) => func.name.as_deref() == Some("hostComponent"),
            _ => false,
        })
    }
    fn needs(program: &ash_asc_parser::ast::Program) -> bool {
        let classes = program
            .packages
            .iter()
            .flat_map(|pkg| &pkg.items)
            .filter_map(|item| match item {
                PackageItem::Stmt(stmt) => match &stmt.as_ref().kind {
                    StmtKind::Class(class) => Some(class),
                    _ => None,
                },
                PackageItem::Import(_) => None,
            })
            .chain(
                program
                    .statements
                    .iter()
                    .filter_map(|stmt| match &stmt.kind {
                        StmtKind::Class(class) => Some(class),
                        _ => None,
                    }),
            );
        classes
            .into_iter()
            .any(|c| host_type(c).is_some() && !declares_host(c))
    }
    if !needs(program) {
        return std::borrow::Cow::Borrowed(program);
    }
    let mut owned = program.clone();
    let inject = |class: &mut ash_asc_parser::ast::ClassDef| {
        let Some(host_ty) = host_type(class) else {
            return;
        };
        if declares_host(class) {
            return;
        }
        class.members.push(Stmt::new(StmtKind::Var(VarDef {
            id: ash_asc_parser::ast::UNNUMBERED_NODE,
            attrs: ash_asc_parser::ast::Attrs::from_strs(&["public"]),
            metadata: vec![MetaData {
                id: ash_asc_parser::Symbol::intern("Bindable"),
                items: Vec::new(),
                span: class.span,
            }],
            is_const: false,
            bindings: vec![VarBinding {
                id: ash_asc_parser::ast::UNNUMBERED_NODE,
                name: ash_asc_parser::Symbol::intern("hostComponent"),
                span: class.span,
                ty: Some(TypeRef::simple(host_ty, class.span)),
                init: None,
            }],
            span: class.span,
        })));
    };
    for pkg in &mut owned.packages {
        for item in &mut pkg.items {
            if let PackageItem::Stmt(stmt) = item
                && let StmtKind::Class(class) = &mut stmt.as_mut().kind
            {
                inject(class);
            }
        }
    }
    for stmt in &mut owned.statements {
        if let StmtKind::Class(class) = &mut stmt.kind {
            inject(class);
        }
    }
    std::borrow::Cow::Owned(owned)
}
