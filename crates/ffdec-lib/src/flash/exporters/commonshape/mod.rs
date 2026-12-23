// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.exporters.commonshape`
//! (one module per Java file: `Point`, `ExportRectangle`,
//! `Matrix`, `SVGExporter` subset). `FillStyle`/
//! `LineStyle` svg-transform types live with the shape
//! exporter (`shape::svg_formatting`).

/// Point/ExportRectangle/Matrix geometry (defined in
/// `flash::math::{point,export_rectangle,matrix}`, the math
/// leaf below the exporters); re-exported here for the
/// existing `commonshape::` paths.
pub use crate::flash::math::export_rectangle;
pub use crate::flash::math::matrix;
pub use crate::flash::math::point;
pub mod matrix_parse;
pub mod svg_exporter;
