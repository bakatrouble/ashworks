// SPDX-License-Identifier: LGPL-3.0-or-later
//! `ffdec-swf`: the SWF container leaf layer of
//! the FFDec port (Java `com.jpexs.decompiler.flash`
//! container classes plus the crate-root leaf
//! modules): SWF/SWF-stream models, tags, types,
//! timeline, packers, Harman, AMF and its exporter,
//! math, and the numeric/string leaf helpers.
//! Depends on no other ffdec crate.

pub mod amf;
pub mod amf_importer;
pub mod app_resources;
pub mod dotted_chain;
pub mod end_of_stream_exception;
pub mod exporters;
pub mod fast_hasher;
pub mod harman;
pub mod helpers;
pub mod identifiers;
pub mod math;
pub mod numconv;
pub mod packers;
pub mod parse_exception;
pub mod swf;
pub mod swf_compression;
pub mod swf_header;
pub mod swf_input_stream;
pub mod swf_open_exception;
pub mod swf_output_stream;
pub mod tags;
pub mod timeline;
pub mod types;
pub mod value_too_large_exception;
