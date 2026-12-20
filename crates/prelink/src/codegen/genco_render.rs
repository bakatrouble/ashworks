//! Shared genco-as3 rendering for the generated compilation units:
//! every loader/factory/FlexInit/styles/watcher/bundle
//! emitter builds [`Tokens`] and renders once through here.
//!
//! Options reproduce the reference templates' broad shape (brace on
//! its own line, unindented package contents, no space after the
//! type colon — `var x:String`, `init(fbs:IFlexModuleFactory)`);
//! remaining whitespace differences are formatting-only (user
//! decision 2026-12-18): token sequences are preserved exactly and
//! verified per slice against pre-migration snapshots.
//!
//! Leaf statements that have no exact-token structured item (member
//! and binary items group operands in parentheses, which would add
//! tokens) are built with `genco::quote!` templates interpolating
//! identifiers, numbers and [`quoted`] string literals; structured
//! items (package/class/function/variable/array/object/metadata/
//! import/if/for/try/return) are used wherever they render the
//! reference token sequence unchanged.

use genco::quote;
use genco::tokens::quoted as quoted_lit;
use genco_lang_as3::SequenceItem;

/// Token stream type for generated AS3 in this module tree.
pub type Tokens = genco_lang_as3::Tokens;

/// Formatting options for generated units (see module docs).
pub(crate) fn options() -> genco_lang_as3::FormatOptions {
    genco_lang_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_lang_as3::FormatOptions::default()
    }
}

/// Render a token stream as a complete generated source file.
/// Formatting failures yield an empty string (the parse/analyze
/// tests surface that loudly; static templates do not fail).
#[must_use]
pub fn render(tokens: &Tokens) -> String {
    options().format_file(tokens).unwrap_or_default()
}

/// A double-quoted AS3 string literal token (genco AS3 escaping:
/// `\"`, `\\`, `\n`/`\r`/`\t`/`\b`/`\f`, `\uXXXX` controls — the
/// value round-trips through the ASC lexer).
#[must_use]
pub fn quoted(value: &str) -> Tokens {
    quote!($(quoted_lit(value)))
}

/// Join items each starting on its own line (`SequenceItem`).
#[must_use]
pub fn seq(items: &[Tokens]) -> Tokens {
    SequenceItem::tokens(items)
}

/// A braced block body: `{`, indented items one per line, `}`.
/// Used for object literals the templates write multi-line.
#[must_use]
pub fn braced(items: &[Tokens]) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append("{");
    tokens.indent();
    for item in items {
        tokens.push();
        tokens.append(item);
    }
    tokens.push();
    tokens.unindent();
    tokens.append("}");
    tokens
}

/// Raw source fragment token (block comments, pre-generated carrier
/// text such as splash `@Embed` vars, already-rewritten expression
/// fragments): emitted verbatim as one token stream.
#[must_use]
pub fn raw(text: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(text.to_string());
    tokens
}

/// `/** … */` doc-comment token from bare comment lines (the
/// reference templates' literal `/**\n *  …\n */` shape; comments
/// carry no AS3 tokens).
pub(crate) fn doc_comment(lines: &[&str]) -> Tokens {
    let mut text = String::from("/**");
    for line_text in lines {
        text.push_str("\n     *  ");
        text.push_str(line_text);
    }
    text.push_str("\n     */");
    raw(&text)
}

/// Append `item` on its own line to `tokens`.
pub(crate) fn line(tokens: &mut Tokens, item: Tokens) {
    tokens.push();
    tokens.append(item);
}

/// Blank-line separated append (paragraph break between members).
pub(crate) fn blank_line(tokens: &mut Tokens, item: Tokens) {
    tokens.push();
    tokens.push();
    tokens.append(item);
}
