// SPDX-License-Identifier: LGPL-3.0-or-later
//! Dialect abstraction over the genco item crates.
//!
//! The shared constructors are generic `quote!` templates
//! over the dialect (sub-token-trees interpolated, layout
//! from the template), so the IR printers are written once
//! and run on either dialect; the only dialect-split
//! pieces are the `catch` header shape and the dialect
//! extension hooks (`extension_expr` / `extension_stmt`).

use genco::lang::Lang;
use genco::quote;

use super::super::{ExprRef, Stmt};
use super::printer::Printer;

/// Tokens of the language `S`.
pub type Toks<S> = genco::Tokens<S>;

/// One `catch` clause for [`Syntax::try_`].
pub struct CatchClause<'a, S: Syntax> {
    /// Variable name.
    pub name: &'a str,
    /// Type (`None` when the dialect/clause has no type).
    pub ty: Option<&'a str>,
    /// Handler body.
    pub body: &'a Toks<S>,
}

/// Shared quote-template constructors over a dialect.
pub trait Syntax: Lang<Config: Default, Item: Clone> + Sized {
    /// `catch` header for a clause (dialect-split: AS3
    /// always prints `:Type`, AS2 only when present).
    #[must_use]
    fn catch_header(name: &str, ty: Option<&str>) -> Toks<Self>;

    /// Dialect-only expression kinds (AS2 store/var/class/...).
    #[must_use]
    fn extension_expr(printer: &Printer<'_, Self>, expr: &ExprRef) -> Toks<Self>;
    /// Dialect-only statement kinds (AS2 for-in/tellTarget/...).
    #[must_use]
    fn extension_stmt(printer: &Printer<'_, Self>, stmt: &Stmt) -> Toks<Self>;

    /// `[items]`.
    #[must_use]
    fn array(items: &[Toks<Self>]) -> Toks<Self> {
        quote!([$(for item in items join (, ) => $item)])
    }

    /// `callee(args)`.
    #[must_use]
    fn call(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self> {
        quote!($callee($(for arg in args join (, ) => $arg)))
    }

    /// Comma-separated items.
    #[must_use]
    fn comma(items: &[Toks<Self>]) -> Toks<Self> {
        quote!($(for item in items join (, ) => $item))
    }

    /// `cond ? then : else`.
    #[must_use]
    fn conditional(cond: &Toks<Self>, then_: &Toks<Self>, else_: &Toks<Self>) -> Toks<Self> {
        // Operands grouped, as the genco conditional item does.
        quote!(($cond) ? ($then_) : ($else_))
    }

    /// `(inner)`.
    #[must_use]
    fn group(inner: &Toks<Self>) -> Toks<Self> {
        quote!(($inner))
    }

    /// `base[index]`.
    #[must_use]
    fn index(base: &Toks<Self>, index: &Toks<Self>) -> Toks<Self> {
        // Base grouped, as the genco index item does.
        quote!(($base)[$index])
    }

    /// `base.name`.
    #[must_use]
    fn member(base: &Toks<Self>, name: &str) -> Toks<Self> {
        // Base grouped, as the genco member item does.
        quote!(($base).$name)
    }

    /// `new callee(args)`.
    #[must_use]
    fn new_expr(callee: &Toks<Self>, args: &[Toks<Self>]) -> Toks<Self> {
        quote!(new $callee($(for arg in args join (, ) => $arg)))
    }

    /// `{key: value, ...}` object literal.
    #[must_use]
    fn object(fields: &[(Toks<Self>, Toks<Self>)]) -> Toks<Self> {
        quote!({$(for (key, value) in fields join (, ) => $key: $value)})
    }

    /// `operand op`.
    #[must_use]
    fn postfix(operand: &Toks<Self>, op: &str) -> Toks<Self> {
        quote!($operand$op)
    }

    /// `op operand`.
    #[must_use]
    fn prefix(op: &str, operand: &Toks<Self>) -> Toks<Self> {
        // Operand grouped and word operators keep their
        // separator, as the genco prefix item does.
        if matches!(op, "++" | "--") {
            quote!($op$operand)
        } else if matches!(op, "typeof" | "delete" | "void") {
            quote!($op ($operand))
        } else {
            quote!($op($operand))
        }
    }

    /// `break` with optional label.
    #[must_use]
    fn break_(label: Option<&str>) -> Toks<Self> {
        let suffix: Option<Toks<Self>> = label.map(|label| quote!($[' ']$label));
        quote!(break$suffix;)
    }

    /// `// text` comment (`//` cannot sit in template
    /// text: it would comment out the rest of the line).
    #[must_use]
    fn comment(text: &str) -> Toks<Self> {
        quote!($(genco::tokens::static_literal("//")) $text)
    }

    /// `continue` with optional label.
    #[must_use]
    fn continue_(label: Option<&str>) -> Toks<Self> {
        let suffix: Option<Toks<Self>> = label.map(|label| quote!($[' ']$label));
        quote!(continue$suffix;)
    }

    /// `do { body } while (cond);`.
    #[must_use]
    fn do_while(body: &Toks<Self>, cond: &Toks<Self>) -> Toks<Self> {
        quote! {
            do {
                $body
            } while ($cond);
        }
    }

    /// Expression statement with semicolon.
    #[must_use]
    fn expr_stmt(expr: &Toks<Self>) -> Toks<Self> {
        quote!($expr;)
    }

    /// `for (binding in collection) { body }` (`each` adds
    /// the `each` keyword).
    #[must_use]
    fn for_in(
        binding: &Toks<Self>,
        collection: &Toks<Self>,
        each: bool,
        body: &Toks<Self>,
    ) -> Toks<Self> {
        if each {
            quote! {
                for each ($binding in $collection) {
                    $body
                }
            }
        } else {
            quote! {
                for ($binding in $collection) {
                    $body
                }
            }
        }
    }

    /// `for (init; cond; step) { body }`.
    #[must_use]
    fn for_(
        init: &Toks<Self>,
        cond: &Toks<Self>,
        step: &Toks<Self>,
        body: &Toks<Self>,
    ) -> Toks<Self> {
        quote! {
            for ($init; $cond; $step) {
                $body
            }
        }
    }

    /// `if (cond) { then } [else { else }]` (bodies are
    /// statement tokens, braced by the template).
    #[must_use]
    fn if_(cond: &Toks<Self>, then_: &Toks<Self>, else_: Option<&Toks<Self>>) -> Toks<Self> {
        let else_toks: Option<Toks<Self>> = else_.map(|else_block| {
            quote! {
                else {
                    $else_block
                }
            }
        });
        quote! {
            if ($cond) {
                $then_
            }
            $else_toks
        }
    }

    /// `label: item`.
    #[must_use]
    fn labeled(label: &str, item: &Toks<Self>) -> Toks<Self> {
        quote!($label: $item)
    }

    /// `return [value];`.
    #[must_use]
    fn return_(value: Option<&Toks<Self>>) -> Toks<Self> {
        let suffix: Option<Toks<Self>> = value.map(|value| quote!($[' ']$value));
        quote!(return$suffix;)
    }

    /// Statements separated by line pushes.
    #[must_use]
    fn sequence(items: &[Toks<Self>]) -> Toks<Self> {
        // Per-iteration break: loop iterations share one template row.
        quote!($(for item in items join ($['\r']) => $item))
    }

    /// Standalone block.
    #[must_use]
    fn block(body: &Toks<Self>) -> Toks<Self> {
        quote! {
            {
                $body
            }
        }
    }

    /// `switch (value) { case ... }`.
    #[must_use]
    fn switch(value: Toks<Self>, cases: Vec<(Option<Toks<Self>>, Toks<Self>)>) -> Toks<Self> {
        let case_toks: Vec<Toks<Self>> = cases
            .into_iter()
            .map(|(case_value, body)| {
                let label: Toks<Self> = if let Some(case_value) = &case_value {
                    quote!(case $case_value:)
                } else {
                    quote!(default:)
                };
                quote! {
                    $label
                        $body
                }
            })
            .collect();
        // Case separator break is dynamic: iterations share
        // one template row.
        quote! {
            switch ($value) {
                $(for case in &case_toks join ($['\r']) => $case)
            }
        }
    }

    /// `throw value;`.
    #[must_use]
    fn throw(value: &Toks<Self>) -> Toks<Self> {
        quote!(throw $value;)
    }

    /// `try { body } catch (...) { ... } [finally { ... }]`.
    #[must_use]
    fn try_(
        body: &Toks<Self>,
        catches: &[CatchClause<'_, Self>],
        finally: Option<&Toks<Self>>,
    ) -> Toks<Self> {
        let catch_toks: Vec<Toks<Self>> = catches
            .iter()
            .map(|catch| {
                let header = Self::catch_header(catch.name, catch.ty);
                let catch_body = catch.body;
                quote! {
                    $header {
                        $catch_body
                    }
                }
            })
            .collect();
        let finally_toks: Option<Toks<Self>> = finally.map(|finally_block| {
            quote! {
                finally {
                    $finally_block
                }
            }
        });
        quote! {
            try {
                $body
            }
            $(for catch in &catch_toks => $catch)
            $finally_toks
        }
    }

    /// `while (cond) { body }`.
    #[must_use]
    fn while_(cond: &Toks<Self>, body: &Toks<Self>) -> Toks<Self> {
        quote! {
            while ($cond) {
                $body
            }
        }
    }

    /// `with (target) { body }`.
    #[must_use]
    fn with(target: &Toks<Self>, body: &Toks<Self>) -> Toks<Self> {
        quote! {
            with ($target) {
                $body
            }
        }
    }
}

/// AS3 `catch (e:Type)`: the type is always printed.
fn catch_header_as3<S: Syntax>(name: &str, ty: Option<&str>) -> Toks<S> {
    let ty = ty.unwrap_or_default();
    quote!(catch ($name:$ty))
}

/// AS2 `catch (e)`: the type is optional.
fn catch_header_as2<S: Syntax>(name: &str, ty: Option<&str>) -> Toks<S> {
    if let Some(ty) = ty {
        quote!(catch ($name:$ty))
    } else {
        quote!(catch ($name))
    }
}

/// Implements the dialect-split hooks for one dialect.
macro_rules! impl_syntax {
    ($lang:ty, $header:ident) => {
        impl Syntax for $lang {
            fn catch_header(name: &str, ty: Option<&str>) -> Toks<Self> {
                $header(name, ty)
            }

            fn extension_expr(printer: &Printer<'_, Self>, expr: &ExprRef) -> Toks<Self> {
                printer.dialect_expr(expr)
            }

            fn extension_stmt(printer: &Printer<'_, Self>, stmt: &Stmt) -> Toks<Self> {
                printer.dialect_stmt(stmt)
            }
        }
    };
}

impl_syntax!(genco_lang_as2::As2, catch_header_as2);

/// AS3 has no dialect-only expression/statement kinds on the
/// token path any more (declarations lower to the asc AST);
/// the legacy AS3 body printer renders the shared forms.
impl Syntax for genco_lang_as3::As3 {
    fn catch_header(name: &str, ty: Option<&str>) -> Toks<Self> {
        catch_header_as3(name, ty)
    }

    fn extension_expr(_printer: &Printer<'_, Self>, _expr: &ExprRef) -> Toks<Self> {
        Toks::new()
    }

    fn extension_stmt(_printer: &Printer<'_, Self>, _stmt: &Stmt) -> Toks<Self> {
        Toks::new()
    }
}
