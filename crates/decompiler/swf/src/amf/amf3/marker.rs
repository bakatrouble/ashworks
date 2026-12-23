// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of
//! `com.jpexs.decompiler.flash.amf.amf3.Marker`
//! (AMF3 marker constants).

/// Undefined marker (Java `Marker.UNDEFINED`).
pub const UNDEFINED: u8 = 0x00;
/// Null marker (Java `Marker.NULL`).
pub const NULL: u8 = 0x01;
/// False marker (Java `Marker.FALSE`).
pub const FALSE: u8 = 0x02;
/// True marker (Java `Marker.TRUE`).
pub const TRUE: u8 = 0x03;
/// Integer marker (Java `Marker.INTEGER`).
pub const INTEGER: u8 = 0x04;
/// Double marker (Java `Marker.DOUBLE`).
pub const DOUBLE: u8 = 0x05;
/// String marker (Java `Marker.STRING`).
pub const STRING: u8 = 0x06;
/// XML document marker (Java `Marker.XML_DOC`).
pub const XML_DOC: u8 = 0x07;
/// Date marker (Java `Marker.DATE`).
pub const DATE: u8 = 0x08;
/// Array marker (Java `Marker.ARRAY`).
pub const ARRAY: u8 = 0x09;
/// Object marker (Java `Marker.OBJECT`).
pub const OBJECT: u8 = 0x0A;
/// XML marker (Java `Marker.XML`).
pub const XML: u8 = 0x0B;
/// Byte array marker (Java `Marker.BYTE_ARRAY`).
pub const BYTE_ARRAY: u8 = 0x0C;
/// Vector of integers marker (Java `Marker.VECTOR_INT`).
pub const VECTOR_INT: u8 = 0x0D;
/// Vector of unsigned integers marker (Java `Marker.VECTOR_UINT`).
pub const VECTOR_UINT: u8 = 0x0E;
/// Vector of doubles marker (Java `Marker.VECTOR_DOUBLE`).
pub const VECTOR_DOUBLE: u8 = 0x0F;
/// Vector of objects marker (Java `Marker.VECTOR_OBJECT`).
pub const VECTOR_OBJECT: u8 = 0x10;
/// Dictionary marker (Java `Marker.DICTIONARY`).
pub const DICTIONARY: u8 = 0x11;
