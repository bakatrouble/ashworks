//! Genco-as3 token emitter (`embedText` parity) shared by the four
//! templates (FLEX-284 migration, FLEX-231 pattern): emitters build
//! [`Tokens`] and render once at [`Emitter::finish`]; the old
//! `String` buffer emitter is deleted.
//!
//! Line structure is preserved one-for-one (one `push` per logical
//! line, manual template indentation carried as token text), so
//! [`LineMapping`] generation lines stay exact. The genco formatter
//! collapses consecutive empty pushes, so a blank line is a
//! single-space token: it renders as a whitespace-only line (the
//! accepted formatting-only delta, recorded in
//! `docs/workflow/mxml-gencode.md`), keeping the line count.
//!
//! Dynamic lines are built with structured items (`ImportDirective`,
//! `VariableItem`) or `genco::quote!` templates interpolating
//! identifiers, numbers, pre-rendered value fragments
//! (`StylePropIr.value` carrier text) and [`quoted`] string
//! literals. Purely literal template lines and comments are raw
//! tokens ([`raw`]), per the FLEX-231 raw-fragment precedent.

use genco::quote;
use genco::tokens::quoted as quoted_lit;

use super::ir::{EmbedIr, SelectorNodeIr};

/// Token stream type for generated CSS units.
pub(crate) type Tokens = genco_as3::Tokens;

/// Formatting options: brace on its own line and no space after the
/// type colon reproduce the Velocity templates' broad shape
/// (`var x:String`, `init(fbs:IFlexModuleFactory):void`).
pub(crate) fn options() -> genco_as3::FormatOptions {
    genco_as3::FormatOptions {
        indent_package_contents: false,
        open_brace_new_line: true,
        insert_space_after_type_colon: false,
        ..genco_as3::FormatOptions::default()
    }
}

/// A double-quoted AS3 string literal token (genco AS3 escaping).
pub(crate) fn quoted(value: &str) -> Tokens {
    quote!($(quoted_lit(value)))
}

/// Raw source fragment token (literal template lines, comments,
/// pre-rendered carrier text): emitted verbatim as one token stream.
pub(crate) fn raw(text: &str) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(text.to_string());
    tokens
}

/// `item` prefixed with its manual template indentation (quote
/// templates carry no leading indent; the formatter runs at
/// indent level zero for these line streams).
pub(crate) fn ind(indent: &str, item: Tokens) -> Tokens {
    let mut tokens = Tokens::new();
    tokens.append(indent.to_string());
    tokens.append(item);
    tokens
}

/// Indented `// text` comment line token.
pub(crate) fn comment(indent: &str, text: &str) -> Tokens {
    let mut tokens = raw(indent);
    tokens.append("// ");
    tokens.append(text.to_string());
    tokens
}

/// One `embedText` line mapping (`VelocityUtil.mapLines` parity).
#[derive(Clone, Debug)]
pub struct LineMapping {
    pub css_line: u32,
    pub gen_line: u32,
    pub compile_only: bool,
}

/// Emitter output: generated ActionScript plus its line mappings.
#[derive(Clone, Debug, Default)]
pub struct EmitOutput {
    pub code: String,
    pub mappings: Vec<LineMapping>,
}

/// Generation options: `advanced` selects the Flex 4 vs Flex 3 path (mirrors
/// `StyleModule.advanced`, set from the compatibility version in
/// `CssCompiler`), `allow_duplicate_default_style_declarations` mirrors the
/// `mxmlConfiguration` flag, `module_name` is the generated class name.
#[derive(Clone, Debug)]
pub struct CodegenOptions {
    pub advanced: bool,
    pub allow_duplicate_default_style_declarations: bool,
    pub module_name: String,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        Self {
            advanced: true,
            module_name: "GeneratedStyleModule".to_string(),
            allow_duplicate_default_style_declarations: false,
        }
    }
}

pub(crate) struct Emitter {
    tokens: Tokens,
    gen_line: u32,
    mappings: Vec<LineMapping>,
}

impl Emitter {
    pub(crate) fn new() -> Self {
        Self {
            tokens: Tokens::new(),
            gen_line: 0,
            mappings: Vec::new(),
        }
    }

    /// Emit one logical line of tokens (starts a new rendered line).
    pub(crate) fn line(&mut self, item: Tokens) {
        self.tokens.push();
        self.tokens.append(item);
        self.gen_line += 1;
    }

    /// Emit one fixed literal template line (no interpolation).
    pub(crate) fn raw_line(&mut self, text: &str) {
        self.line(raw(text));
    }

    /// Blank line: a single-space token (see module docs).
    pub(crate) fn blank(&mut self) {
        self.line(raw(" "));
    }

    /// `embedText` port: record a permanent line mapping, then emit.
    pub(crate) fn embed(&mut self, item: Tokens, css_line: u32) {
        if css_line > 0 {
            self.mappings.push(LineMapping {
                css_line,
                gen_line: self.gen_line + 1,
                compile_only: false,
            });
        }
        self.line(item);
    }

    pub(crate) fn finish(self) -> EmitOutput {
        EmitOutput {
            code: options().format_file(&self.tokens).unwrap_or_default(),
            mappings: self.mappings,
        }
    }
}

/// Render `[Embed(k=v, …)]` + backing var (the `$atEmbed` loop shared by
/// `StyleDef.vm`, `StyleModule.vm` and `FontFaceRules.vm`). Attribute
/// values are double-quoted genco literals (the manual emitter
/// single-quoted them raw; quoting style only, values unchanged).
pub(crate) fn emit_at_embeds(em: &mut Emitter, embeds: &[EmbedIr]) {
    for embed in embeds {
        let mut meta = raw("[Embed(");
        for (index, (key, value)) in embed.attrs.iter().enumerate() {
            if index > 0 {
                meta.append(", ");
            }
            meta.append(quote!($key=$(quoted(value))));
        }
        meta.append(")]");
        em.line(ind("    ", meta));
        let var = genco_as3::VariableItem::tokens(
            "private static",
            false,
            &embed.prop_name,
            Some(embed.ty()),
            None,
        );
        em.line(ind("    ", var));
    }
}

/// The recursive `selectorAncestor` / `styleSelectorAncestor` macro:
/// outermost ancestor first, each node linked to the previous `selector`.
pub(crate) fn emit_selector_ancestor(em: &mut Emitter, chain: &[SelectorNodeIr]) {
    for node in chain {
        if node.conditions.is_empty() {
            em.raw_line("        conditions = null;");
        } else {
            em.raw_line("        conditions = [];");
            for (kind, value) in &node.conditions {
                em.line(ind(
                    "        ",
                    quote!(condition = new CSSCondition($(quoted(kind)), $(quoted(value)));),
                ));
                em.raw_line("        conditions.push(condition);");
            }
        }
        em.line(ind(
            "        ",
            quote!(selector = new CSSSelector($(quoted(&node.value)), conditions, selector);),
        ));
    }
}
