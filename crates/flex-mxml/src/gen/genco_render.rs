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
    render_var("public", name, Some(ty), None)
}

/// [`render_var`] with the manual line as fallback (eager
/// string; the fallback shapes are short literals).
pub(super) fn var_or(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<&str>,
    fallback: String,
) -> String {
    render_var(modifiers, name, ty, init).unwrap_or(fallback)
}

/// [`render_import`] with the manual line as fallback.
pub(super) fn import_or(name: &str) -> String {
    render_import(name).unwrap_or_else(|| format!("import {name};"))
}

/// [`render_signature`] with the manual line as fallback.
pub(super) fn signature_or(
    modifiers: &str,
    name: &str,
    params: &[(&str, Option<&str>)],
    ret: Option<&str>,
    fallback: String,
) -> String {
    render_signature(modifiers, name, params, ret).unwrap_or(fallback)
}

/// [`render_include`] with the manual line as fallback.
pub(super) fn include_or(path: &str) -> String {
    render_include(path).unwrap_or_else(|| format!("include \"{path}\";"))
}

/// [`render_empty_function`] with the manual line as fallback.
pub(super) fn empty_function_or(modifiers: &str, name: &str, fallback: String) -> String {
    render_empty_function(modifiers, name).unwrap_or(fallback)
}

/// Render one variable declaration line (`{modifiers} var {name}
/// [: {ty}] [= {init}];` — genco colon spacing). `init` is a raw
/// expression fragment. `None` on render failure.
pub(super) fn render_var(
    modifiers: &str,
    name: &str,
    ty: Option<&str>,
    init: Option<&str>,
) -> Option<String> {
    let init_tokens = init.map(|text| {
        let mut tokens = genco_as3::Tokens::new();
        tokens.append(text.to_string());
        tokens
    });
    let tokens = genco_as3::VariableItem::tokens(modifiers, false, name, ty, init_tokens.as_ref());
    let rendered = options().format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}

/// Render one import line (`import {name};`). `None` on failure.
pub(super) fn render_import(name: &str) -> Option<String> {
    let tokens = genco_as3::ImportDirectiveItem::tokens(name);
    let rendered = options().format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}

/// Render one include directive line (`include "{path}";` with
/// AS string escaping). `None` on failure.
pub(super) fn render_include(path: &str) -> Option<String> {
    let tokens = genco_as3::IncludeItem::tokens(path);
    let rendered = options().format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}

/// Options for bodyless signature lines: no terminating
/// semicolon (the manual emission owns line structure; the
/// following brace/body lines are separate Emitter lines).
fn signature_options() -> genco_as3::FormatOptions {
    genco_as3::FormatOptions {
        semicolons: genco_as3::Semicolons::Remove,
        ..options()
    }
}

/// Render one bodyless signature line (`{modifiers} function
/// {name}({params})[: {ret}]`, no semicolon). `None` on failure.
pub(super) fn render_signature(
    modifiers: &str,
    name: &str,
    params: &[(&str, Option<&str>)],
    ret: Option<&str>,
) -> Option<String> {
    let owned: Vec<genco_as3::Parameter<'_>> = params
        .iter()
        .map(|(n, ty)| genco_as3::Parameter {
            name: n,
            ty: *ty,
            default: None,
        })
        .collect();
    let tokens = genco_as3::SignatureItem::tokens(modifiers, name, &owned, ret);
    let rendered = signature_options().format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}

/// Render an empty-body function on one line (`{modifiers}
/// function {name}() {}`). `None` on failure.
pub(super) fn render_empty_function(modifiers: &str, name: &str) -> Option<String> {
    let tokens =
        genco_as3::FunctionItem::tokens(modifiers, name, &[], None, &genco_as3::Tokens::new());
    let collapsed = genco_as3::FormatOptions {
        collapse_empty_blocks: true,
        open_brace_new_line: false,
        ..signature_options()
    };
    let rendered = collapsed.format(&tokens).ok()?;
    Some(rendered.trim_end_matches('\n').to_string())
}
