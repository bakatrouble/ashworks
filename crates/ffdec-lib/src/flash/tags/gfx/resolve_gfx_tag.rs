// SPDX-License-Identifier: LGPL-3.0-or-later
//! GFX profile dispatch (Java `resolveTag`
//! default branch: `swf.gfx` gates ids
//! 1000-1009; otherwise the standard switch /
//! `UnknownTag` fallback applies).

use super::super::resolve_tag::resolve_tag_with_version;
use super::super::resolved_tag::ResolvedTag;
use super::super::tag_stub::TagStub;
use super::super::tag_stub_resolution::{data_range, resolve_with};
use super::define_compacted_font::DefineCompactedFont;
use super::define_external_gradient::DefineExternalGradient;
use super::define_external_image::DefineExternalImage;
use super::define_external_image2::DefineExternalImage2;
use super::define_external_sound::DefineExternalSound;
use super::define_external_stream_sound::DefineExternalStreamSound;
use super::define_gradient_map::DefineGradientMap;
use super::define_sub_image::DefineSubImage;
use super::exporter_info::ExporterInfo;
use super::font_texture_info::FontTextureInfo;

/// Resolves one stub in GFX profile context
/// (Java `resolveTag` GFX branch).
#[must_use]
pub fn resolve_gfx_tag(stub: &TagStub, gfx: bool) -> ResolvedTag {
    if gfx {
        let data = data_range(stub);
        match stub.tag.id {
            ExporterInfo::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(ExporterInfo::from_data(sis, data)?),
                    ResolvedTag::ExporterInfo,
                );
            }
            DefineExternalImage::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineExternalImage::from_data(sis, data)?),
                    ResolvedTag::DefineExternalImage,
                );
            }
            FontTextureInfo::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(FontTextureInfo::from_data(sis, data)?),
                    ResolvedTag::FontTextureInfo,
                );
            }
            DefineExternalGradient::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineExternalGradient::from_data(sis, data)?),
                    ResolvedTag::DefineExternalGradient,
                );
            }
            DefineGradientMap::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineGradientMap::from_data(sis, data)?),
                    ResolvedTag::DefineGradientMap,
                );
            }
            DefineCompactedFont::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineCompactedFont::from_data(sis, data)?),
                    ResolvedTag::DefineCompactedFont,
                );
            }
            DefineExternalSound::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineExternalSound::from_data(sis, data)?),
                    ResolvedTag::DefineExternalSound,
                );
            }
            DefineExternalStreamSound::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineExternalStreamSound::from_data(sis, data)?),
                    ResolvedTag::DefineExternalStreamSound,
                );
            }
            DefineSubImage::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineSubImage::from_data(sis, data)?),
                    ResolvedTag::DefineSubImage,
                );
            }
            DefineExternalImage2::ID => {
                return resolve_with(
                    stub,
                    data,
                    |sis, data| Ok(DefineExternalImage2::from_data(sis, data)?),
                    ResolvedTag::DefineExternalImage2,
                );
            }
            _ => {}
        }
    }
    resolve_tag_with_version(stub, None)
}
