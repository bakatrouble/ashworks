//! Genco-as3 rendering for migrated signature surfaces
//! (FLEX-30 follow-up 2): supporting-function definitions and
//! member variable declarations. Bodies stay raw text lines;
//! only headers/signatures are item-rendered. Callers push the
//! rendered lines through the shared `Emitter` (line counting
//! and mappings unchanged) and fall back to the manual
//! `format!` lines when rendering returns `None`.
//!
//! Enumerated delta vs the manual shapes: type-colon spacing
//! (`name : Ty` / `() : Ret` becomes `name: Ty` / `(): Ret`,
//! the genco author's spaced-after-colon default). Line
//! structure is preserved: brace on its own line
//! (`open_brace_new_line`), tab indentation (matching the
//! manual `\t` body prefix), one rendered line per manual line.

use super::SupportDef;

/// Options for signature rendering: tab indentation and
/// brace-on-own-line match the manual/ClassDef.vm line shape;
/// everything else takes genco-as3 defaults (inert for these
/// items beyond the type-colon spacing noted above).
fn options() -> genco_as3::FormatOptions {
    genco_as3::FormatOptions {
        insert_spaces: false,
        open_brace_new_line: true,
        ..genco_as3::FormatOptions::default()
    }
}

/// Render one supporting-function definition (`private function
/// {name}() : {ret}` + braced raw body lines). `None` on render
/// failure (caller falls back to the manual lines).
pub(super) fn render_support_def(def: &SupportDef) -> Option<Vec<String>> {
    let mut body = genco_as3::Tokens::new();
    for line in &def.body {
        body.push();
        body.append(line.clone());
    }
    let tokens = genco_as3::FunctionItem::tokens("private", &def.name, &[], Some(&def.ret), &body);
    let rendered = options().format(&tokens).ok()?;
    Some(rendered.lines().map(str::to_string).collect())
}

/// Render one member variable declaration (`public var {name} :
/// {ty};` manual shape). `None` on render failure.
pub(super) fn render_member_var(name: &str, ty: &str) -> Option<String> {
    let tokens = genco_as3::VariableItem::tokens("public", false, name, Some(ty), None);
    let rendered = options().format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}
