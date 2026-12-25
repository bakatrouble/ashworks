// SPDX-License-Identifier: LGPL-3.0-or-later
//! Pack-character classification helpers of the embedded-asset export.

use ffdec_swf::exporters::image_exporter::ImageTagRef;
use ffdec_swf::exporters::sound_exporter::sound_format::MP3;
use ffdec_swf::tags::resolved_tag::ResolvedTag;

use crate::abc::types::traits::trait_convert::class_trait::embed::class_names_count;
use crate::exporters::settings::script_export_settings::ScriptExportSettings;

/// FLA-mode asset whose `[Embed]` survives (several bound classes,
/// `TraitClass.java:227-257`): its symbol must ride in `assets.swf`.
pub(super) fn fla_multi_class_asset<'a>(
    settings: &ScriptExportSettings,
    character: &'a ResolvedTag,
) -> Option<&'a ResolvedTag> {
    if settings.export_embed_fla_mode() && class_names_count(character) > 1 {
        asset_tag(character)
    } else {
        None
    }
}

/// `assets.swf` rider tag for a pack character
/// (Java :638-653): sprites and non-MP3 sounds
/// in non-FLA mode; `None` otherwise.
pub(super) fn asset_tag(character: &ResolvedTag) -> Option<&ResolvedTag> {
    match character {
        ResolvedTag::DefineSprite(_) => Some(character),
        ResolvedTag::DefineSound(tag) if tag.sound_format != MP3 => Some(character),
        _ => None,
    }
}

/// Image tag reference for the exporter (Java
/// `ImageTag` implementors).
pub(super) fn image_tag_ref(tag: &ResolvedTag) -> Option<ImageTagRef<'_>> {
    match tag {
        ResolvedTag::DefineBits(t) => Some(ImageTagRef::DefineBits(t)),
        ResolvedTag::DefineBitsJpeg2(t) => Some(ImageTagRef::DefineBitsJpeg2(t)),
        ResolvedTag::DefineBitsJpeg3(t) => Some(ImageTagRef::DefineBitsJpeg3(t)),
        ResolvedTag::DefineBitsJpeg4(t) => Some(ImageTagRef::DefineBitsJpeg4(t)),
        ResolvedTag::DefineBitsLossless(t) => Some(ImageTagRef::DefineBitsLossless(t)),
        ResolvedTag::DefineBitsLossless2(t) => Some(ImageTagRef::DefineBitsLossless2(t)),
        _ => None,
    }
}
