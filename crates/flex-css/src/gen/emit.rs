//! Line-mapped emitter (`embedText` parity) shared by the four templates.

use super::ir::{EmbedIr, SelectorNodeIr};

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
    /// Total `[Embed]` entries in the source sheet(s) the emitted
    /// subset was filtered from (`0` = unknown, size the bucket
    /// simulation by the subset itself).
    pub embed_total: usize,
}

impl Default for CodegenOptions {
    fn default() -> Self {
        Self {
            advanced: true,
            allow_duplicate_default_style_declarations: false,
            module_name: "GeneratedStyleModule".to_string(),
            embed_total: 0,
        }
    }
}

pub(crate) struct Emitter {
    buf: String,
    gen_line: u32,
    mappings: Vec<LineMapping>,
}

impl Emitter {
    pub(crate) fn new() -> Self {
        Self {
            buf: String::new(),
            gen_line: 0,
            mappings: Vec::new(),
        }
    }

    pub(crate) fn line(&mut self, text: &str) {
        self.buf.push_str(text);
        self.buf.push('\n');
        self.gen_line += 1;
    }

    pub(crate) fn blank(&mut self) {
        self.line("");
    }

    /// `embedText` port: record a permanent line mapping, then emit.
    pub(crate) fn embed(&mut self, text: &str, css_line: u32) {
        if css_line > 0 {
            self.mappings.push(LineMapping {
                css_line,
                gen_line: self.gen_line + 1,
                compile_only: false,
            });
        }
        self.line(text);
    }

    pub(crate) fn finish(self) -> EmitOutput {
        EmitOutput {
            code: self.buf,
            mappings: self.mappings,
        }
    }
}

/// Render `[Embed(k='v', …)]` + backing var (the `$atEmbed` loop shared by
/// `StyleDef.vm`, `StyleModule.vm` and `FontFaceRules.vm`).
pub(crate) fn emit_at_embeds(em: &mut Emitter, embeds: &[EmbedIr]) {
    for embed in embeds {
        let attrs = embed
            .attrs
            .iter()
            .map(|(key, value)| format!("{key}='{value}'"))
            .collect::<Vec<_>>()
            .join(", ");
        em.line(&format!("    [Embed({attrs})]"));
        em.line(&format!(
            "    private static var {}:{};",
            embed.prop_name,
            embed.ty()
        ));
    }
}

/// The recursive `selectorAncestor` / `styleSelectorAncestor` macro:
/// outermost ancestor first, each node linked to the previous `selector`.
pub(crate) fn emit_selector_ancestor(em: &mut Emitter, chain: &[SelectorNodeIr]) {
    for node in chain {
        if node.conditions.is_empty() {
            em.line("        conditions = null;");
        } else {
            em.line("        conditions = [];");
            for (kind, value) in &node.conditions {
                em.line(&format!(
                    "        condition = new CSSCondition(\"{kind}\", \"{value}\");"
                ));
                em.line("        conditions.push(condition);");
            }
        }
        em.line(&format!(
            "        selector = new CSSSelector(\"{}\", conditions, selector);",
            node.value
        ));
    }
}
