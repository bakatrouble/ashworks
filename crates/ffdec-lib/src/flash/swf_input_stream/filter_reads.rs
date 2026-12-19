// SPDX-License-Identifier: LGPL-3.0-or-later
//! FILTER readers of `SWFInputStream` (layout
//! split): `readFILTERLIST`, `readFILTER` and the
//! eight concrete filter readers, ported
//! statement-for-statement. Unknown filter ids
//! yield `None` (Java `null`, payload unread).

use crate::flash::end_of_stream_exception::EndOfStreamException;
use crate::flash::types::filters::bevel_filter::BevelFilter;
use crate::flash::types::filters::blur_filter::BlurFilter;
use crate::flash::types::filters::color_matrix_filter::ColorMatrixFilter;
use crate::flash::types::filters::convolution_filter::ConvolutionFilter;
use crate::flash::types::filters::drop_shadow_filter::DropShadowFilter;
use crate::flash::types::filters::filter::Filter;
use crate::flash::types::filters::glow_filter::GlowFilter;
use crate::flash::types::filters::gradient_bevel_filter::GradientBevelFilter;
use crate::flash::types::filters::gradient_glow_filter::GradientGlowFilter;
use crate::flash::types::rgba::Rgba;

use super::SwfInputStream;

impl SwfInputStream<'_> {
    /// Reads a FILTERLIST (Java `readFILTERLIST`):
    /// UI8 count followed by that many filters
    /// (Java null entries preserved as `None`).
    pub fn read_filter_list(&mut self) -> Result<Vec<Option<Filter>>, EndOfStreamException> {
        let count = self.read_ui8()?;
        let mut ret: Vec<Option<Filter>> = Vec::new();
        for _ in 0..count {
            ret.push(self.read_filter()?);
        }
        Ok(ret)
    }

    /// Reads one FILTER (Java `readFILTER`).
    pub fn read_filter(&mut self) -> Result<Option<Filter>, EndOfStreamException> {
        let filter_id = self.read_ui8()?;
        let ret = match filter_id {
            0 => Some(Filter::DropShadow(self.read_drop_shadow_filter()?)),
            1 => Some(Filter::Blur(self.read_blur_filter()?)),
            2 => Some(Filter::Glow(self.read_glow_filter()?)),
            3 => Some(Filter::Bevel(self.read_bevel_filter()?)),
            4 => Some(Filter::GradientGlow(self.read_gradient_glow_filter()?)),
            5 => Some(Filter::Convolution(self.read_convolution_filter()?)),
            6 => Some(Filter::ColorMatrix(self.read_color_matrix_filter()?)),
            7 => Some(Filter::GradientBevel(self.read_gradient_bevel_filter()?)),
            _ => None,
        };
        Ok(ret)
    }

    /// Reads one DROPSHADOWFILTER (Java
    /// `readDROPSHADOWFILTER`).
    pub fn read_drop_shadow_filter(&mut self) -> Result<DropShadowFilter, EndOfStreamException> {
        let mut ret = DropShadowFilter::new();
        ret.drop_shadow_color = self.read_rgba()?;
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.angle = self.read_fixed()?;
        ret.distance = self.read_fixed()?;
        ret.strength = self.read_ufixed8()?;
        ret.inner_shadow = self.read_ub(1)? == 1;
        ret.knockout = self.read_ub(1)? == 1;
        ret.composite_source = self.read_ub(1)? == 1;
        ret.passes = self.read_ub_filter_count(5)?;
        Ok(ret)
    }

    /// Reads one BLURFILTER (Java `readBLURFILTER`).
    pub fn read_blur_filter(&mut self) -> Result<BlurFilter, EndOfStreamException> {
        let mut ret = BlurFilter::new();
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.passes = self.read_ub_filter_count(5)?;
        ret.reserved = self.read_ub_filter_count(3)?;
        Ok(ret)
    }

    /// Reads one GLOWFILTER (Java `readGLOWFILTER`).
    pub fn read_glow_filter(&mut self) -> Result<GlowFilter, EndOfStreamException> {
        let mut ret = GlowFilter::new();
        ret.glow_color = self.read_rgba()?;
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.strength = self.read_ufixed8()?;
        ret.inner_glow = self.read_ub(1)? == 1;
        ret.knockout = self.read_ub(1)? == 1;
        ret.composite_source = self.read_ub(1)? == 1;
        ret.passes = self.read_ub_filter_count(5)?;
        Ok(ret)
    }

    /// Reads one BEVELFILTER (Java `readBEVELFILTER`;
    /// highlight color first, as upstream).
    pub fn read_bevel_filter(&mut self) -> Result<BevelFilter, EndOfStreamException> {
        let mut ret = BevelFilter::new();
        ret.highlight_color = self.read_rgba()?;
        ret.shadow_color = self.read_rgba()?;
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.angle = self.read_fixed()?;
        ret.distance = self.read_fixed()?;
        ret.strength = self.read_ufixed8()?;
        ret.inner_shadow = self.read_ub(1)? == 1;
        ret.knockout = self.read_ub(1)? == 1;
        ret.composite_source = self.read_ub(1)? == 1;
        ret.on_top = self.read_ub(1)? == 1;
        ret.passes = self.read_ub_filter_count(4)?;
        Ok(ret)
    }

    /// Reads one GRADIENTGLOWFILTER (Java
    /// `readGRADIENTGLOWFILTER`).
    pub fn read_gradient_glow_filter(
        &mut self,
    ) -> Result<GradientGlowFilter, EndOfStreamException> {
        let mut ret = GradientGlowFilter::new();
        let (colors, ratios) = self.read_gradient_colors_ratios()?;
        ret.gradient_colors = colors;
        ret.gradient_ratio = ratios;
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.angle = self.read_fixed()?;
        ret.distance = self.read_fixed()?;
        ret.strength = self.read_ufixed8()?;
        ret.inner_shadow = self.read_ub(1)? == 1;
        ret.knockout = self.read_ub(1)? == 1;
        ret.composite_source = self.read_ub(1)? == 1;
        ret.on_top = self.read_ub(1)? == 1;
        ret.passes = self.read_ub_filter_count(4)?;
        Ok(ret)
    }

    /// Reads one GRADIENTBEVELFILTER (Java
    /// `readGRADIENTBEVELFILTER`).
    pub fn read_gradient_bevel_filter(
        &mut self,
    ) -> Result<GradientBevelFilter, EndOfStreamException> {
        let mut ret = GradientBevelFilter::new();
        let (colors, ratios) = self.read_gradient_colors_ratios()?;
        ret.gradient_colors = colors;
        ret.gradient_ratio = ratios;
        ret.blur_x = self.read_fixed()?;
        ret.blur_y = self.read_fixed()?;
        ret.angle = self.read_fixed()?;
        ret.distance = self.read_fixed()?;
        ret.strength = self.read_ufixed8()?;
        ret.inner_shadow = self.read_ub(1)? == 1;
        ret.knockout = self.read_ub(1)? == 1;
        ret.composite_source = self.read_ub(1)? == 1;
        ret.on_top = self.read_ub(1)? == 1;
        ret.passes = self.read_ub_filter_count(4)?;
        Ok(ret)
    }

    /// Reads one CONVOLUTIONFILTER (Java
    /// `readCONVOLUTIONFILTER`).
    pub fn read_convolution_filter(&mut self) -> Result<ConvolutionFilter, EndOfStreamException> {
        let mut ret = ConvolutionFilter::new();
        ret.matrix_x = self.read_ui8()?;
        ret.matrix_y = self.read_ui8()?;
        ret.divisor = self.read_float()?;
        ret.bias = self.read_float()?;
        let count = (ret.matrix_x * ret.matrix_y).max(0);
        let mut matrix: Vec<f32> = Vec::new();
        for _ in 0..count {
            matrix.push(self.read_float()?);
        }
        ret.matrix = matrix;
        ret.default_color = self.read_rgba()?;
        ret.reserved = self.read_ub_filter_count(6)?;
        ret.clamp = self.read_ub(1)? == 1;
        ret.preserve_alpha = self.read_ub(1)? == 1;
        Ok(ret)
    }

    /// Reads one COLORMATRIXFILTER (Java
    /// `readCOLORMATRIXFILTER`: 20 FLOAT cells).
    pub fn read_color_matrix_filter(&mut self) -> Result<ColorMatrixFilter, EndOfStreamException> {
        let mut ret = ColorMatrixFilter::new();
        let mut matrix: Vec<f32> = Vec::new();
        for _ in 0..20 {
            matrix.push(self.read_float()?);
        }
        ret.matrix = matrix;
        Ok(ret)
    }

    /// Gradient colors + ratios (shared prefix of
    /// the gradient filter readers).
    fn read_gradient_colors_ratios(
        &mut self,
    ) -> Result<(Vec<Rgba>, Vec<i32>), EndOfStreamException> {
        let num_colors = self.read_ui8()?;
        let mut colors: Vec<Rgba> = Vec::new();
        for _ in 0..num_colors {
            colors.push(self.read_rgba()?);
        }
        let mut ratios: Vec<i32> = Vec::new();
        for _ in 0..num_colors {
            ratios.push(self.read_ui8()?);
        }
        Ok((colors, ratios))
    }

    /// UB count cast to int (Java `(int) readUB`).
    fn read_ub_filter_count(&mut self, n_bits: i32) -> Result<i32, EndOfStreamException> {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "Java (int) cast of the small UB long (always fits)"
        )]
        Ok(self.read_ub(n_bits)? as i32)
    }
}
