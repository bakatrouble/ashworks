//! Parser: interface productions.

use super::{PResult, Parser};
use crate::ast::{Attrs, InterfaceDef, InterfaceMember, MetaData, Stmt};
use crate::lexer::TokenKind;

impl Parser {
    pub(crate) fn parse_interface(
        &mut self,
        attrs: Attrs,
        metadata: Vec<MetaData>,
    ) -> PResult<Stmt> {
        let start = self.span();
        self.expect(&TokenKind::KwInterface)?;
        let name_span = self.span();
        let name = self.expect_ident()?;
        let mut bases = Vec::new();
        if self.eat(&TokenKind::KwExtends) {
            loop {
                bases.push(self.parse_type_expression(true)?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::LBrace)?;
        self.push_block(super::program::BlockKind::Interface);
        let mut members = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            // Instance-initializer block: the Java body is a general
            // `parseBlock`, so initializers are accepted, not just sigs.
            if matches!(self.peek_kind(), TokenKind::LBrace) {
                members.push(InterfaceMember::Init(self.parse_block_stmts()?));
                continue;
            }
            let (mut fattrs, fmetadata) = self.parse_attrs()?;
            self.parse_qualifier_attrs(&mut fattrs);
            if matches!(self.peek_kind(), TokenKind::KwFunction) {
                self.expect(&TokenKind::KwFunction)?;
                let (mname, mname_span, sig, accessor) = self.parse_function_head()?;
                // Keep accessor flags in attrs (mirrors FunctionDef fields);
                // the emitter keys getter/setter traits and debug off these.
                if accessor.0 {
                    fattrs.push("get".to_string());
                } else if accessor.1 {
                    fattrs.push("set".to_string());
                }
                members.push(InterfaceMember::Method {
                    attrs: fattrs,
                    metadata: fmetadata,
                    name: mname,
                    name_span: mname_span,
                    sig: Box::new(sig),
                });
                self.expect_terminator()?;
                continue;
            }
            // Java interface bodies are general `parseBlock` directives
            // (`Parser.java:3519`, `:4193`): non-signature starts (labels,
            // expression statements, definitions) route through the same
            // directive machinery class bodies use, kept as an Init member.
            // (`parse_stmt_or_decl` resets the directive string on entry;
            // mirror that here so attr errors name this member's token.)
            self.user_ns_directive = None;
            let stmt = self.parse_stmt_or_decl_with_attrs(fattrs, fmetadata)?;
            members.push(InterfaceMember::Init(vec![stmt]));
        }
        self.pop_block();
        self.expect(&TokenKind::RBrace)?;
        Ok(Stmt::Interface(InterfaceDef {
            attrs,
            metadata,
            name,
            name_span: Some(name_span),
            bases,
            members,
            span: start,
        }))
    }
}
