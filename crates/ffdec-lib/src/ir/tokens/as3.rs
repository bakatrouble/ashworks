// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS3 dialect hooks (mirror of `as2.rs`): script-level AS3
//! declarations are IR statements printed here with the
//! genco-as3 declaration items (converted from the ABC
//! structures by `decl_tokens`).

use std::rc::Rc;

use genco::quote;
use genco_as3::{
    As3, Tokens,
    helpers::{
        ClassItem, FunctionItem, FunctionKind, ImportDirectiveItem, IncludeItem, InterfaceItem,
        MetadataItem, OwnedParameter, PackageItem, SignatureItem, UseNamespaceItem, UsePragmaItem,
    },
};

use super::super::{As3Metadata, As3MethodBody, As3MethodKind, ExprRef, Stmt};
use super::printer::Printer;

impl Printer<'_, As3> {
    /// AS3 has no dialect-only expression kinds.
    #[expect(clippy::unused_self, reason = "dialect hook shared with as2.rs")]
    pub(super) fn dialect_expr(&self, _expr: &ExprRef) -> Tokens {
        Tokens::new()
    }

    /// Wraps `decl` in its metadata entries (outermost last
    /// in stored order, mirroring converter iteration).
    fn wrap_metadata(metadata: &[As3Metadata], decl: Tokens) -> Tokens {
        let mut out = decl;
        for entry in metadata.iter().rev() {
            let args: Vec<Tokens> = entry
                .args
                .iter()
                .map(|arg| {
                    let text: &str = arg;
                    quote!($text)
                })
                .collect();
            out = MetadataItem::tokens(&entry.name, &args, &out);
        }
        out
    }

    /// Raw lines before a declaration (embed/SWF metadata).
    fn prefix_lines(lines: &[Rc<str>], decl: Tokens) -> Tokens {
        if lines.is_empty() {
            return decl;
        }
        let mut out = Tokens::new();
        for line in lines {
            out.append(quote!($(&**line)));
            out.push();
        }
        out.append(decl);
        out
    }

    /// Body tokens of a converted method body under its own
    /// naming context (mirrors `PrintCtx::from_local_data`
    /// resolution: per-register clone of the used set).
    fn method_body(&self, body: &As3MethodBody) -> Tokens {
        if let Some(rendered) = &body.rendered {
            return (**rendered).clone();
        }
        let mut ctx = self.ctx.clone();
        let mut reg_names = std::collections::HashMap::with_capacity(body.reg_names.len());
        for (reg, name) in &body.reg_names {
            let mut used = body.used_deobfuscations.clone();
            let resolved = crate::flash::identifiers_deobfuscation::print::print_identifier(
                None,
                &mut used,
                true,
                name,
                &[],
            );
            reg_names.insert(*reg, resolved);
        }
        ctx.reg_names = reg_names;
        ctx.fully_qualified_names
            .clone_from(&body.fully_qualified_names);
        ctx.temp_declarations
            .extend(body.body.temp_declarations.iter().copied());
        Printer::<As3>::new(&ctx).commands(&body.body.stmts)
    }

    /// Method/getter/setter/function declaration tokens.
    #[expect(clippy::too_many_arguments, reason = "mirrors the As3Method IR fields")]
    fn as3_method(
        &self,
        modifiers: &str,
        name: &str,
        kind: As3MethodKind,
        parameters: &[super::super::As3Param],
        return_type: Option<&str>,
        body: Option<&As3MethodBody>,
        metadata: &[As3Metadata],
    ) -> Tokens {
        let parameters: Vec<OwnedParameter> = parameters
            .iter()
            .map(|param| OwnedParameter {
                name: param.name.to_string(),
                ty: param.ty.as_deref().map(str::to_owned),
                default: param.default.as_deref().map(str::to_owned),
            })
            .collect();
        let decl = match body {
            None => {
                let prefix = match kind {
                    As3MethodKind::Getter => "get ",
                    As3MethodKind::Setter => "set ",
                    As3MethodKind::Function => "",
                };
                let sig = SignatureItem {
                    modifiers: modifiers.to_string(),
                    name: format!("{prefix}{name}"),
                    parameters,
                    return_type: return_type.map(str::to_string),
                };
                let mut tokens = Tokens::new();
                tokens.append(sig);
                tokens
            }
            Some(body) => {
                let mut item =
                    FunctionItem::new(modifiers, name, &[], return_type, &self.method_body(body));
                item.parameters = parameters;
                item.kind = match kind {
                    As3MethodKind::Getter => FunctionKind::Getter,
                    As3MethodKind::Setter => FunctionKind::Setter,
                    As3MethodKind::Function => FunctionKind::Function,
                };
                let mut tokens = Tokens::new();
                tokens.append(item);
                tokens
            }
        };
        Self::wrap_metadata(metadata, decl)
    }

    /// AS3 script package with import directives.
    fn as3_package(
        &self,
        name: &str,
        imports: &[Rc<str>],
        use_names: &[Rc<str>],
        pragma: Option<&str>,
        body: &[Stmt],
    ) -> Tokens {
        let directives: Vec<ImportDirectiveItem> = imports
            .iter()
            .map(|n| ImportDirectiveItem::new(n))
            .collect();
        let mut body_tokens = Tokens::new();
        for use_name in use_names {
            body_tokens.append(UseNamespaceItem::new(use_name));
            body_tokens.push();
        }
        if let Some(pragma) = pragma {
            let items: Tokens = quote!($pragma);
            body_tokens.append(UsePragmaItem::new(&items));
            body_tokens.push();
        }
        body_tokens.append(self.commands(body));
        PackageItem::tokens_with_directives(name, &directives, &body_tokens)
    }

    /// AS3 interface declaration.
    fn as3_interface(
        &self,
        modifiers: &str,
        name: &str,
        supers: &[Rc<str>],
        members: &[Stmt],
        metadata: &[As3Metadata],
        prefix_lines: &[Rc<str>],
    ) -> Tokens {
        let supers: Vec<&str> = supers.iter().map(|s| &**s).collect();
        let decl = InterfaceItem::tokens(modifiers, name, &supers, &self.commands(members));
        let decl = Self::wrap_metadata(metadata, decl);
        Self::prefix_lines(prefix_lines, decl)
    }

    /// Trait slot/const declaration (finish/script-pack
    /// form): resolved against the context ABC.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the TraitSlotConst IR fields"
    )]
    fn trait_slot_const(
        &self,
        trait_: &abc::structured::Trait,
        value: Option<&ExprRef>,
        is_static: bool,
        script_index: i32,
        class_index: i32,
        initializer: i32,
        method_index: i32,
        fqn_snapshot: Option<&[crate::graph::dotted_chain::DottedChain]>,
    ) -> Tokens {
        let Some(abc) = &self.ctx.abc else {
            return Tokens::new();
        };
        let empty_index;
        let indexing = if let Some(index) = &self.ctx.abc_index {
            index.as_ref()
        } else {
            empty_index = crate::flash::abc::avm2::parser::script::abc_indexing::AbcIndexing::new();
            &empty_index
        };
        let fqn: &[crate::graph::dotted_chain::DottedChain] =
            fqn_snapshot.map_or(self.ctx.fully_qualified_names.as_slice(), |s| s);
        crate::flash::abc::types::traits::trait_convert::decl_tokens::items::slot_const_stmt_tokens(
            abc,
            indexing,
            trait_,
            value,
            is_static,
            class_index,
            script_index,
            initializer,
            method_index,
            self.ctx.swf_version,
            fqn,
        )
    }

    pub(super) fn dialect_stmt(&self, stmt: &Stmt) -> Tokens {
        match stmt {
            Stmt::As3Import(name) => {
                let mut tokens = Tokens::new();
                tokens.append(ImportDirectiveItem::new(name));
                tokens
            }
            Stmt::As3UseNamespace(name) => {
                let mut tokens = Tokens::new();
                tokens.append(UseNamespaceItem::new(name));
                tokens
            }
            Stmt::As3UsePragma(text) => {
                let items: Tokens = quote!($(&**text));
                let mut tokens = Tokens::new();
                tokens.append(UsePragmaItem::new(&items));
                tokens
            }
            Stmt::As3Include(path) => IncludeItem::tokens(path),
            Stmt::As3Package {
                name,
                imports,
                use_names,
                pragma,
                body,
            } => self.as3_package(name, imports, use_names, pragma.as_deref(), body),
            Stmt::As3Class {
                modifiers,
                name,
                extends,
                interfaces,
                members,
                metadata,
                prefix_lines,
            } => {
                let interfaces: Vec<&str> = interfaces.iter().map(|s| &**s).collect();
                let decl = ClassItem::tokens(
                    modifiers,
                    name,
                    extends.as_deref(),
                    &interfaces,
                    &self.commands(members),
                );
                let decl = Self::wrap_metadata(metadata, decl);
                Self::prefix_lines(prefix_lines, decl)
            }
            Stmt::As3Interface {
                modifiers,
                name,
                supers,
                members,
                metadata,
                prefix_lines,
            } => self.as3_interface(modifiers, name, supers, members, metadata, prefix_lines),
            Stmt::As3Method {
                modifiers,
                name,
                kind,
                parameters,
                return_type,
                body,
                metadata,
            } => self.as3_method(
                modifiers,
                name,
                *kind,
                parameters,
                return_type.as_deref(),
                body.as_deref(),
                metadata,
            ),
            Stmt::As3InlineBody(body) => self.method_body(body),
            Stmt::TraitSlotConst {
                trait_,
                value,
                is_static,
                script_index,
                class_index,
                initializer,
                method_index,
                fqn_snapshot,
                ..
            } => self.trait_slot_const(
                trait_,
                value.as_ref(),
                *is_static,
                *script_index,
                *class_index,
                *initializer,
                *method_index,
                fqn_snapshot.as_ref().map(|v| v.as_slice()),
            ),
            Stmt::Package { name, body } => {
                let body_tokens = self.commands(body);
                PackageItem::tokens(name, &[], &body_tokens)
            }
            _ => Tokens::new(),
        }
    }
}
