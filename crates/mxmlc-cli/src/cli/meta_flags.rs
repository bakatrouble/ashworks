//! `-metadata.*` / `-raw-metadata` CLI folding (extracted from
//! [`super::framework`] so both files stay under the layout cap).

use super::args::Args;
use crate::movie;

/// Fold `-metadata.*` / `-raw-metadata` into the metadata configuration
/// (`MetadataConfiguration` handlers: title/description are `x-default`
/// map entries, publishers/creators/contributors/languages accumulate,
/// localized options take `<text> <lang>`).
pub(crate) fn metadata_overrides(args: &Args) -> movie::metadata::MetadataConfig {
    let mut out = movie::metadata::MetadataConfig::default();
    if let Some(title) = &args.swc.dotted.metadata_title {
        out.title = Some(title.clone());
    }
    if let Some(description) = &args.swc.dotted.metadata_description {
        out.description = Some(description.clone());
    }
    if let Some(publisher) = &args.swc.dotted.metadata_publisher {
        out.publishers.push(publisher.clone());
    }
    if let Some(creator) = &args.swc.dotted.metadata_creator {
        out.creators.push(creator.clone());
    }
    out.contributors
        .clone_from(&args.swc.dotted.metadata_contributor);
    out.languages.clone_from(&args.swc.dotted.metadata_language);
    if let Some(date) = &args.swc.dotted.metadata_date {
        out.date = Some(date.clone());
    }
    for value in &args.swc.dotted.metadata_localized_title {
        if let Some((title, lang)) = split_metadata_pair(value) {
            out.set_localized_title(&lang, &title);
        }
    }
    for value in &args.swc.dotted.metadata_localized_description {
        if let Some((text, lang)) = split_metadata_pair(value) {
            out.set_localized_description(&lang, &text);
        }
    }
    if let Some(raw) = &args.swc.dotted.raw_metadata {
        out.raw = Some(raw.clone());
    }
    out
}

/// Split a `-metadata.localized-*` value: the reference takes two command
/// arguments; the CLI accepts `title,lang` in one (comma first, then
/// whitespace as a fallback when no comma is present).
fn split_metadata_pair(value: &str) -> Option<(String, String)> {
    let (sep, value) = if value.contains(',') {
        (',', value.to_string())
    } else {
        (' ', value.trim().to_string())
    };
    let mut pieces = value
        .split(sep)
        .map(str::trim)
        .filter(|piece| !piece.is_empty());
    let text = pieces.next()?.to_string();
    let lang = pieces.next()?.to_string();
    Some((text, lang))
}
