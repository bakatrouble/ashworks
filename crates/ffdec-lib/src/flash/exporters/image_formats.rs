// SPDX-License-Identifier: LGPL-3.0-or-later
//! Image format + encoding (defined in
//! `ffdec-swf::types::image_format`); re-exported
//! here for the existing path.

pub use ffdec_swf::types::image_format::{ImageFormat, encode_image, sniff_jpeg};
