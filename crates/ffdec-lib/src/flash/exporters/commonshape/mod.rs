// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters.commonshape`
//! (one module per Java file: `Point`, `ExportRectangle`,
//! `Matrix`, `SVGExporter`). The `SVGExporter` DOM document
//! assembly lands in a follow-up slice; `FillStyle`/
//! `LineStyle` svg-transform types live with the shape
//! exporter (`shape::svg_helpers`).

pub mod export_rectangle;
pub mod matrix;
pub mod matrix_parse;
pub mod point;
