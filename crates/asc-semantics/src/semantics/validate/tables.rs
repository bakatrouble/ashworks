use ash_asc_parser::ast::{
    FunctionDef, InterfaceMember, PackageItem, Program, Stmt, StmtKind, TypeRef,
};
use ash_asc_parser::lexer::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vis {
    Private,
    Protected,
    Other,
}

pub(crate) fn vis_of(attrs: &ash_asc_parser::ast::Attrs) -> Vis {
    if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PRIVATE) {
        Vis::Private
    } else if attrs.has_modifier(ash_asc_parser::ast::Modifiers::PROTECTED) {
        Vis::Protected
    } else {
        Vis::Other
    }
}

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "attribute flags mirror ASC AttributeListNode: override, final, getter, setter and rest are independent"
)]
pub(crate) struct MethodSig {
    pub(crate) is_override: bool,
    pub(crate) is_final: bool,
    pub(crate) is_getter: bool,
    pub(crate) is_setter: bool,
    pub(crate) vis: Vis,
    pub(crate) required: u32,
    pub(crate) total: u32,
    pub(crate) has_rest: bool,
    pub(crate) params: Vec<String>,
    /// Printed return type (`*` when unannotated): slot-type compare
    /// in `matchSignatures` (`ConstantEvaluator.java:2930`).
    pub(crate) ret: String,
    /// Accessor-pair diagnostic span (`ConstantEvaluator.java:2709-2711`).
    pub(crate) pair_span: Span,
    pub(crate) span: Span,
}

#[derive(Debug, Clone)]
pub(crate) struct FieldInfo {
    pub(crate) vis: Vis,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ClassInfo {
    pub(crate) file: usize,
    pub(crate) name: String,
    pub(crate) package: String,
    pub(crate) base: Option<TypeRef>,
    pub(crate) interfaces: Vec<TypeRef>,
    pub(crate) methods: Vec<MethodSigRecord>,
    pub(crate) fields: Vec<FieldRecord>,
    pub(crate) span: Span,
    /// `final class` (a base class that is final is `Base class is final.`).
    pub(crate) is_final: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct MethodSigRecord {
    pub(crate) name: String,
    pub(crate) sig: MethodSig,
}

#[derive(Debug, Clone)]
pub(crate) struct FieldRecord {
    pub(crate) name: String,
    pub(crate) info: FieldInfo,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct IfaceInfo {
    pub(crate) name: String,
    pub(crate) package: String,
    pub(crate) bases: Vec<TypeRef>,
    pub(crate) methods: Vec<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct TopFunc {
    pub(crate) file: usize,
    pub(crate) package: String,
    pub(crate) sig: MethodSig,
}

/// Cross-file tables.
#[derive(Debug, Default)]
pub(crate) struct Tables {
    pub(crate) classes: Vec<ClassInfo>,
    pub(crate) interfaces: Vec<IfaceInfo>,
    pub(crate) top_funcs: Vec<(String, TopFunc)>,
}

pub(crate) fn printed_ty(ty: Option<&TypeRef>) -> String {
    ty.map_or_else(|| "*".to_string(), TypeRef::qualified)
}

pub(crate) fn sig_of(f: &FunctionDef) -> MethodSig {
    let mut required = 0u32;
    let mut has_rest = false;
    for p in &f.sig.params {
        if p.rest {
            has_rest = true;
        } else if p.default.is_none() {
            required += 1;
        }
    }
    let total = u32::try_from(f.sig.params.len()).unwrap_or(u32::MAX);
    MethodSig {
        is_override: f
            .attrs
            .has_modifier(ash_asc_parser::ast::Modifiers::OVERRIDE),
        is_final: f.attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
        is_getter: f.is_getter,
        is_setter: f.is_setter,
        vis: vis_of(&f.attrs),
        required,
        total,
        has_rest,
        params: f
            .sig
            .params
            .iter()
            .map(|p| printed_ty(p.ty.as_ref()))
            .collect(),
        ret: printed_ty(f.sig.return_type.as_ref()),
        pair_span: if f.is_getter {
            f.sig
                .return_type
                .as_ref()
                .map_or_else(|| f.sig.no_return_span.unwrap_or(f.span), |t| t.span)
        } else if f.is_setter {
            f.sig
                .params
                .first()
                .and_then(|p| p.ty.as_ref())
                .map_or_else(|| f.sig.no_return_span.unwrap_or(f.span), |t| t.span)
        } else {
            f.name_span.unwrap_or(f.span)
        },
        span: f.name_span.unwrap_or(f.span),
    }
}

pub(crate) fn simple_name(qname: &str) -> &str {
    qname.rsplit(['.', ':', '/']).next().unwrap_or(qname)
}

/// `(package, simple)` of a printed type head: apply arguments
/// (`Vector.<int>`) drop off first; `::` outranks `.` as the
/// separator. Bare names yield `None` (caller-package binding).
pub(crate) fn qualified_parts(name: &str) -> (Option<String>, String) {
    let head = name.split(".<").next().unwrap_or(name);
    if let Some(at) = head.rfind("::") {
        return (Some(head[..at].to_string()), head[at + 2..].to_string());
    }
    match head.rfind('.') {
        Some(at) => (Some(head[..at].to_string()), head[at + 1..].to_string()),
        None => (None, head.to_string()),
    }
}

impl Tables {
    pub(crate) fn collect(&mut self, file: usize, program: &Program) {
        for pkg in &program.packages {
            let package = pkg.name.map_or_default(|n| n.to_string());
            for item in &pkg.items {
                if let PackageItem::Stmt(stmt) = item {
                    self.collect_stmt(file, &package, stmt);
                }
            }
        }
        for stmt in &program.statements {
            if let StmtKind::Function(f) = &stmt.kind
                && let Some(name) = &f.name
            {
                self.top_funcs.push((
                    name.to_string(),
                    TopFunc {
                        file,
                        package: String::new(),
                        sig: sig_of(f),
                    },
                ));
            }
        }
    }

    pub(crate) fn collect_stmt(&mut self, file: usize, package: &str, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Class(c) => {
                let mut info = ClassInfo {
                    file,
                    name: c.name.to_string(),
                    package: package.to_string(),
                    base: c.base.clone(),
                    interfaces: c.interfaces.clone(),
                    span: c.span,
                    is_final: c.attrs.has_modifier(ash_asc_parser::ast::Modifiers::FINAL),
                    ..Default::default()
                };
                for m in &c.members {
                    match &m.kind {
                        StmtKind::Function(f) => {
                            if let Some(name) = &f.name {
                                // Constructors carry the class name; they are
                                // not override targets.
                                if name != &c.name {
                                    info.methods.push(MethodSigRecord {
                                        name: name.to_string(),
                                        sig: sig_of(f),
                                    });
                                }
                            }
                        }
                        StmtKind::Var(v) => {
                            for b in &v.bindings {
                                info.fields.push(FieldRecord {
                                    name: b.name.to_string(),
                                    info: FieldInfo {
                                        vis: vis_of(&v.attrs),
                                    },
                                });
                            }
                        }
                        _ => {}
                    }
                }
                self.classes.push(info);
            }
            StmtKind::Interface(i) => {
                let mut methods = Vec::new();
                for m in &i.members {
                    if let InterfaceMember::Method { name: Some(n), .. } = m {
                        methods.push(n.to_string());
                    }
                }
                self.interfaces.push(IfaceInfo {
                    name: i.name.to_string(),
                    package: package.to_string(),
                    bases: i.bases.clone(),
                    methods,
                });
            }
            StmtKind::Function(f) => {
                if let Some(name) = &f.name {
                    self.top_funcs.push((
                        name.to_string(),
                        TopFunc {
                            file,
                            package: package.to_string(),
                            sig: sig_of(f),
                        },
                    ));
                }
            }
            _ => {}
        }
    }

    pub(crate) fn find_class(&self, package: &str, name: &str) -> Option<&ClassInfo> {
        // Qualified spellings (`obj.MenuButton`, `a.b::C`) bind by
        // their package part; bare names bind in the caller's
        // package. Same-simple-name classes in different packages
        // are distinct definitions (`MenuButton` extending
        // `obj.MenuButton` is not self-inheritance).
        let (wanted, simple) = qualified_parts(name);
        self.classes.iter().find(|c| {
            c.name == simple && wanted.as_deref().is_some_and(|pkg| c.package == pkg)
                || (wanted.is_none() && c.name == simple && c.package == package)
        })
    }

    pub(crate) fn find_iface(&self, package: &str, name: &str) -> Option<&IfaceInfo> {
        let simple = simple_name(name);
        self.interfaces.iter().find(|i| {
            i.name == simple && (i.package == package || name.contains('.') || name.contains(':'))
        })
    }

    /// Base chain for `class` (simple names), nearest first.
    #[expect(
        clippy::assigning_clones,
        reason = "the base chain reassigns `next` from table entries each step"
    )]
    pub(crate) fn ancestors(&self, class: &ClassInfo) -> Vec<&ClassInfo> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut next = class.base.clone();
        let mut steps = 0;
        while let Some(base) = next.clone() {
            steps += 1;
            if steps > 64 {
                break;
            }
            // Historical printed key: `simple_name` over the qualified
            // print form (apply forms key as `<args>`, as before).
            let simple = simple_name(&base.qualified()).to_string();
            if !seen.insert(simple.clone()) {
                break;
            }
            let Some(info) = self
                .classes
                .iter()
                .find(|c| c.name == simple && c.file == class.file)
                .or_else(|| self.classes.iter().find(|c| c.name == simple))
            else {
                break;
            };
            out.push(info);
            next = info.base.clone();
        }
        out
    }

    /// True when `class` equals or extends `target` (simple names).
    pub(crate) fn is_subclass(&self, class: &str, target: &str) -> bool {
        if simple_name(class) == simple_name(target) {
            return true;
        }
        let Some(info) = self.classes.iter().find(|c| c.name == simple_name(class)) else {
            return false;
        };
        self.ancestors(info)
            .iter()
            .any(|a| simple_name(&a.name) == simple_name(target))
    }

    pub(crate) fn iface_methods(&self, iface: &IfaceInfo) -> Vec<String> {
        let mut out = iface.methods.clone();
        let mut seen: std::collections::HashSet<String> = out.iter().cloned().collect();
        let mut stack = iface.bases.clone();
        let mut steps = 0;
        while let Some(base) = stack.pop() {
            steps += 1;
            if steps > 64 {
                break;
            }
            if let Some(info) = self.find_iface(&iface.package, &base.qualified()) {
                for m in &info.methods {
                    if seen.insert(m.clone()) {
                        out.push(m.clone());
                    }
                }
                stack.extend(info.bases.clone());
            }
        }
        out
    }
}
