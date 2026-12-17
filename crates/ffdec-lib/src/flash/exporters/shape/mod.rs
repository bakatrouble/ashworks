// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters.shape`
//! (one module per Java file; the AWT `BitmapExporter` /
//! `CanvasShapeExporter` / `AS3ShapeExporter` /
//! `XamlShapeExporter` raster/codegen variants are not
//! ported — see the file map in
//! `docs/workflow/ffdec-lib-port.md`).

pub mod edge_map;
pub mod export_line_style;
pub mod export_paths;
pub mod i_edge;
pub mod path_data;
pub mod shape_export_data;
pub mod svg_helpers;
pub mod svg_shape_exporter;
