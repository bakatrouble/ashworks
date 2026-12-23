// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters.commonshape`
//! (one module per Java file: `Point`, `ExportRectangle`,
//! `Matrix`, `SVGExporter` subset). `FillStyle`/
//! `LineStyle` svg-transform types live with the shape
//! exporter (`shape::svg_formatting`).

pub mod export_rectangle;
pub mod matrix;
pub mod matrix_parse;
pub mod point;
pub mod svg_exporter;
