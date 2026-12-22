//! Font location loop + `getDefineFont` diagnostics.
//!
//! Java map: `FontTranscoder.doTranscode` location building,
//! alias chain, and `getDefineFont` loop — see `check_font`
//! (`FontTranscoder.java:95-308`).

use super::Checker;
use super::font::{
    BATIK_FONT_EOF_TRACE, check_unicode_range, is_bold, is_italic, is_truncated_sfnt_directory,
};
use super::transcode::{EmbedResolveContext, absolutize, read_resolved_bytes, resolve_embed};
use crate::transcoder::font_dispatch::check_advanced_anti_aliasing;
use crate::transcoder::font_dispatch::split_list_entries;

/// One font location attempt (`FontTranscoder.getDefineFont` loop,
/// `FontTranscoder.java:258-305`): resolved file bytes, or an
/// installed-family name resolved per attempt.
enum FontLocation {
    Bytes {
        /// Absolute display path for the failure message.
        label: String,
        bytes: Vec<u8>,
    },
    System(String),
}

const BAD_PARAMETERS: &str = "font transcoding requires you to specify 'fontName' and one of 'source', 'systemFont', or 'sourceList'";

fn fail_bad_parameters(checker: &mut Checker<'_>, label: &str) {
    let col = checker.col;
    checker.fail(BAD_PARAMETERS.to_string(), false, Some(col));
    checker.unable(label);
}

/// `FontTranscoder.doTranscode` order (`FontTranscoder.java:95-193`):
/// exactly one of source/systemFont/sourceList → resolve locations
/// (`:103-129,310-335`) → alias `fontName`→`systemFont`→`fontFamily`
/// (`:131-144`) → `flashType`/`advancedAntiAliasing` validation
/// (`:341-381`) → unicode ranges → the `getDefineFont` location loop
/// (`:251-308`: per-location `ExceptionWhileTranscoding`, then
/// `UnableToBuildFont`).
pub(crate) fn check_font(ctx: &EmbedResolveContext<'_>, source: &str, checker: &mut Checker<'_>) {
    let source_arg = checker.arg("source").map(str::to_string);
    let has_source = !source.is_empty() || source_arg.is_some();
    let system_font = checker.arg("systemFont").map(str::to_string);
    let source_list = checker.arg("sourceList").map(str::to_string);
    let label: String = if !source.is_empty() {
        source.to_string()
    } else if let Some(name) = &system_font {
        name.clone()
    } else if let Some(list) = &source_list {
        list.clone()
    } else {
        source_arg.clone().unwrap_or_default()
    };
    // Exactly one location kind (`:103-129`).
    if (has_source && (system_font.is_some() || source_list.is_some()))
        || (system_font.is_some() && source_list.is_some())
    {
        fail_bad_parameters(checker, &label);
        return;
    }
    let Some(locations) = build_locations(
        ctx,
        source,
        source_arg.as_deref(),
        checker,
        &label,
        has_source,
        system_font.as_deref(),
        source_list.as_deref(),
    ) else {
        return;
    };
    // Alias chain (`:131-144`).
    let alias = checker
        .arg("fontName")
        .map(str::to_string)
        .or_else(|| system_font.clone())
        .or_else(|| checker.arg("fontFamily").map(str::to_string));
    let Some(alias) = alias else {
        fail_bad_parameters(checker, &label);
        return;
    };
    // `useAdvancedAntiAliasing` (`:341-381`): BadFlashType vs
    // BadAdvancedAntiAliasing by the supplying argument.
    if let Err(error) = check_advanced_anti_aliasing(
        checker.arg("advancedAntiAliasing"),
        checker.arg("flashType"),
    ) {
        let col = checker.col;
        checker.fail(error.to_string(), false, Some(col));
        checker.unable(&label);
        return;
    }
    if let Some(ranges) = checker.arg("unicodeRange").map(str::to_string)
        && let Some(bad) = check_unicode_range(&ranges)
    {
        let col = checker.col;
        checker.fail(format!("invalid Unicode range '{bad}'"), false, Some(col));
        checker.unable(&label);
        return;
    }
    if run_locations(&locations, checker, &alias) {
        return;
    }
    let col = checker.col;
    checker.fail(format!("unable to build font '{alias}'"), false, Some(col));
    checker.unable(&label);
}

/// `local(…)`/`url(…)` wrapper split (CSS `src:` entries).
fn unwrap_css_fn(entry: &str) -> (Option<&str>, &str) {
    for name in ["local", "url"] {
        if let Some(rest) = entry.strip_prefix(name)
            && let Some(inner) = rest
                .trim()
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
        {
            return (Some(name), inner);
        }
    }
    (None, entry)
}

/// Location building (`FontTranscoder.java:103-129,310-335`):
/// `None` means a diagnostic was already pushed and the caller stops.
#[expect(
    clippy::too_many_arguments,
    reason = "one resolver arg per Java doTranscode input"
)]
fn build_locations(
    ctx: &EmbedResolveContext<'_>,
    source: &str,
    source_arg: Option<&str>,
    checker: &mut Checker<'_>,
    label: &str,
    has_source: bool,
    system_font: Option<&str>,
    source_list: Option<&str>,
) -> Option<Vec<FontLocation>> {
    let mut locations: Vec<FontLocation> = Vec::new();
    if has_source {
        let src = if source.is_empty() {
            source_arg.map_or_else(String::new, str::to_string)
        } else {
            source.to_string()
        };
        let Some(resolved) = resolve_embed(ctx, &src, checker.arg("_resolvedSource")) else {
            let col = checker.col;
            checker.fail(
                format!("unable to resolve '{src}' for transcoding"),
                false,
                Some(col),
            );
            checker.unable(label);
            return None;
        };
        let bytes = read_resolved_bytes(ctx.base_dir, &src, &resolved).unwrap_or_default();
        locations.push(FontLocation::Bytes {
            label: absolutize(ctx.base_dir, &resolved),
            bytes,
        });
    } else if let Some(name) = system_font {
        locations.push(FontLocation::System(name.to_string()));
    } else if let Some(list) = source_list {
        // `resolveSourceList` (`:310-335`): `local(…)` entries are
        // system locations; `url(…)`/bare entries resolve now and an
        // unresolvable entry aborts before the loop.
        for entry in split_list_entries(list) {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let (kind, inner) = unwrap_css_fn(entry);
            let inner = inner.trim().trim_matches(['\'', '"']);
            if kind == Some("local") {
                locations.push(FontLocation::System(inner.to_string()));
                continue;
            }
            let path = if kind == Some("url") {
                inner
            } else {
                entry.trim_matches(['\'', '"'])
            };
            let Some(resolved) = resolve_embed(ctx, path, checker.arg("_resolvedSource")) else {
                let col = checker.col;
                checker.fail(
                    format!("unable to resolve '{path}' for transcoding"),
                    false,
                    Some(col),
                );
                checker.unable(label);
                return None;
            };
            let bytes = read_resolved_bytes(ctx.base_dir, path, &resolved).unwrap_or_default();
            locations.push(FontLocation::Bytes {
                label: absolutize(ctx.base_dir, &resolved),
                bytes,
            });
        }
    } else {
        fail_bad_parameters(checker, label);
        return None;
    }
    Some(locations)
}

/// The `getDefineFont` loop (`FontTranscoder.java:258-305`): true
/// when a location succeeds (per-location diagnostics truncated).
fn run_locations(locations: &[FontLocation], checker: &mut Checker<'_>, alias: &str) -> bool {
    let diag_base = checker.diags.len();
    let succeed = |checker: &mut Checker<'_>| {
        checker.diags.truncate(diag_base);
        checker.prefix = None;
    };
    let bold = is_bold(checker.arg("fontWeight"));
    let italic = is_italic(checker.arg("fontStyle"));
    for location in locations {
        match location {
            FontLocation::Bytes { label, bytes } => {
                if ttf_parser::Face::parse(bytes, 0).is_ok() {
                    succeed(checker);
                    return true;
                }
                // Batik's `Font.read` dies with EOFException while
                // reading the table directory of a truncated sfnt;
                // `Trace.error` prints the raw stack trace before the
                // transcoding error block (`:280-283`).
                if is_truncated_sfnt_directory(bytes) {
                    checker.prefix = Some(BATIK_FONT_EOF_TRACE.to_string());
                }
                checker.fail(
                    format!(
                        "exception during transcoding: Unexpected exception encountered while reading font file '{label}'"
                    ),
                    false,
                    None,
                );
            }
            FontLocation::System(name) => match crate::font::find_system_font(name, bold, italic) {
                Some(hit) if ttf_parser::Face::parse(&hit.bytes, 0).is_ok() => {
                    succeed(checker);
                    return true;
                }
                Some(hit) => {
                    let hit_label = hit.path.as_deref().unwrap_or(name);
                    checker.fail(
                            format!(
                                "exception during transcoding: Unexpected exception encountered while reading font file '{hit_label}'"
                            ),
                            false,
                            None,
                        );
                }
                None => {
                    let weight = match (bold, italic) {
                        (true, true) => "bold weight and italic style",
                        (true, false) => "bold weight",
                        (false, true) => "italic style",
                        (false, false) => "plain weight and style",
                    };
                    checker.fail(
                            format!(
                                "exception during transcoding: Font for alias '{alias}' with {weight} was not found by family name '{name}'"
                            ),
                            false,
                            None,
                        );
                }
            },
        }
    }
    false
}
