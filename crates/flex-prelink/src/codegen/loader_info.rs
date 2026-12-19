//! `info()` emission for the generated loader (`codegenInfo` port),
//! built as genco-as3 tokens (FLEX-231).
//!
//! The reference template emits a comma after most entries
//! unconditionally (only the tail entries — `mixins` through
//! `width` — comma conditionally on a following entry), so a bare
//! `info()` keeps a trailing comma after `mainClassName`. Entries
//! therefore carry an `always_comma` flag and join as
//! `entry + ("," if always_comma or not last)`, reproducing the
//! reference comma placement token-for-token.

use std::collections::BTreeMap;

use genco::quote;
use genco_as3::helpers::{
    ArrayItem, FunctionItem, IfItem, NewItem, ObjectItem, ReturnItem, VariableItem,
};

use super::super::genco_render::{Tokens, blank_line, braced, quoted, raw, seq};
use super::LoaderData;

/// One `info()` object entry: field tokens plus the reference
/// template's unconditional-comma flag (see module docs).
struct Entry {
    tokens: Tokens,
    always_comma: bool,
}

fn entry(tokens: Tokens) -> Entry {
    Entry {
        tokens,
        always_comma: true,
    }
}

/// Set the unconditional-comma flag on the entry just pushed.
fn mark_last(entries: &mut [Entry], always_comma: bool) {
    if let Some(last) = entries.last_mut() {
        last.always_comma = always_comma;
    }
}

/// `key: "value"` string-valued entry.
fn string_entry(key: &str, value: &str) -> Entry {
    let mut tokens = Tokens::new();
    tokens.append(key.to_string());
    tokens.append(": ");
    tokens.append(quoted(value));
    entry(tokens)
}

/// `key: SomeClass` class-valued (unquoted) entry
/// (`PreLink.java:2215-2222` for splash; preloader/DPI alike).
fn class_entry(key: &str, value: &str) -> Entry {
    let mut tokens = Tokens::new();
    tokens.append(key.to_string());
    tokens.append(": ");
    tokens.append(raw(value));
    Entry {
        tokens,
        always_comma: false,
    }
}

/// `key: [ "a", "b" ]` quoted-array entry (`[ v1, … ]`).
fn array_entry(key: &str, values: &[String]) -> Entry {
    let items: Vec<Tokens> = values.iter().map(|v| quoted(v)).collect();
    let mut tokens = Tokens::new();
    tokens.append(key.to_string());
    tokens.append(": ");
    tokens.append(ArrayItem::tokens(&items));
    entry(tokens)
}

/// The `fonts:` entry of `info()` (`codegenFontList`): families
/// sorted by name, each with its regular/bold/italic/boldItalic flags
/// unioned over its faces.
pub(super) fn fonts_entry(data: &LoaderData) -> Option<Tokens> {
    if data.fonts.is_empty() {
        return None;
    }
    let bool_token = |b: bool| {
        if b { quote!(true) } else { quote!(false) }
    };
    let mut grouped: BTreeMap<String, (bool, bool, bool, bool)> = BTreeMap::new();
    for font in &data.fonts {
        let flags = grouped.entry(font.family.clone()).or_default();
        flags.0 |= !font.bold && !font.italic;
        flags.1 |= font.bold;
        flags.2 |= font.italic;
        flags.3 |= font.bold && font.italic;
    }
    let fields: Vec<(Tokens, Tokens)> = grouped
        .iter()
        .map(|(name, (plain, bold, italic, bolditalic))| {
            (
                quoted(name),
                ObjectItem::tokens(&[
                    (quote!(regular), bool_token(*plain)),
                    (quote!(bold), bool_token(*bold)),
                    (quote!(italic), bool_token(*italic)),
                    (quote!(boldItalic), bool_token(*bolditalic)),
                ]),
            )
        })
        .collect();
    let mut tokens = Tokens::new();
    tokens.append("fonts: ");
    tokens.append(ObjectItem::tokens(&fields));
    Some(tokens)
}

/// One `cdRsls`/`placeholderRsls` list (`codegenCdRslList`): outer
/// array, one `[new RSLData(…), …]` group per SWC. Digest
/// verification defaults on. The application-domain argument is the
/// per-RSL configured domain (`PreLink.codegenRslInfoObject`,
/// `PreLink.java:1503` → `getApplicationDomain(swcPath)`,
/// `RuntimeSharedLibrarySettingsConfiguration.java:189-206`), which is
/// `"default"` when the SWC has no override.
fn rsl_list(groups: &[Vec<super::super::LoaderRsl>]) -> Tokens {
    let outer: Vec<Tokens> = groups
        .iter()
        .map(|group| {
            let items: Vec<Tokens> = group
                .iter()
                .map(|rsl| {
                    NewItem::tokens(
                        "RSLData",
                        &[
                            quoted(&rsl.url),
                            quoted(&rsl.policy_file_url),
                            quoted(&rsl.digest),
                            quoted("SHA-256"),
                            if rsl.signed {
                                quote!(true)
                            } else {
                                quote!(false)
                            },
                            quote!(true),
                            quoted(&rsl.application_domain),
                        ],
                    )
                })
                .collect();
            ArrayItem::tokens(&items)
        })
        .collect();
    ArrayItem::tokens(&outer)
}

fn rsl_entry(key: &str, groups: &[Vec<super::super::LoaderRsl>]) -> Entry {
    let mut tokens = Tokens::new();
    tokens.append(key.to_string());
    tokens.append(": ");
    tokens.append(rsl_list(groups));
    entry(tokens)
}

/// `_info = { … };` assignment statement from ordered entries.
fn info_assignment(entries: &[Entry]) -> Tokens {
    let last = entries.len().saturating_sub(1);
    let fields: Vec<Tokens> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let mut tokens = entry.tokens.clone();
            if entry.always_comma || index != last {
                tokens.append(",");
            }
            tokens
        })
        .collect();
    let object = braced(&fields);
    // No semicolon after the object literal in the reference template.
    quote!(_info = $object)
}

/// The `_info` field plus `info()` function (with `override` for the
/// application loader shape, without for the library Sprite shape).
fn info_function(entries: &[Entry], is_override: bool) -> Tokens {
    let modifiers = if is_override {
        "override public"
    } else {
        "public"
    };
    let body = seq(&[
        IfItem::tokens(&quote!(!_info), &info_assignment(entries), None),
        ReturnItem::tokens(Some(&quote!(_info))),
    ]);
    let mut tokens = Tokens::new();
    tokens.append(VariableItem::tokens(
        "private",
        false,
        "_info",
        Some("Object"),
        None,
    ));
    blank_line(
        &mut tokens,
        FunctionItem::tokens(modifiers, "info", &[], Some("Object"), &body),
    );
    tokens
}

/// Trailing `info()` entries (`placeholderRsls` through `width`,
/// alphabetical tail): conditional commas, so `always_comma` is
/// false throughout (the last emitted entry carries no comma).
fn tail_entries(data: &LoaderData) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let has_groups = !data.cd_rsls.is_empty() || !data.placeholder_rsls.is_empty();
    if has_groups {
        let mut e = rsl_entry("placeholderRsls", &data.placeholder_rsls);
        e.always_comma = false;
        entries.push(e);
    }
    if let Some(preloader) = &data.preloader {
        entries.push(class_entry("preloader", preloader));
    }
    if !data.rsls.is_empty() {
        let items: Vec<Tokens> = data
            .rsls
            .iter()
            .map(|url| ObjectItem::tokens(&[(quote!(url), quoted(url)), (quote!(size), raw("-1"))]))
            .collect();
        let mut tokens = Tokens::new();
        tokens.append("rsls: ");
        tokens.append(ArrayItem::tokens(&items));
        entries.push(Entry {
            tokens,
            always_comma: false,
        });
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
        mark_last(&mut entries, false);
    }
    if let Some(width) = &data.defaults.width {
        entries.push(string_entry("width", width));
        mark_last(&mut entries, false);
    }
    entries
}

/// The application-loader `info()` (compiled locales and bundles,
/// the main class name, mixins, `-frames.frame` entries and the
/// preloader key).
pub(super) fn loader_info(data: &LoaderData) -> Tokens {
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
    mark_last(&mut entries, true);
    if let Some(state) = &data.defaults.current_state {
        entries.push(string_entry("currentState", state));
    }
    if let Some(fonts) = fonts_entry(data) {
        entries.push(entry(fonts));
    }
    if let Some(rate) = &data.defaults.frame_rate {
        entries.push(string_entry("frameRate", rate));
    }
    if !data.frames.is_empty() {
        let fields: Vec<(Tokens, Tokens)> = data
            .frames
            .iter()
            .map(|frame| {
                let first = frame.classes.first().cloned().unwrap_or_default();
                (quoted(&frame.label), quoted(&first))
            })
            .collect();
        let mut tokens = Tokens::new();
        tokens.append("frames: ");
        tokens.append(ObjectItem::tokens(&fields));
        entries.push(entry(tokens));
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
        let mut mixins = array_entry("mixins", &data.mixins);
        mixins.always_comma = false;
        entries.push(mixins);
    }
    entries.extend(tail_entries(data));
    info_function(&entries, true)
}

/// The library Sprite-root `info()`: no `override`, only
/// `currentDomain` and (with fonts) the fonts entry — the fonts
/// entry is last and carries no trailing comma
/// (`PreLink.java:1907-1924`, `codegenFontList` `:1572-1627`).
pub(super) fn sprite_info(data: &LoaderData) -> Tokens {
    let mut entries = vec![class_entry(
        "currentDomain",
        "ApplicationDomain.currentDomain",
    )];
    if let Some(fonts) = fonts_entry(data) {
        entries.push(entry(fonts));
        mark_last(&mut entries, false);
    }
    info_function(&entries, false)
}
