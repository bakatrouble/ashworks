//! Genco-as3 rendering for generated signature/leaf surfaces
//! (follow-ups 2/4; fallback removal): items and
//! `genco::quote!` templates render one logical line (or one
//! supporting-function definition) and callers push the rendered
//! lines through the shared `Emitter` (line counting and mappings
//! unchanged). The manual `format!` fallbacks are deleted: render
//! failure yields an empty string, which the suite surfaces loudly
//! (`compiler-core/codegen/genco_render` precedent).
//!
//! Enumerated delta vs the pre-genco manual shapes: type-colon
//! spacing (`name: Ty` / `(): Ret` becomes `name: Ty` / `(): Ret`,
//! the genco author's spaced-after-colon default) on item-rendered
//! declarations. Line structure is preserved: brace on its own line
//! (`open_brace_new_line`), tab indentation where the templates
//! carry it, one rendered line per manual line.

use genco::quote;
use genco::tokens::quoted as quoted_lit;

use super::SupportDef;

/// Genco-as3 token stream type for generated MXML units.
pub(crate) type Tokens = genco_lang_as3::Tokens;

/// Options for signature rendering: tab indentation and
/// brace-on-own-line match the manual/ClassDef.vm line shape;
/// everything else takes genco-as3 defaults (inert for these
/// items beyond the type-colon spacing noted above).
fn options() -> genco_lang_as3::FormatOptions {
    genco_lang_as3::FormatOptions {
        insert_spaces: false,
        open_brace_new_line: true,
        // Royale/Flex reference style keeps `else` on its
        // own line (blessed goldens).
        insert_new_line_else: true,
        ..genco_lang_as3::FormatOptions::default()
    }
}

/// Render a whole token stream (the `Emitter` buffer):
/// lines are raw-newline terminated inside the stream, so the
/// output ends with a newline when any line was pushed.
/// Formatting failure yields an empty string.
pub(crate) fn render_output(tokens: &Tokens) -> String {
    options().format(tokens).unwrap_or_default()
}

/// Render tokens to text (no trailing newline added beyond what
/// the tokens carry). Formatting failure yields an empty string.
pub(crate) fn render_line(tokens: &Tokens) -> String {
    let rendered = options().format(tokens).unwrap_or_default();
    rendered.trim_end_matches('\n').to_string()
}

/// A double-quoted AS3 string literal token (genco AS3 escaping).
pub(crate) fn quoted(value: &str) -> Tokens {
    quote!($(quoted_lit(value)))
}

/// Raw source fragment token (already-rendered carrier text such as
/// value fragments and user script lines): emitted verbatim.
pub(crate) fn raw(text: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(text.to_string());
    tokens
}

/// `result[{idx}] = new {callee}(this,` head line tokens (the
/// call stays open across continuation lines, so it cannot be a
/// balanced quote template; built from raw token appends).
pub(crate) fn binding_head(indent: &str, callee: &str, idx: usize) -> Tokens {
    let mut tokens = raw("result[");
    tokens.append(idx.to_string());
    tokens.append("] = new ");
    tokens.append(callee);
    tokens.append("(this,");
    indented(indent, tokens)
}

/// Join token fragments with a separator token between items.
pub(crate) fn join_tokens(parts: &[Tokens], sep: &str) -> Tokens {
    let mut tokens = Tokens::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            tokens.append(sep.to_string());
        }
        tokens.append(part.clone());
    }
    tokens
}

/// `[a, b, c]` array-literal tokens from fragments.
pub(crate) fn array_tokens(parts: &[Tokens]) -> Tokens {
    let mut tokens = raw("[");
    tokens.append(join_tokens(parts, ", "));
    tokens.append("]");
    tokens
}

/// Opening-brace line token (composed token append, the
/// compiler-core `braced()` precedent; a lone `{` cannot be a
/// `quote!` template).
pub(crate) fn open_brace(indent: &str) -> Tokens {
    indented(indent, raw("{"))
}

/// Closing-brace line token (see [`open_brace`]).
pub(crate) fn close_brace(indent: &str) -> Tokens {
    indented(indent, raw("}"))
}

/// Punctuation-only line token (`},`, `};`, `)`, `];`, …) at the
/// given manual indent (see [`open_brace`]).
pub(crate) fn punct_line(indent: &str, text: &str) -> Tokens {
    indented(indent, raw(text))
}

/// Doc-comment block tokens: the exact literal lines joined by
/// line pushes (byte-identical to the manual `/** … **/` line
/// streams; multi-line item counted by the Emitter's rendered
/// line counting).
pub(crate) fn doc_block(lines: &[&str]) -> Tokens {
    let mut tokens = Tokens::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            tokens.push();
        }
        tokens.append(line.to_string());
    }
    tokens
}

/// `item` prefixed with its manual leading indentation (quote
/// templates carry none; rendering runs at indent level zero).
pub(crate) fn indented(indent: &str, item: Tokens) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(indent.to_string());
    tokens.append(item);
    tokens
}

/// Render one supporting-function definition (`private function
/// {name}(): {ret}` + braced raw body lines). Empty on failure.
pub(super) fn support_def_lines(def: &SupportDef) -> Vec<String> {
    let mut body = Tokens::new();
    for line in &def.body {
        body.push();
        body.append(line.clone());
    }
    let tokens =
        genco_lang_as3::FunctionItem::tokens("private", &def.name, &[], Some(&def.ret), &body);
    let rendered = options().format(&tokens).unwrap_or_default();
    rendered.lines().map(str::to_string).collect()
}

/// Variable declaration tokens (`{modifiers} var {name}[: {ty}]
/// [= {init}];` — genco colon spacing). `init` is a raw
/// expression fragment.
pub(super) fn var_tokens(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<&str>,
) -> Tokens {
    let init_tokens = init.map(|text| {
        let mut tokens = Tokens::new();
        tokens.append(text.to_string());
        tokens
    });
    genco_lang_as3::VariableItem::tokens(modifiers, false, name, ty, init_tokens.as_ref())
}

/// Variable declaration tokens with a token-built initializer
/// (instead of a raw fragment string).
#[expect(
    clippy::needless_pass_by_value,
    reason = "call sites build owned initializer tokens; the item borrows them"
)]
pub(super) fn var_tokens_expr(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<Tokens>,
) -> Tokens {
    genco_lang_as3::VariableItem::tokens(modifiers, false, name, ty, init.as_ref())
}

/// Options for bodyless signature lines: no terminating
/// semicolon (the manual emission owns line structure; the
/// following brace/body lines are separate Emitter lines).
fn signature_options() -> genco_lang_as3::FormatOptions {
    genco_lang_as3::FormatOptions {
        semicolons: genco_lang_as3::Semicolons::Remove,
        ..options()
    }
}

/// Bodyless signature tokens (`{modifiers} function {name}({params})
/// [: {ret}]`, no semicolon — see [`signature_options`]).
pub(super) fn signature_tokens(
    modifiers: &str,
    name: &str,
    params: &[(&str, Option<&str>)],
    ret: Option<&str>,
) -> Tokens {
    let owned: Vec<genco_lang_as3::Parameter<'_>> = params
        .iter()
        .map(|(n, ty)| genco_lang_as3::Parameter {
            name: n,
            ty: *ty,
            default: None,
        })
        .collect();
    genco_lang_as3::SignatureItem::tokens(modifiers, name, &owned, ret)
}

/// Render signature tokens with [`signature_options`] (no
/// terminating semicolon). Empty on failure.
pub(crate) fn render_signature_tokens(tokens: &Tokens) -> String {
    let rendered = signature_options().format(tokens).unwrap_or_default();
    rendered.trim_end_matches('\n').to_string()
}

/// Render an empty-body function on one line (`{modifiers}
/// function {name}() {}`). Empty on failure.
pub(super) fn empty_function_line(modifiers: &str, name: &str) -> String {
    render_empty_function(modifiers, name).unwrap_or_default()
}

fn render_empty_function(modifiers: &str, name: &str) -> Option<String> {
    let tokens = genco_lang_as3::FunctionItem::tokens(modifiers, name, &[], None, &Tokens::new());
    let collapsed = genco_lang_as3::FormatOptions {
        collapse_empty_blocks: true,
        open_brace_new_line: false,
        ..signature_options()
    };
    let rendered = collapsed.format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}
