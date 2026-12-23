// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `com.jpexs.decompiler.flash.types.text.format`.

pub mod control_text_format_record;
pub mod end_text_format_record;
pub mod text_format_record;
pub mod text_text_format_record;

pub use control_text_format_record::ControlTextFormatRecord;
pub use end_text_format_record::EndTextFormatRecord;
pub use text_format_record::TextFormatRecord;
pub use text_text_format_record::TextTextFormatRecord;
