//! Parser: program productions.

use super::{PResult, ParseError, Parser};
use crate::ast::{
    Attrs, Import, MetaData, Package, PackageItem, PragmaArg, PragmaItem, Program, Stmt,
};
use crate::diag::AscCode;
use crate::lexer::{Span, TokenKind};

/// Enclosing-block kind for attribute validation (mirrors Java's
/// `block_kind_stack`; `parseBlock` pushes nothing, so a bare `{…}` keeps
/// the outer kind). `None` is the top level (`EMPTY_TOKEN`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockKind {
    Package,
    Class,
    Interface,
    Function,
}

impl Parser {
    // ---------- program ----------

    pub(crate) fn parse_program(&mut self) -> PResult<Program> {
        let start = self.span();
        let mut packages = Vec::new();
        let mut statements = Vec::new();
        // Leading metadata / pragmas tolerated at top level.
        while matches!(self.peek_kind(), TokenKind::KwPackage) {
            packages.push(self.parse_package()?);
        }
        while !matches!(self.peek_kind(), TokenKind::Eof) {
            // A stray `}` at top level is extra program text, not an empty
            // statement (Java `kError_Parser_ExtraCharsAfterEndOfProgram`);
            // reported only when no error was recorded yet.
            if matches!(self.peek_kind(), TokenKind::RBrace) {
                if self.errors.is_empty() {
                    return Err(
                        self.err("Syntax error: extra characters found after end of program.")
                    );
                }
                self.bump();
                continue;
            }
            // A `package` after any non-package top-level item is the
            // reference's `package is unexpected` syntax error (only
            // consecutive leading package blocks are accepted).
            if matches!(self.peek_kind(), TokenKind::KwPackage) {
                return Err(self.err("Syntax error: package is unexpected."));
            }
            let parsed = self.parse_stmt_or_decl();
            if let Some(stmt) = self.recover(parsed)? {
                statements.push(stmt);
            }
        }
        Ok(Program {
            packages,
            statements,
            span: start,
        })
    }

    pub(crate) fn parse_package(&mut self) -> PResult<Package> {
        let start = self.span();
        self.expect(&TokenKind::KwPackage)?;
        let name = if matches!(self.peek_kind(), TokenKind::LBrace) {
            None
        } else {
            Some(self.parse_dotted_name_allow_star()?.0)
        };
        self.expect(&TokenKind::LBrace)?;
        self.push_block(BlockKind::Package);
        let mut items = Vec::new();
        while !matches!(self.peek_kind(), TokenKind::RBrace | TokenKind::Eof) {
            if matches!(self.peek_kind(), TokenKind::KwImport) {
                let parsed = self.parse_import();
                if let Some(import) = self.recover(parsed)? {
                    items.push(PackageItem::Import(import));
                }
                continue;
            }
            let parsed = self.parse_stmt_or_decl();
            if let Some(stmt) = self.recover(parsed)? {
                items.push(PackageItem::Stmt(Box::new(stmt)));
            }
        }
        self.pop_block();
        self.expect(&TokenKind::RBrace)?;
        Ok(Package {
            name,
            items,
            span: start,
        })
    }

    pub(crate) fn parse_import(&mut self) -> PResult<Import> {
        let start = self.span();
        self.expect(&TokenKind::KwImport)?;
        let (path, last_dot) = self.parse_dotted_name_allow_star()?;
        self.expect_terminator()?;
        Ok(Import {
            path,
            span: start,
            last_dot,
        })
    }

    // ---------- attributes / metadata ----------

    pub(crate) fn push_block(&mut self, kind: BlockKind) {
        self.block_kinds.push(kind);
    }

    pub(crate) fn pop_block(&mut self) {
        self.block_kinds.pop();
    }

    /// Java `checkAttribute`: each attribute keyword is validated against
    /// the enclosing block at its own position. `Class`/`Interface` allow
    /// everything; elsewhere `private`/`protected`/`static` are rejected,
    /// `internal` needs package/top level, and `public` needs a package.
    pub(crate) fn check_attr(&mut self, name: &str, span: Span) -> PResult<()> {
        let top = self.block_kinds.last().copied();
        let allowed = matches!(top, Some(BlockKind::Class | BlockKind::Interface));
        let message = match name {
            _ if allowed => None,
            "private" => {
                Some("The private attribute may be used only on class property definitions.")
            }
            "protected" => {
                Some("The protected attribute can only be used on class property definitions.")
            }
            "static" => {
                Some("The static attribute may be used only on definitions inside a class.")
            }
            "internal" if !matches!(top, Some(BlockKind::Package) | None) => {
                Some("The internal attribute can only be used inside a package.")
            }
            "public" if !matches!(top, Some(BlockKind::Package)) => {
                Some("The public attribute can only be used inside a package.")
            }
            _ => None,
        };
        if let Some(message) = message {
            let error = super::ParseError {
                offset: span.offset,
                line: span.line,
                column: span.column,
                message: message.to_string(),
                code: AscCode::Uncoded,
            };
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
        }
        Ok(())
    }

    /// Attribute keywords + `[...]` metadata. Metadata is an array literal
    /// (mirrors `parseMetaData` → `parseArrayLiteral`, recovery included);
    /// evaluable shapes are kept in source order on the definition, invalid
    /// shapes dropped (the diagnostics passes report them).
    pub(crate) fn parse_attrs(&mut self) -> PResult<(Attrs, Vec<MetaData>)> {
        let mut attrs = Vec::new();
        let mut metadata = Vec::new();
        loop {
            match self.peek_kind() {
                TokenKind::KwPublic
                | TokenKind::KwPrivate
                | TokenKind::KwProtected
                | TokenKind::KwInternal
                | TokenKind::KwStatic
                | TokenKind::KwFinal
                | TokenKind::KwOverride
                | TokenKind::KwDynamic
                | TokenKind::KwNative => {
                    let t = self.bump();
                    let text = t.kind.keyword_text().unwrap_or("?").to_string();
                    self.check_attr(&text, t.span)?;
                    attrs.push(text);
                }
                // `Parser.java:2147-2148` routes MULT_TOKEN through
                // `parseAttributeExpression` (`:2309-2316`), so `*` is an
                // identifier temp with `isAttribute() == true`
                // (`IdentifierNode.java:89-92`). `parseAnnotatedDirectiveOrStatement`
                // then takes the attribute branch (`Parser.java:4324`).
                TokenKind::Star => {
                    self.bump();
                    attrs.push("*".to_string());
                }
                TokenKind::LBracket => {
                    let start = self.span();
                    let expr = self.parse_array(start)?;
                    if let Some(meta) = MetaData::from_array(&expr) {
                        metadata.push(meta);
                    }
                }
                _ => break,
            }
        }
        Ok((attrs, metadata))
    }

    /// User-namespace qualifiers: an identifier before a definition keyword
    /// (`ns var x`) or before another identifier (`ns.name x`) is an
    /// attribute. Mirrors `Parser.parseAnnotatedDirectiveOrStatement`
    /// (`Parser.java:4269-4375`): a lone identifier is `isAttribute()`, and
    /// `parseAttributeList()` (`:5005-5058`) swallows following identifiers.
    /// A line break before the next token is ASI (`lookaheadSemicolon(mode)`,
    /// `:4304`): the identifier is then a standalone expression statement.
    pub(crate) fn parse_qualifier_attrs(&mut self, attrs: &mut Attrs) {
        loop {
            let next_is_ident = matches!(self.peek2_kind(), TokenKind::Ident(_));
            // ASI: a newline before the following identifier ends this
            // statement instead of making it a user-namespace qualifier.
            let no_line_break = self
                .toks
                .get(self.pos + 1)
                .is_none_or(|t| !t.newline_before);
            let is_qual = matches!(self.peek_kind(), TokenKind::Ident(_))
                && (matches!(
                    self.peek2_kind(),
                    TokenKind::KwClass
                        | TokenKind::KwFunction
                        | TokenKind::KwVar
                        | TokenKind::KwConst
                        | TokenKind::KwNamespace
                        | TokenKind::KwInterface
                ) || (next_is_ident && no_line_break));
            if !is_qual {
                break;
            }
            // Java captures `directiveString` (the token right after the
            // first attribute) *before* `parseAttributeList()` consumes it;
            // that is the second identifier for a user-namespace qualifier.
            if attrs.is_empty() && next_is_ident && self.user_ns_directive.is_none() {
                self.user_ns_directive = Some(self.peek2_kind().reference_found());
            }
            let t = self.bump();
            if let TokenKind::Ident(s) = t.kind {
                attrs.push(s);
            }
        }
    }

    pub(crate) fn parse_stmt_or_decl(&mut self) -> PResult<Stmt> {
        // `ns::name <definition>` config directive attribute.
        if let Some(stmt) = self.parse_config_directive_stmt()? {
            return Ok(stmt);
        }
        self.user_ns_directive = None;
        let (mut attrs, metadata) = self.parse_attrs()?;
        // Java captures `directiveString` as the token right after the
        // first attribute (`Parser.java:4293`). When parse_attrs() already
        // consumed one (a keyword attribute), that token is the current
        // lookahead before qualifier parsing.
        if !attrs.is_empty() {
            self.user_ns_directive = Some(self.peek_kind().reference_found());
        }
        // `config namespace NAME` — `config` is a contextual attribute on the
        // same production (mirrors `parseNamespaceDefinition`'s
        // `first.hasAttribute("config")` check).
        if matches!(self.peek_kind(), TokenKind::Ident(s) if s == "config")
            && matches!(self.peek2_kind(), TokenKind::KwNamespace)
        {
            self.bump();
            self.bump();
            return self.parse_namespace_def(attrs, metadata, true);
        }
        self.parse_qualifier_attrs(&mut attrs);
        self.parse_stmt_or_decl_with_attrs(attrs, metadata)
    }

    pub(crate) fn parse_stmt_or_decl_with_attrs(
        &mut self,
        attrs: Attrs,
        metadata: Vec<MetaData>,
    ) -> PResult<Stmt> {
        match self.peek_kind() {
            TokenKind::KwClass => self.parse_class(attrs, metadata),
            TokenKind::KwInterface => self.parse_interface(attrs, metadata),
            TokenKind::KwFunction => self.parse_function_decl(attrs, metadata),
            TokenKind::KwVar | TokenKind::KwConst => {
                let stmt = self.parse_var(attrs, metadata)?;
                // Java VAR-case `matchSemicolon` (unconditional, never gated).
                self.expect_terminator()?;
                Ok(stmt)
            }
            TokenKind::KwNamespace => {
                self.bump();
                self.parse_namespace_def(attrs, metadata, false)
            }
            TokenKind::KwDefault => self.parse_default_xml_namespace(),
            TokenKind::KwImport => Ok(Stmt::Import(self.parse_import()?)),
            TokenKind::KwInclude => {
                self.bump();
                let path = self.include_path()?;
                self.expect_terminator()?;
                Ok(Stmt::Include(path))
            }
            _ => {
                if !attrs.is_empty() {
                    // Mirrors `kError_Parser_ExpectingAnnotatableDirectiveAfterAttributes`:
                    // "expected a definition keyword (such as function) after
                    // attribute %s, not %s". For a user-namespace attribute
                    // list (`x y = ...`), Java reports the *first* attribute
                    // and the `directiveString` captured before the list was
                    // consumed (`Parser.java:4342`, `:4370`).
                    let (attr, not) = match self.user_ns_directive.take() {
                        Some(directive) => (attrs.first().map_or("?", String::as_str), directive),
                        None => (
                            attrs.last().map_or("?", String::as_str),
                            self.peek_kind().reference_found(),
                        ),
                    };
                    let message = format!(
                        "Syntax error: expected a definition keyword (such as function) after attribute {attr}, not {not}."
                    );
                    if attr == "*" && matches!(self.peek_kind(), TokenKind::Ident(_)) {
                        // `Parser.java:4370` calls the attribute error with
                        // no explicit position; `:265` forwards pos = -1 and
                        // `:287-290` resolves it to `scanner.input.positionOfMark()`.
                        // `:4341` + `:5005-5058` consume the following
                        // identifier into the attribute list before the
                        // error, so the mark sits after that identifier.
                        let span = self
                            .toks
                            .get(self.pos + 1)
                            .map_or_else(|| self.span(), |t| t.span);
                        return Err(ParseError {
                            offset: span.offset,
                            line: span.line,
                            column: span.column,
                            message,
                            code: AscCode::ExpectDefinitionKeywordAfterAttributes,
                        });
                    }
                    return Err(
                        self.err_coded(message, AscCode::ExpectDefinitionKeywordAfterAttributes)
                    );
                }
                self.parse_stmt()
            }
        }
    }
    /// `default xml namespace = e;` (mirrors `parseDirective`'s
    /// `DEFAULT_TOKEN` arm; the spike accepts a full expression where Java
    /// takes a non-assignment one).
    pub(crate) fn parse_default_xml_namespace(&mut self) -> PResult<Stmt> {
        self.expect(&TokenKind::KwDefault)?;
        // Java (`Parser.java:4229-4238`): `match(IDENTIFIER)` inside
        // the branch test; the xml error fires only when the word is
        // not `xml` AND the next token is `namespace`. The namespace
        // and assign matches (and the value) cascade from there.
        let word = self.expect_ident()?;
        if word != "xml" && matches!(self.peek_kind(), TokenKind::KwNamespace) {
            let error = self.err("Syntax error: expecting xml before namespace.");
            if !self.recover {
                return Err(error);
            }
            self.errors.push(error);
        }
        self.expect(&TokenKind::KwNamespace)?;
        self.expect(&TokenKind::Assign)?;
        let ns = self.parse_expr()?;
        self.expect_terminator()?;
        Ok(Stmt::DefaultXmlNamespace(ns))
    }

    /// One pragma item: `id [bool|number|string|identifier]` (mirrors
    /// `parsePragmaItem`; a following `,`/`;`/newline/EOF means "no argument").
    pub(crate) fn parse_pragma_item(&mut self) -> PResult<PragmaItem> {
        let name = self.expect_ident()?;
        let arg = match self.peek_kind().clone() {
            TokenKind::KwTrue => {
                self.bump();
                Some(PragmaArg::Bool(true))
            }
            TokenKind::KwFalse => {
                self.bump();
                Some(PragmaArg::Bool(false))
            }
            TokenKind::Number(_) => match self.bump().kind {
                TokenKind::Number(s) => Some(PragmaArg::Number(s)),
                _ => unreachable!(),
            },
            TokenKind::Str(_) => match self.bump().kind {
                TokenKind::Str(s) => Some(PragmaArg::Str(s)),
                _ => unreachable!(),
            },
            TokenKind::Ident(_) => match self.bump().kind {
                TokenKind::Ident(s) => Some(PragmaArg::Ident(s)),
                _ => unreachable!(),
            },
            _ => None,
        };
        Ok(PragmaItem { name, arg })
    }
}
