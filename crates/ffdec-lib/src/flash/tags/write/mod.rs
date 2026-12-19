// SPDX-License-Identifier: LGPL-3.0-or-later
//! Tag serialization dispatch (Java
//! `Tag.getData` abstract + `writeTag` /
//! `writeTagNoScripts` / `writePositionDependentTag`,
//! Tag.java:571-628, plus per-tag `getData`
//! writers in the family submodules).
//!
//! Documented deviations:
//! - The SWF version (Java `swf.version` /
//!   `getVersion()`) is read from the output
//!   stream, which the caller constructs with the
//!   SWF version (port tags carry no back-ref).
//! - `Configuration._debugCopy` is treated as
//!   false (shipped default; see `swf_output_stream`).
//! - `cloneTag`/`getOriginalTag`/`undo` resolution
//!   (Tag.java:636-699) is not ported here.

pub mod bits;
pub mod button;
pub mod fonts;
pub mod gfx;
pub mod place;
pub mod shape;
pub mod simple;
pub mod sound;
pub mod sprite_action;
pub mod text_font;

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::resolved_tag::ResolvedTag;

impl ResolvedTag {
    /// Serializes the tag payload (Java abstract
    /// `getData(SWFOutputStream)`, Tag.java:708).
    #[expect(
        clippy::too_many_lines,
        reason = "variant dispatch table over every ported tag class"
    )]
    pub fn get_data(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        match self {
            Self::End(tag) => simple::write_end(tag, sos),
            Self::ShowFrame(tag) => simple::write_show_frame(tag, sos),
            Self::FreeCharacter(tag) => simple::write_free_character(tag, sos),
            Self::RemoveObject(tag) => simple::write_remove_object(tag, sos),
            Self::JpegTables(tag) => simple::write_jpeg_tables(tag, sos),
            Self::SetBackgroundColor(tag) => simple::write_set_background_color(tag, sos),
            Self::Protect(tag) => simple::write_protect(tag, sos),
            Self::PathsArePostScript(tag) => simple::write_paths_are_post_script(tag, sos),
            Self::RemoveObject2(tag) => simple::write_remove_object2(tag, sos),
            Self::SyncFrame(tag) => simple::write_sync_frame(tag, sos),
            Self::FreeAll(tag) => simple::write_free_all(tag, sos),
            Self::NameCharacter(tag) => simple::write_name_character(tag, sos),
            Self::FrameLabel(tag) => simple::write_frame_label(tag, sos),
            Self::GenCommand(tag) => simple::write_gen_command(tag, sos),
            Self::FontRef(tag) => simple::write_font_ref(tag, sos),
            Self::EnableDebugger(tag) => simple::write_enable_debugger(tag, sos),
            Self::ScriptLimits(tag) => simple::write_script_limits(tag, sos),
            Self::FileAttributes(tag) => simple::write_file_attributes(tag, sos),
            Self::DoAbc(tag) => sprite_action::write_do_abc(tag, sos),
            Self::DefineScalingGrid(tag) => sprite_action::write_define_scaling_grid(tag, sos),
            Self::DoAbc2(tag) => sprite_action::write_do_abc2(tag, sos),
            Self::DefineBinaryData(tag) => sprite_action::write_define_binary_data(tag, sos),
            Self::DefineVideo(tag) => simple::write_define_video(tag, sos),
            Self::ExportAssets(tag) => sprite_action::write_export_assets(tag, sos),
            Self::ImportAssets(tag) => sprite_action::write_import_assets(tag, sos),
            Self::VideoFrame(tag) => simple::write_video_frame(tag, sos),
            Self::DebugId(tag) => simple::write_debug_id(tag, sos),
            Self::SetTabIndex(tag) => simple::write_set_tab_index(tag, sos),
            Self::ImportAssets2(tag) => sprite_action::write_import_assets2(tag, sos),
            Self::SymbolClass(tag) => sprite_action::write_symbol_class(tag, sos),
            Self::Metadata(tag) => simple::write_metadata(tag, sos),
            Self::DefineSceneAndFrameLabelData(tag) => {
                sprite_action::write_define_scene_and_frame_labels(tag, sos)
            }
            Self::DefineFontName(tag) => text_font::write_define_font_name(tag, sos),
            Self::EnableTelemetry(tag) => simple::write_enable_telemetry(tag, sos),
            Self::StartSound(tag) => sound::write_start_sound(tag, sos),
            Self::SoundStreamHead(tag) => sound::write_sound_stream_head(tag, sos),
            Self::SoundStreamBlock(tag) => sound::write_sound_stream_block(tag, sos),
            Self::SoundStreamHead2(tag) => sound::write_sound_stream_head2(tag, sos),
            Self::DoInitAction(tag) => sprite_action::write_do_init_action(tag, sos),
            Self::DefineVideoStream(tag) => sound::write_define_video_stream(tag, sos),
            Self::DefineFontInfo2(tag) => text_font::write_define_font_info2(tag, sos),
            Self::DefineFontAlignZones(tag) => text_font::write_define_font_align_zones(tag, sos),
            Self::CsmSettings(tag) => sprite_action::write_csm_settings(tag, sos),
            Self::StartSound2(tag) => sound::write_start_sound2(tag, sos),
            Self::DefineBits(tag) => bits::write_define_bits(tag, sos),
            Self::DefineSound(tag) => sound::write_define_sound(tag, sos),
            Self::DefineBitsLossless(tag) => bits::write_define_bits_lossless(tag, sos),
            Self::DefineBitsJpeg2(tag) => bits::write_define_bits_jpeg2(tag, sos),
            Self::DefineBitsJpeg3(tag) => bits::write_define_bits_jpeg3(tag, sos),
            Self::DefineBitsLossless2(tag) => bits::write_define_bits_lossless2(tag, sos),
            Self::PlaceImagePrivate(tag) => place::write_place_image_private(tag, sos),
            Self::DefineBitsJpeg4(tag) => bits::write_define_bits_jpeg4(tag, sos),
            Self::DoAction(tag) => sprite_action::write_do_action(tag, sos),
            Self::DefineButtonSound(tag) => button::write_define_button_sound(tag, sos),
            Self::DefineButtonCxform(tag) => button::write_define_button_cxform(tag, sos),
            Self::ProductInfo(tag) => simple::write_product_info(tag, sos),
            Self::SerialNumber(tag) => simple::write_serial_number(tag, sos),
            Self::CharacterSet(tag) => simple::write_character_set(tag, sos),
            Self::PlaceObject(tag) => place::write_place_object(tag, sos),
            Self::EnableDebugger2(tag) => simple::write_enable_debugger2(tag, sos),
            Self::PlaceObject2(tag) => place::write_place_object2(tag, sos),
            Self::DefineTextFormat(tag) => text_font::write_define_text_format(tag, sos),
            Self::DefineFontInfo(tag) => text_font::write_define_font_info(tag, sos),
            Self::PlaceObject3(tag) => place::write_place_object3(tag, sos),
            Self::PlaceObject4(tag) => place::write_place_object4(tag, sos),
            Self::DefineButton(tag) => button::write_define_button(tag, sos),
            Self::DefineButton2(tag) => button::write_define_button2(tag, sos),
            Self::DefineShape(tag) => shape::write_define_shape(tag, sos),
            Self::DefineShape2(tag) => shape::write_define_shape2(tag, sos),
            Self::DefineShape3(tag) => shape::write_define_shape3(tag, sos),
            Self::DefineShape4(tag) => shape::write_define_shape4(tag, sos),
            Self::DefineText(tag) => text_font::write_define_text(tag, sos),
            Self::DefineText2(tag) => text_font::write_define_text2(tag, sos),
            Self::DefineFont(tag) => fonts::write_define_font(tag, sos),
            Self::DefineFont2(tag) => fonts::write_define_font2(tag, sos),
            Self::DefineFont3(tag) => fonts::write_define_font3(tag, sos),
            Self::DefineFont4(tag) => fonts::write_define_font4(tag, sos),
            Self::DefineSprite(tag) => sprite_action::write_define_sprite(tag, sos),
            Self::DefineEditText(tag) => text_font::write_define_edit_text(tag, sos),
            Self::ExporterInfo(tag) => gfx::write_exporter_info(tag, sos),
            Self::DefineExternalImage(tag) => gfx::write_define_external_image(tag, sos),
            Self::FontTextureInfo(tag) => gfx::write_font_texture_info(tag, sos),
            Self::DefineExternalGradient(tag) => gfx::write_define_external_gradient(tag, sos),
            Self::DefineGradientMap(tag) => gfx::write_define_gradient_map(tag, sos),
            Self::DefineCompactedFont(tag) => gfx::write_define_compacted_font(tag, sos),
            Self::DefineExternalSound(tag) => gfx::write_define_external_sound(tag, sos),
            Self::DefineExternalStreamSound(tag) => {
                gfx::write_define_external_stream_sound(tag, sos)
            }
            Self::DefineSubImage(tag) => gfx::write_define_sub_image(tag, sos),
            Self::DefineExternalImage2(tag) => gfx::write_define_external_image2(tag, sos),
            Self::DefineMorphShape(tag) => shape::write_define_morph_shape(tag, sos),
            Self::DefineMorphShape2(tag) => shape::write_define_morph_shape2(tag, sos),
            Self::Error(stub) => {
                // TagStub.getData (TagStub.java:63)
                if let Some(original) = stub.tag.get_original_data() {
                    sos.write_bytes(&original);
                }
                Ok(())
            }
            Self::Unknown(tag) => {
                // UnknownTag.getData (UnknownTag.java:58)
                if let Some(data) = &tag.unknown_data {
                    sos.write_range(data);
                }
                Ok(())
            }
        }
    }

    /// Serializes ignoring scripts (Java
    /// `getDataNoScript`, Tag.java:742; default
    /// delegates to `getData`).
    pub fn get_data_no_script(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        match self {
            Self::DefineButton(tag) => button::write_define_button_no_script(tag, sos),
            Self::DefineButton2(tag) => button::write_define_button2_no_script(tag, sos),
            Self::DefineSprite(tag) => {
                // DefineSpriteTag.getDataNoScript (:164)
                sprite_action::write_define_sprite_header(tag, sos)?;
                for sub in &tag.sub_tags {
                    match sub {
                        Self::DoAction(_)
                        | Self::DoInitAction(_)
                        | Self::DoAbc(_)
                        | Self::DoAbc2(_)
                        | Self::SymbolClass(_)
                        | Self::ExportAssets(_) => {}
                        _ => sub.write_tag_no_scripts(sos)?,
                    }
                }
                if tag.has_end_tag {
                    sos.write_ui16(0)?;
                }
                Ok(())
            }
            Self::PlaceObject2(tag) => place::write_place_object2_no_script(tag, sos),
            Self::PlaceObject3(tag) => place::write_place_object3_no_script(tag, sos),
            Self::PlaceObject4(tag) => place::write_place_object4_no_script(tag, sos),
            _ => self.get_data(sos),
        }
    }

    /// Payload bytes (Java `getData()` byte[],
    /// Tag.java:715; appends `remainingData`
    /// like upstream). `version` stands in for
    /// the SWF back-reference.
    pub fn get_data_bytes(&self, version: i32) -> SwfOutputResult<Vec<u8>> {
        let mut sos = SwfOutputStream::new(version, "UTF-8");
        self.get_data(&mut sos)?;
        if let Some(remaining) = &self.tag().remaining_data {
            sos.write_range(remaining);
        }
        Ok(sos.finish())
    }

    /// Payload bytes without scripts (Java
    /// `getDataNoScript()` byte[], Tag.java:746).
    pub fn get_data_no_script_bytes(&self, version: i32) -> SwfOutputResult<Vec<u8>> {
        let mut sos = SwfOutputStream::new(version, "UTF-8");
        self.get_data_no_script(&mut sos)?;
        if let Some(remaining) = &self.tag().remaining_data {
            sos.write_range(remaining);
        }
        Ok(sos.finish())
    }

    /// Whether serialization depends on the file
    /// position (Java `isPositionDependent`,
    /// Tag.java:605; DefineSpriteTag.java:154
    /// recurses into sub-tags — the only override).
    #[must_use]
    pub fn is_position_dependent(&self) -> bool {
        match self {
            Self::DefineSprite(sprite) => sprite
                .sub_tags
                .iter()
                .any(ResolvedTag::is_position_dependent),
            _ => false,
        }
    }

    /// Writes the tag with its header (Java
    /// `writeTag`, Tag.java:571): position-dependent
    /// tags re-serialize at the stream position,
    /// modified/imported tags re-serialize from
    /// fields, untouched tags copy their original
    /// bytes verbatim.
    pub fn write_tag(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        if sos.get_absolute_pos() >= 0 && self.is_position_dependent() {
            return self.write_position_dependent_tag(sos, false);
        }
        let base = self.tag();
        if base.is_modified() || base.is_imported() {
            let data = self.get_data_bytes(sos.get_version())?;
            let header = base.get_header(i64::try_from(data.len()).unwrap_or(0), sos.get_version());
            sos.write_bytes(&header);
            sos.write_bytes(&data);
        } else if let Some(original) = &base.original_range {
            sos.write_range(original);
        } else {
            // Newly built tag without original range
            // (Java: modified=true from the ctor, so
            // this is the same re-serialize path).
            let data = self.get_data_bytes(sos.get_version())?;
            let header = base.get_header(i64::try_from(data.len()).unwrap_or(0), sos.get_version());
            sos.write_bytes(&header);
            sos.write_bytes(&data);
        }
        Ok(())
    }

    /// Writes the tag ignoring scripts (Java
    /// `writeTagNoScripts`, Tag.java:589).
    pub fn write_tag_no_scripts(&self, sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
        if sos.get_absolute_pos() >= 0 && self.is_position_dependent() {
            return self.write_position_dependent_tag(sos, true);
        }
        let data = self.get_data_no_script_bytes(sos.get_version())?;
        let header = self
            .tag()
            .get_header(i64::try_from(data.len()).unwrap_or(0), sos.get_version());
        sos.write_bytes(&header);
        sos.write_bytes(&data);
        Ok(())
    }

    fn write_position_dependent_tag(
        &self,
        sos: &mut SwfOutputStream,
        no_scripts: bool,
    ) -> SwfOutputResult<()> {
        // Java writePositionDependentTag (:609):
        // always a long header so the payload
        // position is known before serializing.
        let version = sos.get_version();
        let mut data_stream =
            SwfOutputStream::with_absolute_offset(version, "UTF-8", sos.get_absolute_pos() + 6);
        if no_scripts {
            self.get_data_no_script(&mut data_stream)?;
        } else {
            self.get_data(&mut data_stream)?;
        }
        if let Some(remaining) = &self.tag().remaining_data {
            data_stream.write_range(remaining);
        }
        let data = data_stream.finish();
        let header = crate::flash::tags::tag::Tag::get_tag_header(
            (self.tag().id << 6) | 63,
            i64::try_from(data.len()).unwrap_or(0),
            true,
            version,
        );
        sos.write_bytes(&header);
        sos.write_bytes(&data);
        Ok(())
    }

    /// Writes with a substituted place matrix (Java
    /// `writeTagWithMatrix`, PlaceObjectTag.java:252
    /// and siblings via PlaceObjectTypeTag.java:182):
    /// the matrix is swapped in, the tag is forced
    /// modified for the write, then both are restored.
    /// Non-place variants have no Java override.
    pub fn write_tag_with_matrix(
        &mut self,
        sos: &mut SwfOutputStream,
        matrix: &crate::flash::types::matrix::Matrix,
    ) -> SwfOutputResult<()> {
        use crate::flash::swf_output_stream::SwfOutputException;
        // Java swaps the field in place, writes, and
        // restores; the port writes a swapped clone
        // (same observable bytes and state).
        let mut swapped = self.clone();
        match &mut swapped {
            Self::PlaceObject(tag) => tag.matrix = matrix.clone(),
            Self::PlaceObject2(tag) => tag.matrix = Some(matrix.clone()),
            Self::PlaceObject3(tag) => tag.matrix = Some(matrix.clone()),
            Self::PlaceObject4(tag) => tag.matrix = Some(matrix.clone()),
            _ => {
                return Err(SwfOutputException::Message(
                    "writeTagWithMatrix is only defined for PlaceObject tags".to_string(),
                ));
            }
        }
        swapped.tag_mut().set_modified(true);
        swapped.write_tag(sos)
    }

    /// Clones the tag through serialization (Java
    /// `cloneTag`, Tag.java:636): serialize, re-resolve.
    #[must_use = "cloned tag is returned for inspection or insertion"]
    pub fn clone_tag(&self, version: i32) -> SwfOutputResult<ResolvedTag> {
        use crate::flash::swf_input_stream::SwfInputStream;
        use crate::flash::tags::resolve_tag::resolve_tag_with_version;
        let data = self.get_data_bytes(version)?;
        let header = self
            .tag()
            .get_header(i64::try_from(data.len()).unwrap_or(0), version);
        let mut bytes = header.clone();
        bytes.extend_from_slice(&data);
        let backing: std::sync::Arc<[u8]> = std::sync::Arc::from(bytes);
        let mut stream = SwfInputStream::new(&backing);
        let stub =
            crate::flash::tags::tag_stub::read_tag_stub(&backing, &mut stream).map_err(|ex| {
                crate::flash::swf_output_stream::SwfOutputException::Message(ex.to_string())
            })?;
        let mut cloned = resolve_tag_with_version(&stub, Some(version));
        cloned.tag_mut().force_write_as_long = self.tag().force_write_as_long;
        Ok(cloned)
    }

    /// Resolves the tag as originally read (Java
    /// `getOriginalTag`, Tag.java:653). `None` when
    /// the tag has no original range.
    #[must_use]
    pub fn get_original_tag(&self, version: i32) -> Option<ResolvedTag> {
        use crate::flash::tags::resolve_tag::resolve_tag_with_version;
        let base = self.tag();
        let range = base.original_range.clone()?;
        let data_length = usize::try_from(base.get_original_data_length().max(0)).unwrap_or(0);
        let data_offset = usize::try_from(base.get_data_pos().max(0)).unwrap_or(0);
        let mut tag =
            crate::flash::tags::tag::Tag::new(base.get_original_id(), "Unresolved", Some(range));
        tag.force_write_as_long = base.force_write_as_long;
        let stub = crate::flash::tags::tag_stub::TagStub::new(tag, data_offset, data_length);
        Some(resolve_tag_with_version(&stub, Some(version)))
    }

    /// Undoes modifications (Java `undo`,
    /// Tag.java:680). The Java parent-replacement
    /// (id-changed case) collapses to replacing
    /// `self` in the port (no timelined parent).
    /// Returns whether an undo happened.
    pub fn undo(&mut self, version: i32) -> SwfOutputResult<bool> {
        if !self.tag().can_undo() {
            return Ok(false);
        }
        let Some(original) = self.get_original_tag(version) else {
            return Ok(false);
        };
        let original_id = original.tag().id;
        *self = original;
        if self.tag().id == original_id {
            self.tag_mut().set_modified(false);
        }
        Ok(true)
    }
}

/// Writes a tag list (Java `SWFOutputStream.writeTags`,
/// SWFOutputStream.java:702).
pub fn write_tags(tags: &[ResolvedTag], sos: &mut SwfOutputStream) -> SwfOutputResult<()> {
    for tag in tags {
        tag.write_tag(sos)?;
    }
    Ok(())
}
