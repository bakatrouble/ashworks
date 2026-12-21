//! Declarations: document assembly, classes and interfaces,
//! functions, variables, parameters, member attributes.

use std::collections::HashMap;

use ash_as2::ast::{
    ClassMember, ClassMemberAttribute, Declaration, Document, Function, FunctionSignature,
    FunctionType, Import, NodeId,
};
use ash_as2::span::Spanned;
use ash_doc_ir::Doc;

use super::Printer;

impl Printer<'_> {
    pub(crate) fn document_doc(&self, document: &Document) -> Doc {
        let lines = self.stmt_lines(&document.statements);
        let doc = Doc::join(&Doc::hardline(), lines);
        if self.options.insert_final_new_line && !doc.is_empty() {
            Doc::concat([doc, Doc::hardline()])
        } else {
            doc
        }
    }

    pub(crate) fn class_doc(
        &self,
        intrinsic: bool,
        name: &Spanned<String>,
        extends: Option<&Spanned<String>>,
        implements: &[Spanned<String>],
        members: &[(
            Spanned<ClassMember>,
            HashMap<ClassMemberAttribute, ash_as2::span::Span>,
        )],
    ) -> Doc {
        let mut header = Doc::text(if intrinsic {
            format!("intrinsic class {}", name.value)
        } else {
            format!("class {}", name.value)
        });
        if let Some(extends) = extends {
            header = Doc::concat([header, Doc::text(format!(" extends {}", extends.value))]);
        }
        if !implements.is_empty() {
            header = Doc::concat([
                header,
                Doc::text(" implements "),
                Doc::join(
                    &Doc::text(self.options.comma_text()),
                    implements.iter().map(|ty| Doc::text(ty.value.clone())),
                ),
            ]);
        }
        self.braced(header, self.member_lines(members), true)
    }

    fn member_lines(
        &self,
        members: &[(
            Spanned<ClassMember>,
            HashMap<ClassMemberAttribute, ash_as2::span::Span>,
        )],
    ) -> Vec<Doc> {
        let mut lines: Vec<Doc> = Vec::new();
        let last = members.len().saturating_sub(1);
        for (index, (member, attrs)) in members.iter().enumerate() {
            let leading = self.leading_lines(&[member.id]);
            lines.extend(leading.lines);
            // Block prefixes sit after the attribute words: the
            // member span starts at `function`/`var`, so the gap
            // they were captured from ends there.
            let mut line = self.member_doc(member, attrs, &leading.inline_blocks);
            if index == last {
                for comment in self.trailing_comments(&[member.id]) {
                    line = Doc::concat([line, Doc::text(" "), Doc::text(comment)]);
                }
            }
            lines.push(line);
        }
        lines
    }

    fn member_doc(
        &self,
        member: &Spanned<ClassMember>,
        attrs: &HashMap<ClassMemberAttribute, ash_as2::span::Span>,
        inline_blocks: &[String],
    ) -> Doc {
        let prefix = Doc::concat([Self::attrs_prefix(attrs), Self::block_prefix(inline_blocks)]);
        match &member.value {
            ClassMember::Function(function) => {
                // A body-less member function (the parser's
                // intrinsic-stub extension) prints as a bare
                // signature; an empty body and a missing body are
                // the same AST (`body: []`), so braces appear
                // exactly when statements do.
                Doc::concat([
                    prefix,
                    self.function_doc(function, !function.body.is_empty()),
                ])
            }
            ClassMember::Variable(decl) => Doc::concat([
                prefix,
                Doc::text("var "),
                self.declaration_doc(decl, None),
                Doc::text(";"),
            ]),
        }
    }

    /// Member attribute words in canonical order: visibility,
    /// then `static`, then `intrinsic`.
    fn attrs_prefix(attrs: &HashMap<ClassMemberAttribute, ash_as2::span::Span>) -> Doc {
        let mut words = String::new();
        if attrs.contains_key(&ClassMemberAttribute::Public) {
            words.push_str("public ");
        }
        if attrs.contains_key(&ClassMemberAttribute::Private) {
            words.push_str("private ");
        }
        if attrs.contains_key(&ClassMemberAttribute::Static) {
            words.push_str("static ");
        }
        if attrs.contains_key(&ClassMemberAttribute::Intrinsic) {
            words.push_str("intrinsic ");
        }
        if words.is_empty() {
            Doc::empty()
        } else {
            Doc::text(words)
        }
    }

    pub(crate) fn interface_doc(
        &self,
        name: &Spanned<String>,
        extends: Option<&Spanned<String>>,
        body: &[Spanned<FunctionSignature>],
    ) -> Doc {
        let mut header = Doc::text(format!("interface {}", name.value));
        if let Some(extends) = extends {
            header = Doc::concat([header, Doc::text(format!(" extends {}", extends.value))]);
        }
        let mut lines: Vec<Doc> = Vec::new();
        let last = body.len().saturating_sub(1);
        for (index, signature) in body.iter().enumerate() {
            let leading = self.leading_lines(&[signature.id]);
            lines.extend(leading.lines);
            let mut line = Doc::concat([
                Self::block_prefix(&leading.inline_blocks),
                self.signature_doc(&signature.value),
                Doc::text(";"),
            ]);
            if index == last {
                for comment in self.trailing_comments(&[signature.id]) {
                    line = Doc::concat([line, Doc::text(" "), Doc::text(comment)]);
                }
            }
            lines.push(line);
        }
        self.braced(header, lines, true)
    }

    /// A function with a body block. `always_braced` is set in
    /// expression position (the expression grammar requires the
    /// block); class members pass whether the body is non-empty.
    pub(crate) fn function_doc(&self, function: &Function, always_braced: bool) -> Doc {
        let core = self.signature_doc(&function.signature);
        if always_braced {
            self.braced(core, self.stmt_lines(&function.body), true)
        } else {
            core
        }
    }

    /// `function [get|set] [name](params)[: Type]` — the part
    /// before any body block.
    pub(crate) fn signature_doc(&self, signature: &FunctionSignature) -> Doc {
        let mut core = Doc::text("function");
        match signature.function_type {
            FunctionType::Getter => core = Doc::concat([core, Doc::text(" get")]),
            FunctionType::Setter => core = Doc::concat([core, Doc::text(" set")]),
            FunctionType::GetterSetter => core = Doc::concat([core, Doc::text(" get set")]),
            FunctionType::Regular => {}
        }
        if let Some(name) = &signature.name {
            core = Doc::concat([core, Doc::text(format!(" {}", name.value))]);
        } else if self.options.insert_space_anonymous_function_keyword
            && signature.function_type == FunctionType::Regular
        {
            core = Doc::concat([core, Doc::text(" ")]);
        }
        core = Doc::concat([
            core,
            self.paren_list(
                "(",
                ")",
                signature
                    .args
                    .iter()
                    .map(|arg| {
                        let mut doc = Doc::text(arg.name.clone());
                        if let Some(ty) = &arg.type_name {
                            doc = Doc::concat([
                                doc,
                                Doc::text(":"),
                                Doc::text(self.options.type_colon_space()),
                                Doc::text(ty.value.clone()),
                            ]);
                        }
                        doc
                    })
                    .collect(),
            ),
        ]);
        if let Some(return_type) = &signature.return_type {
            core = Doc::concat([
                core,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                Doc::text(return_type.value.clone()),
            ]);
        }
        core
    }

    /// `var ` plus the binding list (no terminator; the caller
    /// owns `;`). Bindings break per item like the AS3 grouped
    /// var list.
    pub(crate) fn var_doc(&self, decls: &[Spanned<Declaration>]) -> Doc {
        if decls.is_empty() {
            return Doc::text("var");
        }
        let bindings: Vec<Doc> = decls
            .iter()
            .map(|decl| self.declaration_doc(&decl.value, Some(decl.id)))
            .collect();
        let break_doc = if self.options.insert_space_comma_delimiter {
            Doc::line()
        } else {
            Doc::soft_line()
        };
        let separator = Doc::concat([Doc::text(","), Doc::indent(break_doc)]);
        Doc::concat([
            Doc::text("var "),
            Doc::group(Doc::fill(separator, bindings)),
        ])
    }

    /// `name[: Type][ = value]` for one declaration.
    pub(crate) fn declaration_doc(&self, decl: &Declaration, id: Option<NodeId>) -> Doc {
        let mut doc = match id {
            Some(id) => Doc::concat([
                self.leading_inline(&[id]),
                Doc::text(decl.name.value.clone()),
            ]),
            None => Doc::text(decl.name.value.clone()),
        };
        if let Some(ty) = &decl.type_name {
            doc = Doc::concat([
                doc,
                Doc::text(":"),
                Doc::text(self.options.type_colon_space()),
                Doc::text(ty.value.clone()),
            ]);
        }
        if let Some(value) = &decl.value {
            doc = Doc::concat([doc, Doc::text(" = "), self.expr_doc(value)]);
        }
        doc
    }

    pub(crate) fn import_doc(import: &Import) -> Doc {
        let mut parts: Vec<&str> = import.path.iter().map(String::as_str).collect();
        if !import.name.is_empty() {
            parts.push(&import.name);
        }
        if parts.is_empty() {
            Doc::text("import")
        } else {
            Doc::text(format!("import {}", parts.join(".")))
        }
    }
}
