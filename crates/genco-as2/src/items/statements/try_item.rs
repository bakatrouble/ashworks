//! `TryItem` language item.

use crate::items::ItemFormat;
use crate::{FormatOptions, Tokens};
use genco::fmt;

/// A try statement. Supply at least one catch or a finally block.
///
/// AS2 adaptation of the `genco-as3` item: the catch type is optional,
/// because FFDec emits untyped AS2 catches (`catch (e) { ... }`); a typed
/// catch (`catch (e: Error)`) is emitted when a type is supplied.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TryItem {
    pub body: Tokens,
    pub catches: Vec<OwnedCatch>,
    pub finally: Option<Tokens>,
}

/// An owned catch clause; name and optional type are trusted AS2 source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OwnedCatch {
    pub name: String,
    pub ty: Option<String>,
    pub body: Tokens,
}

impl ItemFormat for TryItem {
    fn format_item(
        &self,
        out: &mut fmt::Formatter<'_>,
        config: &FormatOptions,
        format: &(),
    ) -> fmt::Result {
        let append_block = |tokens: &mut Tokens, body: &Tokens| {
            if config.collapse_empty_blocks && body.is_empty() {
                if config.open_brace_new_line {
                    tokens.push();
                    tokens.append("{}");
                } else {
                    tokens.append(" {}");
                }
            } else {
                if config.open_brace_new_line {
                    tokens.push();
                    tokens.append("{");
                } else {
                    tokens.append(" {");
                }
                tokens.indent();
                tokens.append(body);
                tokens.unindent();
                tokens.append("}");
            }
        };

        let append_clause_separator = |tokens: &mut Tokens| {
            if config.insert_new_line_else {
                tokens.push();
            } else {
                tokens.append(" ");
            }
        };

        let mut tokens = Tokens::new();
        tokens.append("try");
        append_block(&mut tokens, &self.body);
        for catch in &self.catches {
            append_clause_separator(&mut tokens);
            tokens.append("catch");
            tokens.append(config.flow_space());
            tokens.append("(");
            tokens.append(catch.name.clone());
            if let Some(ty) = &catch.ty {
                tokens.append(config.type_colon());
                tokens.append(ty.clone());
            }
            tokens.append(")");
            append_block(&mut tokens, &catch.body);
        }
        if let Some(body) = &self.finally {
            append_clause_separator(&mut tokens);
            tokens.append("finally");
            append_block(&mut tokens, body);
        }
        tokens.format(out, config, format)
    }
}

/// One catch clause; the parameter name is trusted AS2 source and `ty` is
/// `None` for the untyped AS2 form `catch (e)`.
pub struct Catch<'a> {
    pub name: &'a str,
    pub ty: Option<&'a str>,
    pub body: &'a Tokens,
}

impl TryItem {
    /// Construct a try statement. Supply at least one catch or a finally block.
    #[must_use]
    pub fn new(body: &Tokens, catches: &[Catch<'_>], finally: Option<&Tokens>) -> Self {
        TryItem {
            body: body.clone(),
            catches: catches
                .iter()
                .map(|catch| crate::OwnedCatch {
                    name: catch.name.to_owned(),
                    ty: catch.ty.map(str::to_owned),
                    body: catch.body.clone(),
                })
                .collect(),
            finally: finally.cloned(),
        }
    }

    /// Construct the item and wrap it in a token stream.
    #[must_use]
    pub fn tokens(body: &Tokens, catches: &[Catch<'_>], finally: Option<&Tokens>) -> Tokens {
        let mut result = Tokens::new();
        result.append(Self::new(body, catches, finally));
        result
    }
}
