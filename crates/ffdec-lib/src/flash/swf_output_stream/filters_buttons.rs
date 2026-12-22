// SPDX-License-Identifier: LGPL-3.0-or-later
//! Filter/button writers of `SWFOutputStream`
//! (Java lines 989-1400): CLIPEVENTFLAGS,
//! CLIPACTIONS (raw records capture — see
//! `types::clip_actions`), RGB/RGBA/ARGB, the
//! FILTER family, BUTTONRECORD and
//! BUTTONCONDACTION. `_debugCopy` branches
//! omitted (see `mod` module doc).

use crate::flash::types::button_cond_action::ButtonCondAction;
use crate::flash::types::button_record::ButtonRecord;
use crate::flash::types::clip_actions::ClipActions;
use crate::flash::types::clip_event_flags::ClipEventFlags;
use crate::flash::types::filters::bevel_filter::BevelFilter;
use crate::flash::types::filters::blur_filter::BlurFilter;
use crate::flash::types::filters::color_matrix_filter::ColorMatrixFilter;
use crate::flash::types::filters::convolution_filter::ConvolutionFilter;
use crate::flash::types::filters::drop_shadow_filter::DropShadowFilter;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::filters::glow_filter::GlowFilter;
use crate::flash::types::filters::gradient_bevel_filter::GradientBevelFilter;
use crate::flash::types::filters::gradient_glow_filter::GradientGlowFilter;
use crate::flash::types::rgb::Rgb;
use crate::flash::types::rgba::Rgba;

use super::{SwfOutputResult, SwfOutputStream};

impl SwfOutputStream {
    /// Writes RGBA (Java `writeRGBA`, line 1072).
    pub fn write_rgba(&mut self, value: &Rgba) -> SwfOutputResult<()> {
        self.write_ui8(value.red)?;
        self.write_ui8(value.green)?;
        self.write_ui8(value.blue)?;
        self.write_ui8(value.alpha)
    }

    /// Writes ARGB from components (Java
    /// `writeARGB(ARGB)`, line 1085; the port has
    /// no ARGB type, the int form below covers the
    /// tag writers).
    pub fn write_argb(&mut self, value: &Rgba) -> SwfOutputResult<()> {
        self.write_ui8(value.alpha)?;
        self.write_ui8(value.red)?;
        self.write_ui8(value.green)?;
        self.write_ui8(value.blue)
    }

    /// Writes ARGB int (Java `writeARGB(int)`,
    /// line 1098).
    pub fn write_argb_int(&mut self, value: i32) -> SwfOutputResult<()> {
        self.write_ui8((value >> 24) & 0xff)?;
        self.write_ui8((value >> 16) & 0xff)?;
        self.write_ui8((value >> 8) & 0xff)?;
        self.write_ui8(value & 0xff)
    }

    /// Writes RGB (Java `writeRGB`, line 1111).
    pub fn write_rgb(&mut self, value: &Rgb) -> SwfOutputResult<()> {
        self.write_ui8(value.red)?;
        self.write_ui8(value.green)?;
        self.write_ui8(value.blue)
    }

    /// Writes RGB from an RGBA value (Java
    /// `writeRGB` over the widened port type:
    /// alpha dropped like the Java RGB view).
    pub fn write_rgb_of_rgba(&mut self, value: &Rgba) -> SwfOutputResult<()> {
        self.write_ui8(value.red)?;
        self.write_ui8(value.green)?;
        self.write_ui8(value.blue)
    }

    /// Writes CLIPEVENTFLAGS (Java
    /// `writeCLIPEVENTFLAGS`, line 989).
    pub fn write_clip_event_flags(&mut self, value: &ClipEventFlags) -> SwfOutputResult<()> {
        self.write_ub(1, i32::from(value.clip_event_key_up()).into())?;
        self.write_ub(1, i32::from(value.clip_event_key_down()).into())?;
        self.write_ub(1, i32::from(value.clip_event_mouse_up()).into())?;
        self.write_ub(1, i32::from(value.clip_event_mouse_down()).into())?;
        self.write_ub(1, i32::from(value.clip_event_mouse_move()).into())?;
        self.write_ub(1, i32::from(value.clip_event_unload()).into())?;
        self.write_ub(1, i32::from(value.clip_event_enter_frame()).into())?;
        self.write_ub(1, i32::from(value.clip_event_load()).into())?;
        self.write_ub(1, i32::from(value.clip_event_drag_over()).into())?;
        self.write_ub(1, i32::from(value.clip_event_roll_out()).into())?;
        self.write_ub(1, i32::from(value.clip_event_roll_over()).into())?;
        self.write_ub(1, i32::from(value.clip_event_release_outside()).into())?;
        self.write_ub(1, i32::from(value.clip_event_release()).into())?;
        self.write_ub(1, i32::from(value.clip_event_press()).into())?;
        self.write_ub(1, i32::from(value.clip_event_initialize()).into())?;
        self.write_ub(1, i32::from(value.clip_event_data()).into())?;
        // Java writes the v6+ tail (reserved UB[5],
        // construct/keyPress/dragOut, reserved2
        // UB[8]) when version >= 6
        // (SWFOutputStream.java:1005-1012). The
        // port reader (`read_clip_event_flags`)
        // reads only the 16-bit form and captures
        // any tail bytes in the raw records
        // payload, so the writer emits the 16-bit
        // form to keep port round-trips lossless
        // (documented deviation; tail fields on
        // fresh tags are therefore not emitted).
        Ok(())
    }

    /// Writes CLIPACTIONS (Java `writeCLIPACTIONS`,
    /// line 1041). The port keeps the records
    /// payload raw (including its terminator), so
    /// the payload is emitted verbatim instead of
    /// re-encoding records + terminator.
    pub fn write_clip_actions(&mut self, value: &ClipActions) -> SwfOutputResult<()> {
        self.write_ui16(value.reserved)?;
        self.write_clip_event_flags(&value.all_event_flags)?;
        self.align_byte();
        self.write_range(&value.records_data);
        Ok(())
    }

    /// Writes COLORMATRIXFILTER (Java
    /// `writeCOLORMATRIXFILTER`, line 1060).
    pub fn write_color_matrix_filter(&mut self, value: &ColorMatrixFilter) -> SwfOutputResult<()> {
        for i in 0..20 {
            let component = value.matrix.get(i).copied().unwrap_or_default();
            self.write_float(component)?;
        }
        Ok(())
    }

    /// Writes CONVOLUTIONFILTER (Java
    /// `writeCONVOLUTIONFILTER`, line 1123).
    pub fn write_convolution_filter(&mut self, value: &ConvolutionFilter) -> SwfOutputResult<()> {
        self.write_ui8(value.matrix_x)?;
        self.write_ui8(value.matrix_y)?;
        self.write_float(value.divisor)?;
        self.write_float(value.bias)?;
        for y in 0..value.matrix_y {
            for x in 0..value.matrix_x {
                let index = usize::try_from(y * value.matrix_x + x).unwrap_or(0);
                let component = value.matrix.get(index).copied().unwrap_or_default();
                self.write_float(component)?;
            }
        }
        self.write_rgba(&value.default_color)?;
        self.write_ub(6, i64::from(value.reserved))?;
        self.write_ub(1, i32::from(value.clamp).into())?;
        self.write_ub(1, i32::from(value.preserve_alpha).into())
    }

    /// Writes BLURFILTER (Java `writeBLURFILTER`,
    /// line 1145).
    pub fn write_blur_filter(&mut self, value: &BlurFilter) -> SwfOutputResult<()> {
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_ub(5, i64::from(value.passes))?;
        self.write_ub(3, i64::from(value.reserved))
    }

    /// Writes DROPSHADOWFILTER (Java
    /// `writeDROPSHADOWFILTER`, line 1158).
    pub fn write_drop_shadow_filter(&mut self, value: &DropShadowFilter) -> SwfOutputResult<()> {
        self.write_rgba(&value.drop_shadow_color)?;
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_fixed(value.angle)?;
        self.write_fixed(value.distance)?;
        self.write_ufixed8(value.strength)?;
        self.write_ub(1, i32::from(value.inner_shadow).into())?;
        self.write_ub(1, i32::from(value.knockout).into())?;
        self.write_ub(1, i32::from(value.composite_source).into())?;
        self.write_ub(5, i64::from(value.passes))
    }

    /// Writes GLOWFILTER (Java `writeGLOWFILTER`,
    /// line 1177).
    pub fn write_glow_filter(&mut self, value: &GlowFilter) -> SwfOutputResult<()> {
        self.write_rgba(&value.glow_color)?;
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_ufixed8(value.strength)?;
        self.write_ub(1, i32::from(value.inner_glow).into())?;
        self.write_ub(1, i32::from(value.knockout).into())?;
        self.write_ub(1, i32::from(value.composite_source).into())?;
        self.write_ub(5, i64::from(value.passes))
    }

    /// Writes BEVELFILTER (Java `writeBEVELFILTER`,
    /// line 1194).
    pub fn write_bevel_filter(&mut self, value: &BevelFilter) -> SwfOutputResult<()> {
        self.write_rgba(&value.highlight_color)?;
        self.write_rgba(&value.shadow_color)?;
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_fixed(value.angle)?;
        self.write_fixed(value.distance)?;
        self.write_ufixed8(value.strength)?;
        self.write_ub(1, i32::from(value.inner_shadow).into())?;
        self.write_ub(1, i32::from(value.knockout).into())?;
        self.write_ub(1, i32::from(value.composite_source).into())?;
        self.write_ub(1, i32::from(value.on_top).into())?;
        self.write_ub(4, i64::from(value.passes))
    }

    /// Writes GRADIENTGLOWFILTER (Java
    /// `writeGRADIENTGLOWFILTER`, line 1215).
    pub fn write_gradient_glow_filter(
        &mut self,
        value: &GradientGlowFilter,
    ) -> SwfOutputResult<()> {
        self.write_ui8(i32::try_from(value.gradient_colors.len()).unwrap_or(i32::MAX))?;
        for color in &value.gradient_colors {
            self.write_rgba(color)?;
        }
        for ratio in &value.gradient_ratio {
            self.write_ui8(*ratio)?;
        }
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_fixed(value.angle)?;
        self.write_fixed(value.distance)?;
        self.write_ufixed8(value.strength)?;
        self.write_ub(1, i32::from(value.inner_shadow).into())?;
        self.write_ub(1, i32::from(value.knockout).into())?;
        self.write_ub(1, i32::from(value.composite_source).into())?;
        self.write_ub(1, i32::from(value.on_top).into())?;
        self.write_ub(4, i64::from(value.passes))
    }

    /// Writes GRADIENTBEVELFILTER (Java
    /// `writeGRADIENTBEVELFILTER`, line 1241).
    pub fn write_gradient_bevel_filter(
        &mut self,
        value: &GradientBevelFilter,
    ) -> SwfOutputResult<()> {
        self.write_ui8(i32::try_from(value.gradient_colors.len()).unwrap_or(i32::MAX))?;
        for color in &value.gradient_colors {
            self.write_rgba(color)?;
        }
        for ratio in &value.gradient_ratio {
            self.write_ui8(*ratio)?;
        }
        self.write_fixed(value.blur_x)?;
        self.write_fixed(value.blur_y)?;
        self.write_fixed(value.angle)?;
        self.write_fixed(value.distance)?;
        self.write_ufixed8(value.strength)?;
        self.write_ub(1, i32::from(value.inner_shadow).into())?;
        self.write_ub(1, i32::from(value.knockout).into())?;
        self.write_ub(1, i32::from(value.composite_source).into())?;
        self.write_ub(1, i32::from(value.on_top).into())?;
        self.write_ub(4, i64::from(value.passes))
    }

    /// Writes a filter list (Java
    /// `writeFILTERLIST`, line 1267). `None`
    /// entries (unknown ids upstream) write
    /// nothing, like the Java `null` element
    /// skipping every `instanceof` arm after the
    /// id byte — except the id itself, which the
    /// port reader dropped; documented.
    pub fn write_filter_list(&mut self, list: &[Option<Filter>]) -> SwfOutputResult<()> {
        self.write_ui8(i32::try_from(list.len()).unwrap_or(i32::MAX))?;
        for filter in list.iter().flatten() {
            self.write_filter(filter)?;
        }
        Ok(())
    }

    /// Writes one FILTER (Java `writeFILTER`,
    /// line 1280).
    pub fn write_filter(&mut self, value: &Filter) -> SwfOutputResult<()> {
        self.write_ui8(value.id())?;
        match value {
            Filter::DropShadow(f) => self.write_drop_shadow_filter(f),
            Filter::Blur(f) => self.write_blur_filter(f),
            Filter::Glow(f) => self.write_glow_filter(f),
            Filter::Bevel(f) => self.write_bevel_filter(f),
            Filter::GradientGlow(f) => self.write_gradient_glow_filter(f),
            Filter::Convolution(f) => self.write_convolution_filter(f),
            Filter::ColorMatrix(f) => self.write_color_matrix_filter(f),
            Filter::GradientBevel(f) => self.write_gradient_bevel_filter(f),
        }
    }

    /// Writes BUTTONRECORD list + terminator
    /// (Java `writeBUTTONRECORDList`, line 1315).
    pub fn write_button_record_list(
        &mut self,
        list: &[ButtonRecord],
        in_define_button2: bool,
    ) -> SwfOutputResult<()> {
        for record in list {
            self.write_button_record(record, in_define_button2)?;
        }
        self.write_ui8(0)
    }

    /// Writes BUTTONRECORD (Java
    /// `writeBUTTONRECORD`, line 1329).
    pub fn write_button_record(
        &mut self,
        value: &ButtonRecord,
        in_define_button2: bool,
    ) -> SwfOutputResult<()> {
        self.write_ub(2, i64::from(value.reserved))?;
        self.write_ub(1, i32::from(value.button_has_blend_mode).into())?;
        self.write_ub(1, i32::from(value.button_has_filter_list).into())?;
        self.write_ub(1, i32::from(value.button_state_hit_test).into())?;
        self.write_ub(1, i32::from(value.button_state_down).into())?;
        self.write_ub(1, i32::from(value.button_state_over).into())?;
        self.write_ub(1, i32::from(value.button_state_up).into())?;
        self.write_ui16(value.character_id)?;
        self.write_ui16(value.place_depth)?;
        self.write_matrix(&value.place_matrix)?;
        if in_define_button2 && let Some(cxform) = &value.color_transform {
            self.write_cxform_with_alpha(cxform)?;
        }
        if value.button_has_filter_list {
            let no_filters: &[Option<Filter>] = &[];
            let list = value.filter_list.as_deref().unwrap_or(no_filters);
            self.write_filter_list(list)?;
        }
        if value.button_has_blend_mode {
            self.write_ui8(value.blend_mode)?;
        }
        Ok(())
    }

    /// Writes BUTTONCONDACTION list (Java
    /// `writeBUTTONCONDACTIONList`, line 1357).
    pub fn write_button_cond_action_list(
        &mut self,
        list: &[ButtonCondAction],
    ) -> SwfOutputResult<()> {
        let last_index = list.len().saturating_sub(1);
        for (index, action) in list.iter().enumerate() {
            self.write_button_cond_action(action, index == last_index)?;
        }
        Ok(())
    }

    /// Writes BUTTONCONDACTION (Java
    /// `writeBUTTONCONDACTION`, line 1370). The
    /// action byte block is measured in a scratch
    /// stream like upstream, so the length word
    /// precedes the payload.
    pub fn write_button_cond_action(
        &mut self,
        value: &ButtonCondAction,
        is_last: bool,
    ) -> SwfOutputResult<()> {
        let mut scratch = Self::new(self.get_version(), self.get_charset());
        scratch.write_ub(1, i32::from(value.cond_idle_to_over_down).into())?;
        scratch.write_ub(1, i32::from(value.cond_out_down_to_idle).into())?;
        scratch.write_ub(1, i32::from(value.cond_out_down_to_over_down).into())?;
        scratch.write_ub(1, i32::from(value.cond_over_down_to_out_down).into())?;
        scratch.write_ub(1, i32::from(value.cond_over_down_to_over_up).into())?;
        scratch.write_ub(1, i32::from(value.cond_over_up_to_over_down).into())?;
        scratch.write_ub(1, i32::from(value.cond_over_up_to_iddle).into())?;
        scratch.write_ub(1, i32::from(value.cond_idle_to_over_up).into())?;
        scratch.write_ub(7, i64::from(value.cond_key_press))?;
        scratch.write_ub(1, i32::from(value.cond_over_down_to_idle).into())?;
        scratch.write_range(&value.action_bytes);
        let data = scratch.finish();
        if is_last {
            self.write_ui16(0)?;
        } else {
            self.write_ui16(i32::try_from(data.len()).unwrap_or(i32::MAX) + 2)?;
        }
        self.write_bytes(&data);
        Ok(())
    }
}
