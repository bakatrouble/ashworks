//! Declarations: program/package assembly, class/interface,
//! functions, variables, parameters, types, metadata, attrs.

use ash_asc_parser::ast::{
    Attrs, ClassDef, FunctionDef, FunctionSig, Import, InterfaceDef, InterfaceMember, MetaData,
    Package, PackageItem, Param, Program, TypeRef, VarBinding, VarDef,
};
use ash_doc_ir::Doc;

use super::Printer;
use super::text;

impl Printer<'_> {
    pub(crate) fn program_doc(&self, program: &Program) -> Doc {
        let mut lines: Vec<Doc> = Vec::new();
        lines.extend(self.leading_lines(&[program.id]));
        for package in &program.packages {
            lines.extend(self.leading_lines(&[package.id]));
            lines.push(self.package_doc(package));
        }
        lines.extend(self.stmt_lines(&program.statements));
        let doc = Doc::join(&Doc::hardline(), lines);
        if self.options.insert_final_new_line && !doc.is_empty() {
            Doc::concat([doc, Doc::hardline()])
        } else {
            doc
        }
    }

    fn package_doc(&self, package: &Package) -> Doc {
        let mut lines: Vec<Doc> = Vec::new();
        for item in &package.items {
            match item {
                PackageItem::Import(import) => {
                    lines.extend(self.leading_lines(&[import.id]));
                    let mut line = Self::import_doc(import);
                    line = Doc::concat([line, Doc::text(";")]);
                    for comment in self.trailing_comments(&[import.id]) {
                        line = Doc::concat([
                            line,
                            Doc::text(" "),
                            Doc::text(self.comment_text(&comment)),
                        ]);
                    }
                    lines.push(line);
                }
                PackageItem::Stmt(stmt) => {
                    lines.extend(self.stmt_lines(std::slice::from_ref(stmt)));
                }
            }
        }
        let mut header = Doc::text("package");
        if let Some(name) = package.name {
            header = Doc::concat([header, Doc::text(format!(" {name}"))]);
        }
        self.braced(header, lines, self.options.indent_package_contents)
    }

    pub(crate) fn import_doc(import: &Import) -> Doc {
        let path = match import.path {
            ash_asc_parser::ast::ImportPath::Named(_) => import.path.to_string(),
            ash_asc_parser::ast::ImportPath::Wildcard(package) => {
                if package.is_unnamed() {
                    "*".to_string()
                } else {
                    import.path.to_string()
                }
            }
        };
        Doc::concat([Doc::text("import "), Doc::text(path)])
    }

    pub(crate) fn class_doc(&self, def: &ClassDef) -> Doc {
        let mut header = Doc::concat([
            self.meta_prefix(&def.metadata),
            Self::attrs_prefix(&def.attrs),
            Doc::text(format!("class {}", def.name)),
        ]);
        if let Some(base) = &def.base {
            header = Doc::concat([header, Doc::text(" extends "), self.type_doc(base)]);
        }
        if !def.interfaces.is_empty() {
            header = Doc::concat([
                header,
                Doc::text(" implements "),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    def.interfaces.iter().map(|ty| self.type_doc(ty)),
                ),
            ]);
        }
        self.braced(header, self.stmt_lines(&def.members), true)
    }

    pub(crate) fn interface_doc(&self, def: &InterfaceDef) -> Doc {
        let mut header = Doc::concat([
            self.meta_prefix(&def.metadata),
            Self::attrs_prefix(&def.attrs),
            Doc::text(format!("interface {}", def.name)),
        ]);
        if !def.bases.is_empty() {
            header = Doc::concat([
                header,
                Doc::text(" extends "),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    def.bases.iter().map(|ty| self.type_doc(ty)),
                ),
            ]);
        }
        let mut lines: Vec<Doc> = Vec::new();
        for member in &def.members {
            match member {
                InterfaceMember::Method {
                    id,
                    attrs,
                    metadata,
                    name,
                    sig,
                    is_getter,
                    is_setter,
                    ..
                } => {
                    lines.extend(self.leading_lines(&[*id]));
                    let mut doc = Doc::concat([
                        self.meta_prefix(metadata),
                        Self::attrs_prefix(attrs),
                        Doc::text("function"),
                    ]);
                    if *is_getter {
                        doc = Doc::concat([doc, Doc::text(" get")]);
                    } else if *is_setter {
                        doc = Doc::concat([doc, Doc::text(" set")]);
                    }
                    if let Some(name) = name {
                        doc = Doc::concat([doc, Doc::text(format!(" {name}"))]);
                    }
                    doc = Doc::concat([doc, self.sig_tail_doc(sig)]);
                    lines.push(Doc::concat([doc, Doc::text(";")]));
                }
                InterfaceMember::Init(stmts) => {
                    lines.push(self.braced(Doc::empty(), self.stmt_lines(stmts), true));
                }
            }
        }
        self.braced(header, lines, true)
    }

    pub(crate) fn fn_doc(&self, def: &FunctionDef) -> Doc {
        let mut core = Doc::concat([
            self.meta_prefix(&def.metadata),
            Self::attrs_prefix(&def.attrs),
            Doc::text("function"),
        ]);
        if def.is_getter {
            core = Doc::concat([core, Doc::text(" get")]);
        } else if def.is_setter {
            core = Doc::concat([core, Doc::text(" set")]);
        }
        if let Some(name) = def.name {
            core = Doc::concat([core, Doc::text(format!(" {name}"))]);
        } else if self.options.insert_space_anonymous_function_keyword
            && !def.is_getter
            && !def.is_setter
        {
            core = Doc::concat([core, Doc::text(" ")]);
        }
        core = Doc::concat([core, self.sig_tail_doc(&def.sig)]);
        match &def.body {
            Some(body) => self.braced(core, self.stmt_lines(body), true),
            None => core,
        }
    }

    /// `(params)[: Type]` — the part after the function name.
    fn sig_tail_doc(&self, sig: &FunctionSig) -> Doc {
        let mut doc = self.paren_list(
            "(",
            ")",
            sig.params.iter().map(|p| self.param_doc(p)).collect(),
        );
        if let Some(ret) = &sig.return_type {
            doc = Doc::concat([
                doc,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                self.type_doc(ret),
            ]);
        }
        doc
    }

    pub(crate) fn param_doc(&self, param: &Param) -> Doc {
        let mut doc = Doc::concat([
            self.leading_inline(&[param.id]),
            Doc::text(if param.rest { "..." } else { "" }),
            Doc::text(param.name.as_str()),
        ]);
        if let Some(ty) = &param.ty {
            doc = Doc::concat([
                doc,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                self.type_doc(ty),
            ]);
        }
        if let Some(default) = &param.default {
            doc = Doc::concat([doc, Doc::text(" = "), self.expr_doc(default)]);
        }
        doc
    }

    pub(crate) fn var_doc(&self, def: &VarDef, grouped: bool) -> Doc {
        let keyword = if def.is_const { "const " } else { "var " };
        let bindings: Vec<Doc> = def
            .bindings
            .iter()
            .map(|binding| self.binding_doc(binding))
            .collect();
        let body = if grouped {
            // The indent rides on the separator breaks only, so a
            // function-literal initializer's body indents from the
            // statement level, not the continuation level.
            let break_doc = if self.options.insert_space_comma_delimiter {
                Doc::line()
            } else {
                Doc::soft_line()
            };
            let separator = Doc::concat([Doc::text(","), Doc::indent(break_doc)]);
            Doc::group(Doc::fill(separator, bindings))
        } else {
            Doc::join(&Doc::text(self.options.comma_text()), bindings)
        };
        Doc::concat([
            self.meta_prefix(&def.metadata),
            Self::attrs_prefix(&def.attrs),
            Doc::text(keyword),
            body,
        ])
    }

    fn binding_doc(&self, binding: &VarBinding) -> Doc {
        let mut doc = Doc::concat([
            self.leading_inline(&[binding.id]),
            Doc::text(binding.name.as_str()),
        ]);
        if let Some(ty) = &binding.ty {
            doc = Doc::concat([
                doc,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                self.type_doc(ty),
            ]);
        }
        if let Some(init) = &binding.init {
            doc = Doc::concat([doc, Doc::text(" = "), self.expr_doc(init)]);
        }
        doc
    }

    pub(crate) fn type_doc(&self, ty: &TypeRef) -> Doc {
        let mut text = match &ty.kind {
            ash_asc_parser::ast::TypeKind::Named(name) => name.to_string(),
            ash_asc_parser::ast::TypeKind::Apply { base, args } => {
                let inner: Vec<String> = args.iter().map(|arg| self.type_text(arg)).collect();
                format!(
                    "{}.<{}>",
                    self.type_text(base),
                    inner.join(self.options.comma_text())
                )
            }
            ash_asc_parser::ast::TypeKind::Any | ash_asc_parser::ast::TypeKind::Error => {
                "*".to_string()
            }
            ash_asc_parser::ast::TypeKind::Void => "void".to_string(),
            ash_asc_parser::ast::TypeKind::Raw(raw) => raw.clone(),
        };
        if ty.nullable {
            text.push('?');
        }
        Doc::text(text)
    }

    fn type_text(&self, ty: &TypeRef) -> String {
        match self.type_doc(ty) {
            Doc::Text(text) => text,
            other => other.render(&self.options.render_options()),
        }
    }

    pub(crate) fn attrs_prefix(attrs: &Attrs) -> Doc {
        let words = attrs.word_text();
        if words.is_empty() {
            Doc::empty()
        } else {
            Doc::text(format!("{words} "))
        }
    }

    pub(crate) fn meta_prefix(&self, metadata: &[MetaData]) -> Doc {
        if metadata.is_empty() {
            return Doc::empty();
        }
        let tags: Vec<Doc> = metadata
            .iter()
            .map(|meta| self.metadata_doc(meta))
            .collect();
        if self.options.insert_space_meta_attributes {
            Doc::concat([Doc::join(&Doc::hardline(), tags), Doc::hardline()])
        } else {
            Doc::concat([Doc::join(&Doc::text(" "), tags), Doc::text(" ")])
        }
    }

    fn metadata_doc(&self, meta: &MetaData) -> Doc {
        let mut out = format!("[{}", meta.id);
        if !meta.items.is_empty() {
            let items: Vec<String> = meta
                .items
                .iter()
                .map(|item| match &item.key {
                    Some(key) => format!("{}={}", key, text::meta_value(&item.value)),
                    None => text::meta_value(&item.value),
                })
                .collect();
            out.push('(');
            out.push_str(&items.join(self.options.comma_text()));
            out.push(')');
        }
        out.push(']');
        Doc::text(out)
    }

    /// `config namespace` / `namespace` definition (no terminator;
    /// the statement printer adds it).
    pub(crate) fn namespace_def_doc(
        &self,
        attrs: &Attrs,
        metadata: &[MetaData],
        name: ash_ids::Symbol,
        value: Option<&ash_asc_parser::ast::Expr>,
        is_config: bool,
    ) -> Doc {
        let mut doc = Doc::concat([
            self.meta_prefix(metadata),
            Self::attrs_prefix(attrs),
            Doc::text(if is_config {
                "config namespace "
            } else {
                "namespace "
            }),
            Doc::text(name.as_str()),
        ]);
        if let Some(value) = value {
            doc = Doc::concat([doc, Doc::text(" = "), self.expr_doc(value)]);
        }
        doc
    }
}
