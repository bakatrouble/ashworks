// SPDX-License-Identifier: LGPL-3.0-or-later
//! No-script serialization of [`ResolvedTag`]
//! (split of `write/mod.rs` for the layout limit).

use crate::flash::swf_output_stream::{SwfOutputResult, SwfOutputStream};
use crate::flash::tags::resolved_tag::ResolvedTag;

use super::{button, place, sprite_action};

impl ResolvedTag {
    /// Serializes ignoring scripts (Java `getDataNoScript`, Tag.java:742;
    /// default delegates to `getData`).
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
}
