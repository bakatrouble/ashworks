//! `info()` emission for the generated loader (`codegenInfo` port),
//! built as ASTs.
//!
//! The reference template emits a comma after most entries
//! unconditionally (only the tail entries — `mixins` through
//! `width` — comma conditionally on a following entry), so a bare
//! `info()` keeps a trailing comma after `mainClassName`. The AST
//! object printer joins fields without trailing commas; the
//! object value is identical either way (the `always_comma` flags
//! below record the template shape for parity of entry order).

use std::collections::BTreeMap;

use ash_ast::as3::ast::{Expr, ExprKind, ObjectKey, Stmt, UnOp};

use super::super::emit::{
    assign, dotted, fn_stmt, ident, if_stmt, new_call, not_expr, quoted, ret, var_stmt,
};
use super::LoaderData;

/// One `info()` object entry: key plus value expression.
struct Entry {
    key: String,
    value: Expr,
}

fn entry(key: &str, value: Expr) -> Entry {
    Entry {
        key: key.to_string(),
        value,
    }
}

/// `key: "value"` string-valued entry.
fn string_entry(key: &str, value: &str) -> Entry {
    entry(key, quoted(value))
}

/// `key: SomeClass` class-valued (unquoted) entry
/// (`PreLink.java:2215-2222` for splash; preloader/DPI alike).
fn class_entry(key: &str, value: &str) -> Entry {
    entry(key, dotted(value))
}

fn string_array(values: &[String]) -> Expr {
    Expr::spanless(ExprKind::Array(values.iter().map(|v| quoted(v)).collect()))
}

/// `key: [ "a", "b" ]` quoted-array entry.
fn array_entry(key: &str, values: &[String]) -> Entry {
    entry(key, string_array(values))
}

fn object_expr(fields: Vec<(ObjectKey, Expr)>) -> Expr {
    Expr::spanless(ExprKind::Object(fields))
}

/// The `fonts:` entry of `info()` (`codegenFontList`): families
/// sorted by name, each with its regular/bold/italic/boldItalic flags
/// unioned over its faces.
fn fonts_entry(data: &LoaderData) -> Option<Entry> {
    if data.fonts.is_empty() {
        return None;
    }
    let mut grouped: BTreeMap<String, (bool, bool, bool, bool)> = BTreeMap::new();
    for font in &data.fonts {
        let flags = grouped.entry(font.family.clone()).or_default();
        flags.0 |= !font.bold && !font.italic;
        flags.1 |= font.bold;
        flags.2 |= font.italic;
        flags.3 |= font.bold && font.italic;
    }
    let fields: Vec<(ObjectKey, Expr)> = grouped
        .iter()
        .map(|(name, (plain, bold, italic, bolditalic))| {
            (
                ObjectKey::Str(name.clone()),
                object_expr(vec![
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("regular")),
                        Expr::boolean(*plain),
                    ),
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("bold")),
                        Expr::boolean(*bold),
                    ),
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("italic")),
                        Expr::boolean(*italic),
                    ),
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("boldItalic")),
                        Expr::boolean(*bolditalic),
                    ),
                ]),
            )
        })
        .collect();
    Some(entry("fonts", object_expr(fields)))
}

/// One `cdRsls`/`placeholderRsls` list (`codegenCdRslList`): outer
/// array, one `[new RSLData(…), …]` group per SWC. Digest
/// verification defaults on. The application-domain argument is the
/// per-RSL configured domain (`PreLink.codegenRslInfoObject`,
/// `PreLink.java:1503` → `getApplicationDomain(swcPath)`,
/// `RuntimeSharedLibrarySettingsConfiguration.java:189-206`), which is
/// `"default"` when the SWC has no override.
fn rsl_list(groups: &[Vec<super::super::LoaderRsl>]) -> Expr {
    let outer: Vec<Expr> = groups
        .iter()
        .map(|group| {
            let items: Vec<Expr> = group
                .iter()
                .map(|rsl| {
                    new_call(
                        ident("RSLData"),
                        vec![
                            quoted(&rsl.url),
                            quoted(&rsl.policy_file_url),
                            quoted(&rsl.digest),
                            quoted("SHA-256"),
                            Expr::boolean(rsl.signed),
                            Expr::boolean(true),
                            quoted(&rsl.application_domain),
                        ],
                    )
                })
                .collect();
            Expr::spanless(ExprKind::Array(items))
        })
        .collect();
    Expr::spanless(ExprKind::Array(outer))
}

fn rsl_entry(key: &str, groups: &[Vec<super::super::LoaderRsl>]) -> Entry {
    entry(key, rsl_list(groups))
}

/// The `_info` field plus `info()` function (with `override` for the
/// application loader shape, without for the library Sprite shape).
fn info_function(entries: &[Entry], is_override: bool) -> Vec<Stmt> {
    let attrs: &[&str] = if is_override {
        &["override", "public"]
    } else {
        &["public"]
    };
    let fields: Vec<(ObjectKey, Expr)> = entries
        .iter()
        .map(|e| {
            (
                ObjectKey::Ident(ash_ids::Symbol::intern(&e.key)),
                e.value.clone(),
            )
        })
        .collect();
    vec![
        var_stmt("_info", Some("Object"), None, &["private"], Vec::new()),
        fn_stmt(
            "info",
            Vec::new(),
            Some("Object"),
            attrs,
            Vec::new(),
            vec![
                if_stmt(
                    not_expr(ident("_info")),
                    assign(ident("_info"), object_expr(fields)),
                ),
                ret(Some(ident("_info"))),
            ],
        ),
    ]
}

/// Trailing `info()` entries (`placeholderRsls` through `width`).
fn tail_entries(data: &LoaderData) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let has_groups = !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty();
    if has_groups {
        entries.push(rsl_entry("placeholderRsls", &data.placeholder_rsls));
    }
    if let Some(preloader) = &data.preloader {
        entries.push(class_entry("preloader", preloader));
    }
    if !data.rsls.is_empty() {
        let items: Vec<Expr> = data
            .rsls
            .iter()
            .map(|url| {
                object_expr(vec![
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("url")),
                        quoted(url),
                    ),
                    (
                        ObjectKey::Ident(ash_ids::Symbol::intern("size")),
                        Expr::spanless(ExprKind::Unary {
                            op: UnOp::Neg,
                            operand: Box::new(Expr::number("1")),
                        }),
                    ),
                ])
            })
            .collect();
        entries.push(entry("rsls", Expr::spanless(ExprKind::Array(items))));
    }
    if let Some(dpi) = &data.runtime_dpi_provider_import {
        entries.push(class_entry("runtimeDPIProvider", dpi));
    }
    // `@Embed`-valued splash names win over the class arm
    // (`PreLink.java:2215-2222`); both ride unquoted.
    if let Some(splash) = data
        .splash_screen_image_embed_name
        .as_deref()
        .or(data.splash_screen_image.as_deref())
    {
        entries.push(class_entry("splashScreenImage", splash));
    }
    if let Some(style) = &data.defaults.style_name {
        entries.push(string_entry("styleName", style));
    }
    if let Some(width) = &data.defaults.width {
        entries.push(string_entry("width", width));
    }
    entries
}

/// The application-loader `info()` (compiled locales and bundles,
/// the main class name, mixins, `-frames.frame` entries and the
/// preloader key).
pub(super) fn loader_info(data: &LoaderData) -> Vec<Stmt> {
    let mut entries: Vec<Entry> = Vec::new();
    if let Some(dpi) = &data.defaults.application_dpi {
        entries.push(string_entry("applicationDPI", dpi));
    }
    if let Some(bg) = &data.defaults.background_color {
        entries.push(string_entry("backgroundColor", bg));
    }
    if !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty() {
        entries.push(rsl_entry("cdRsls", &data.cd_rsls));
    }
    entries.push(array_entry("compiledLocales", &data.locales));
    if !data.resource_bundles.is_empty() {
        entries.push(array_entry(
            "compiledResourceBundleNames",
            &data.resource_bundles,
        ));
    }
    entries.push(class_entry(
        "currentDomain",
        "ApplicationDomain.currentDomain",
    ));
    if let Some(state) = &data.defaults.current_state {
        entries.push(string_entry("currentState", state));
    }
    if let Some(fonts) = fonts_entry(data) {
        entries.push(fonts);
    }
    if let Some(rate) = &data.defaults.frame_rate {
        entries.push(string_entry("frameRate", rate));
    }
    if !data.frames.is_empty() {
        let fields: Vec<(ObjectKey, Expr)> = data
            .frames
            .iter()
            .map(|frame| {
                let first = frame.classes.first().cloned().unwrap_or_default();
                (ObjectKey::Str(frame.label.clone()), quoted(&first))
            })
            .collect();
        entries.push(entry("frames", object_expr(fields)));
    }
    if let Some(height) = &data.defaults.height {
        entries.push(string_entry("height", height));
    }
    if let Some(layout) = &data.defaults.layout {
        entries.push(string_entry("layout", layout));
    }
    entries.push(string_entry("mainClassName", &data.main_class));
    for (key, value) in [
        ("maxHeight", &data.defaults.max_height),
        ("maxWidth", &data.defaults.max_width),
        ("minHeight", &data.defaults.min_height),
        ("minWidth", &data.defaults.min_width),
    ] {
        if let Some(value) = value {
            entries.push(string_entry(key, value));
        }
    }
    if !data.mixins.is_empty() {
        entries.push(array_entry("mixins", &data.mixins));
    }
    entries.extend(tail_entries(data));
    info_function(&entries, true)
}

/// The library Sprite-root `info()`: no `override`, only
/// `currentDomain` and (with fonts) the fonts entry
/// (`PreLink.java:1907-1924`, `codegenFontList` `:1572-1627`).
pub(super) fn sprite_info(data: &LoaderData) -> Vec<Stmt> {
    let mut entries = vec![class_entry(
        "currentDomain",
        "ApplicationDomain.currentDomain",
    )];
    if let Some(fonts) = fonts_entry(data) {
        entries.push(fonts);
    }
    info_function(&entries, false)
}
