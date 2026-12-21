// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `SVGShapeExporter.java`
//! (`flash/exporters/shape/SVGShapeExporter.java`): solid /
//! gradient / bitmap fill and stroke `<path>` emission over
//! `DefaultSVGShapeExporter` path accumulation (see
//! `path_data.rs`). Java builds a DOM (`SVGExporter`); this
//! port accumulates element strings with the same attribute
//! names/order and `finalizePath` semantics. Documented
//! deferrals: `Configuration.useMinimumStrokeWidth1Px`
//! (app config), color-transform application (CXFORM),
//! pattern elements collected separately from paths (Java
//! interleaves them in the group), gradient dedup never
//! hits in Java (DOM identity `equals`), so gradients
//! always append. The fill/line dispatch driver lives in
//! `export_paths.rs` (Java `ShapeExporterBase`).

use ash_print::xml::{XmlPrintOptions, element, empty_element, print_node_with_options};

use crate::flash::types::grad_record::GradRecord;
use crate::flash::types::matrix::Matrix;
use crate::flash::types::rgba::Rgba;

use super::path_data::PathDataBuilder;
use super::svg_helpers::{
    UNIT_DIVISOR, WIND_NONZERO, base64_encode, java_double, java_f32, populate_gradient,
    svg_transformation_string,
};

/// Bitmap pattern source (Java `getPattern` image fetch).
pub struct PatternImage {
    /// Encoded image bytes (Java `getConvertedImageData`).
    pub bytes: Vec<u8>,
    /// Format name for the data URI (Java `ImageFormat`).
    pub format: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
}

/// SVG shape exporter (Java `SVGShapeExporter`).
#[derive(Debug)]
pub struct SvgShapeExporter {
    /// Winding rule (Java `windingRule`).
    pub winding_rule: i32,
    /// Shape character id (Java `id`).
    pub shape_id: i32,
    /// Zoom factor (Java `zoom`).
    pub zoom: f64,
    /// Default fill color (Java `defaultColor`).
    pub default_color: Option<Rgba>,
    /// Finalized `<path>` elements (Java group children).
    pub paths: Vec<String>,
    /// Gradient defs (Java `exporter.gradients`).
    pub gradients: Vec<String>,
    /// Pattern elements (Java group children).
    pub patterns: Vec<String>,
    last_pattern_id: i32,
    path_builder: PathDataBuilder,
    // Current path element attributes in insertion order.
    attrs: Vec<(String, String)>,
    has_path: bool,
}

impl SvgShapeExporter {
    /// New exporter (Java constructor; `displayZoom`/
    /// `thicknessScale` only feed the deferred min-stroke
    /// config, so they are not stored).
    #[must_use]
    pub fn new(winding_rule: i32, shape_id: i32, zoom: f64, default_color: Option<Rgba>) -> Self {
        Self {
            winding_rule,
            shape_id,
            zoom,
            default_color,
            paths: Vec::new(),
            gradients: Vec::new(),
            patterns: Vec::new(),
            last_pattern_id: 0,
            path_builder: PathDataBuilder::new(zoom),
            attrs: Vec::new(),
            has_path: false,
        }
    }

    fn set_attr(&mut self, name: &str, value: &str) {
        if let Some(slot) = self.attrs.iter_mut().find(|(n, _)| n == name) {
            slot.1 = value.to_string();
        } else {
            self.attrs.push((name.to_string(), value.to_string()));
        }
    }

    fn remove_attr(&mut self, name: &str) {
        self.attrs.retain(|(n, _)| n != name);
    }

    // Java DefaultSVGShapeExporter.moveTo/lineTo/curveTo (delegated
    // to PathDataBuilder; see path_data.rs).
    pub(crate) fn move_to(&mut self, x: f64, y: f64) {
        self.path_builder.move_to(x, y);
    }

    pub(crate) fn line_to(&mut self, x: f64, y: f64) {
        self.path_builder.line_to(x, y);
    }

    pub(crate) fn curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        self.path_builder.curve_to(cx, cy, x, y);
    }

    // Java SVGShapeExporter.finalizePath.
    pub(crate) fn finalize_path(&mut self) {
        if self.has_path && !self.path_builder.is_empty() {
            let d = self.path_builder.finish();
            self.set_attr("d", &d);
            let options = XmlPrintOptions::standalone();
            let attr_refs: Vec<(&str, &str)> = self
                .attrs
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str()))
                .collect();
            let node = empty_element::<String>("path", &attr_refs, &options);
            let out =
                print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options)
                    .render(&ash_doc_ir::RenderOptions {
                        max_width: usize::MAX,
                        ..ash_doc_ir::RenderOptions::default()
                    });
            self.paths.push(out);
        }
        self.attrs.clear();
        self.has_path = true;
        self.path_builder.finish();
    }

    fn fill_rule(&self) -> &'static str {
        if self.winding_rule == WIND_NONZERO {
            "nonzero"
        } else {
            "evenodd"
        }
    }

    // Java SVGShapeExporter.beginFill.
    pub(crate) fn begin_fill(&mut self, color: Option<Rgba>) {
        self.finalize_path();
        let mut color = color;
        if color.is_none() {
            color = self.default_color;
        }
        self.set_attr("stroke", "none");
        if let Some(c) = color {
            let rgb = crate::flash::types::rgb::Rgb {
                red: c.red,
                green: c.green,
                blue: c.blue,
            };
            self.set_attr("fill", &rgb.to_hex_rgb());
            if c.alpha != 255 {
                let op = java_f32(c.get_alpha_float());
                self.set_attr("fill-opacity", &op);
            }
        }
        let rule = self.fill_rule().to_string();
        self.set_attr("fill-rule", &rule);
    }

    // Java SVGShapeExporter.beginGradientFill / lineGradientStyle share
    // populate + id allocation; fill variant sets fill, stroke variant
    // sets stroke (and clears stroke-opacity).
    fn gradient_id(
        &mut self,
        type_: i32,
        records: &[GradRecord],
        matrix: Option<&Matrix>,
        spread: i32,
        interp: i32,
        focal: f32,
    ) -> String {
        let grad = populate_gradient(self.zoom, type_, records, matrix, spread, interp, focal);
        let id = self.gradients.len();
        self.gradients.push(grad);
        format!("gradient{id}")
    }

    pub(crate) fn begin_gradient_fill(
        &mut self,
        type_: i32,
        records: &[GradRecord],
        matrix: Option<&Matrix>,
        spread: i32,
        interp: i32,
        focal: f32,
    ) {
        self.finalize_path();
        let gid = self.gradient_id(type_, records, matrix, spread, interp, focal);
        self.set_attr("stroke", "none");
        self.set_attr("fill", &format!("url(#{gid})"));
        let rule = self.fill_rule().to_string();
        self.set_attr("fill-rule", &rule);
    }

    pub(crate) fn line_gradient_style(
        &mut self,
        type_: i32,
        records: &[GradRecord],
        matrix: Option<&Matrix>,
        spread: i32,
        interp: i32,
        focal: f32,
    ) {
        self.remove_attr("stroke-opacity");
        let gid = self.gradient_id(type_, records, matrix, spread, interp, focal);
        self.set_attr("stroke", &format!("url(#{gid})"));
        self.set_attr("fill", "none");
    }

    fn get_pattern(
        &mut self,
        img: &PatternImage,
        matrix: Option<&Matrix>,
        smoothed: bool,
    ) -> String {
        self.last_pattern_id += 1;
        let pattern_id = format!("PatternID_{}_{}", self.shape_id, self.last_pattern_id);
        let options = XmlPrintOptions::standalone();
        let mut spaced = options.clone();
        spaced.empty_element_space = true;
        let width = img.width.to_string();
        let height = img.height.to_string();
        let mut pattern_attrs: Vec<(String, String)> = vec![
            ("id".to_string(), pattern_id.clone()),
            ("patternUnits".to_string(), "userSpaceOnUse".to_string()),
            ("overflow".to_string(), "visible".to_string()),
            ("width".to_string(), width.clone()),
            ("height".to_string(), height.clone()),
            ("viewBox".to_string(), format!("0 0 {width} {height}")),
        ];
        if let Some(m) = matrix {
            let t =
                svg_transformation_string(m, UNIT_DIVISOR / self.zoom, UNIT_DIVISOR / self.zoom);
            pattern_attrs.push(("patternTransform".to_string(), t));
        }
        let pattern_refs: Vec<(&str, &str)> = pattern_attrs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let href = format!(
            "data:image/{};base64,{}",
            img.format,
            base64_encode(&img.bytes)
        );
        let style = if smoothed {
            "image-rendering:optimizeQuality"
        } else {
            "image-rendering:optimizeSpeed; image-rendering:pixelated"
        };
        let image = empty_element::<String>(
            "image",
            &[
                ("width", width.as_str()),
                ("height", height.as_str()),
                ("xlink:href", href.as_str()),
                ("style", style),
            ],
            &spaced,
        );
        let node = element("pattern", &pattern_refs, vec![image], &options);
        let p = print_node_with_options(&node, &|_: &String| ash_doc_ir::Doc::empty(), &options)
            .render(&ash_doc_ir::RenderOptions {
                max_width: usize::MAX,
                ..ash_doc_ir::RenderOptions::default()
            });
        self.patterns.push(p);
        pattern_id
    }

    pub(crate) fn begin_bitmap_fill(
        &mut self,
        bitmap_id: i32,
        matrix: Option<&Matrix>,
        repeat: bool,
        smooth: bool,
        resolver: &mut dyn FnMut(i32) -> Option<PatternImage>,
    ) {
        self.finalize_path();
        let _ = repeat;
        if let Some(img) = resolver(bitmap_id) {
            let pid = self.get_pattern(&img, matrix, smooth);
            self.set_attr("stroke", "none");
            self.set_attr("fill", &format!("url(#{pid})"));
        } else {
            self.set_attr("stroke", "none");
            self.set_attr("fill", "#ff0000");
        }
        let rule = self.fill_rule().to_string();
        self.set_attr("fill-rule", &rule);
    }

    pub(crate) fn line_bitmap_style(
        &mut self,
        bitmap_id: i32,
        matrix: Option<&Matrix>,
        smooth: bool,
        resolver: &mut dyn FnMut(i32) -> Option<PatternImage>,
    ) {
        self.set_attr("ffdec:stroke-bitmapId", &bitmap_id.to_string());
        if let Some(img) = resolver(bitmap_id) {
            let pid = self.get_pattern(&img, matrix, smooth);
            self.set_attr("stroke", &format!("url(#{pid})"));
        } else {
            self.set_attr("stroke", "#ff0000");
        }
    }

    // Java SVGShapeExporter.lineStyle (min-stroke config deferred).
    pub(crate) fn line_style(
        &mut self,
        thickness: f64,
        color: Option<Rgba>,
        scale_mode: &str,
        start_caps: i32,
        joints: i32,
        miter_limit: f32,
    ) {
        self.finalize_path();
        let thickness = thickness * self.zoom / UNIT_DIVISOR;
        self.set_attr("fill", "none");
        if let Some(c) = color {
            let rgb = crate::flash::types::rgb::Rgb {
                red: c.red,
                green: c.green,
                blue: c.blue,
            };
            self.set_attr("stroke", &rgb.to_hex_rgb());
            if c.alpha != 255 {
                let op = java_f32(c.get_alpha_float());
                self.set_attr("stroke-opacity", &op);
            }
        }
        self.set_attr("stroke-width", &java_double(thickness));
        let cap = match start_caps {
            crate::flash::types::line_style2::LineStyle2::NO_CAP => "butt",
            crate::flash::types::line_style2::LineStyle2::SQUARE_CAP => "square",
            _ => "round",
        };
        self.set_attr("stroke-linecap", cap);
        match joints {
            crate::flash::types::line_style2::LineStyle2::BEVEL_JOIN => {
                self.set_attr("stroke-linejoin", "bevel");
            }
            crate::flash::types::line_style2::LineStyle2::ROUND_JOIN => {
                self.set_attr("stroke-linejoin", "round");
            }
            _ => {
                self.set_attr("stroke-linejoin", "miter-clip");
                if miter_limit >= 1.0 {
                    self.set_attr("stroke-miterlimit", &java_double(f64::from(miter_limit)));
                }
            }
        }
        if scale_mode == "NONE" {
            self.set_attr("vector-effect", "non-scaling-stroke");
        }
    }

    pub(crate) fn end_fill(&mut self) {
        self.finalize_path();
    }

    pub(crate) fn end_lines(&mut self, close: bool) {
        if close {
            self.path_builder.push_z();
        }
        self.finalize_path();
    }
}
