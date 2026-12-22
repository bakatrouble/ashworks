// SPDX-License-Identifier: LGPL-3.0-or-later
//! Ports of FFDec's `Amf3InputStreamTest` and
//! `Amf3OutputStreamTest` (TestNG → Rust tests), using the
//! generated fixtures from FFDec's `testdata/amf3/generated/`
//! copied beside this file.

use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::amf::amf3::Amf3Value;
use ffdec_lib::flash::amf::amf3::amf3_input_stream::Amf3ReadResult;
use ffdec_lib::flash::amf::amf3::amf3_input_stream::{Amf3InputStream, Amf3ReadError};
use ffdec_lib::flash::amf::amf3::amf3_output_stream::{Amf3OutputStream, Amf3WriteError};
use ffdec_lib::flash::amf::amf3::amf3_value::Amf3Value as Amf3TextValue;
use ffdec_lib::flash::amf::amf3::list_map::ListMap;
use ffdec_lib::flash::amf::amf3::object_type_serialize_handler::{
    ObjectTypeSerializeHandler, Serializers,
};
use ffdec_lib::flash::amf::amf3::types::byte_array_type::ByteArrayType;
use ffdec_lib::flash::exporters::amf::amf3::amf_to_string;
use ffdec_lib::flash::importers::amf::amf3::{ImportedValue, string_to_amf};
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::swf_output_stream::SwfOutputStream;

const ALL: &[u8] = include_bytes!("amf3_testdata/all.bin");
const CUSTOM: &[u8] = include_bytes!("amf3_testdata/custom.bin");
const NOSERIALIZER_ARRAY_ASSOCIATIVE: &[u8] =
    include_bytes!("amf3_testdata/noserializer_array_associative.bin");
const NOSERIALIZER_ARRAY_DENSE: &[u8] =
    include_bytes!("amf3_testdata/noserializer_array_dense.bin");
const NOSERIALIZER_DICTIONARY_KEY: &[u8] =
    include_bytes!("amf3_testdata/noserializer_dictionary_key.bin");
const NOSERIALIZER_DICTIONARY_VALUE: &[u8] =
    include_bytes!("amf3_testdata/noserializer_dictionary_value.bin");
const NOSERIALIZER_OBJECT_DYNAMIC: &[u8] =
    include_bytes!("amf3_testdata/noserializer_object_dynamic.bin");
const NOSERIALIZER_OBJECT_SEALED: &[u8] =
    include_bytes!("amf3_testdata/noserializer_object_sealed.bin");
const NOSERIALIZER_VECTOR: &[u8] = include_bytes!("amf3_testdata/noserializer_vector.bin");
const SIMPLE: &[u8] = include_bytes!("amf3_testdata/simple.bin");

/// Port of the test `CustomClass` handler
/// (`Amf3InputStreamTest.java:47-66` read side,
/// `Amf3OutputStreamTest.java:51-65` write side).
struct CustomClassHandler;

impl ObjectTypeSerializeHandler for CustomClassHandler {
    fn read_object(
        &self,
        _class_name: &str,
        input: &mut Amf3InputStream<'_>,
    ) -> Amf3ReadResult<ListMap<String, Amf3Value>> {
        let mut members: ListMap<String, Amf3Value> = ListMap::new();
        let val8 = i64::from(input.read().unwrap_or(0));
        members.put("val8".to_string(), Amf3Value::Int(val8));
        let b1 = i64::from(input.read().unwrap_or(0));
        let b2 = i64::from(input.read().unwrap_or(0));
        let b3 = i64::from(input.read().unwrap_or(0));
        let b4 = i64::from(input.read().unwrap_or(0));
        let val32 = (b1 << 24) + (b2 << 16) + (b3 << 8) + b4;
        members.put("val32".to_string(), Amf3Value::Int(val32));
        Ok(members)
    }

    fn write_object(
        &self,
        members: &ListMap<String, Amf3Value>,
        out: &mut Vec<u8>,
    ) -> Result<(), Amf3WriteError> {
        let val8 = match members.get(&"val8".to_string()) {
            Some(Amf3Value::Int(value)) => *value,
            _ => 0,
        };
        out.push(u8::try_from(val8 & 0xff).unwrap_or(0));
        let val32 = match members.get(&"val32".to_string()) {
            Some(Amf3Value::Int(value)) => *value,
            _ => 0,
        };
        out.push(u8::try_from((val32 >> 24) & 0xff).unwrap_or(0));
        out.push(u8::try_from((val32 >> 16) & 0xff).unwrap_or(0));
        out.push(u8::try_from((val32 >> 8) & 0xff).unwrap_or(0));
        out.push(u8::try_from(val32 & 0xff).unwrap_or(0));
        Ok(())
    }
}

fn get_serializers() -> Serializers {
    let mut serializers: Serializers = HashMap::new();
    serializers.insert(
        "CustomClass".to_string(),
        Rc::new(CustomClassHandler) as Rc<dyn ObjectTypeSerializeHandler>,
    );
    serializers
}

fn incomplete_kind(error: &Amf3ReadError) -> &'static str {
    match error
        .as_no_serializer()
        .and_then(|e| e.get_incomplete_data().as_ref())
    {
        Some(Amf3Value::Object(_)) => "ObjectType",
        Some(Amf3Value::Array(_)) => "ArrayType",
        Some(Amf3Value::VectorObject(_)) => "VectorObjectType",
        Some(Amf3Value::Dictionary(_)) => "DictionaryType",
        Some(_) => "other",
        None => "none",
    }
}

#[test]
fn test_read_object() {
    let mut input = Amf3InputStream::new(ALL);
    let value = input.read_value().expect("all.bin reads");
    assert!(matches!(value, Amf3Value::Object(_)));
    assert_eq!(input.available(), 0);
}

#[test]
fn test_read_simple() {
    let mut input = Amf3InputStream::new(SIMPLE);
    let value = input.read_value().expect("simple.bin reads");
    assert_eq!(input.available(), 0);
    let _ = value;
}

#[test]
fn test_read_custom_serialized_needs_serializer() {
    let mut input = Amf3InputStream::new(CUSTOM);
    let error = input.read_value().expect_err("needs deserializer");
    assert!(error.as_no_serializer().is_some());
}

#[test]
fn test_read_custom_serialized() {
    let mut input = Amf3InputStream::new(CUSTOM);
    let value = input
        .read_value_with_serializers(&get_serializers())
        .expect("custom.bin reads with handler");
    let Amf3Value::Object(object) = &value else {
        panic!("expected ObjectType, got {value:?}");
    };
    let borrowed = object.borrow();
    let Some(Amf3Value::Object(custom)) = borrowed.get_dynamic_member("member2") else {
        panic!("member2 is not an ObjectType");
    };
    let custom = custom.borrow();
    assert!(custom.is_serialized());
    assert_eq!(custom.get_class_name(), "CustomClass");
    let members = custom.get_serialized_members();
    assert_eq!(members.size(), 2);
    assert_eq!(
        custom.get_serialized_data(),
        Some(&[0x7f, 0xff, 0xff, 0xf6, 0x3c][..])
    );
}

#[test]
fn test_no_serializer_handling_in_object_dynamic_prop() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_OBJECT_DYNAMIC);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "ObjectType");
}

#[test]
fn test_no_serializer_handling_in_array_dense() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_ARRAY_DENSE);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "ArrayType");
}

#[test]
fn test_no_serializer_handling_in_array_associative() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_ARRAY_ASSOCIATIVE);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "ArrayType");
}

#[test]
fn test_no_serializer_handling_in_vector() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_VECTOR);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "VectorObjectType");
}

#[test]
fn test_no_serializer_handling_in_dictionary_values() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_DICTIONARY_VALUE);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "DictionaryType");
}

#[test]
fn test_no_serializer_handling_in_dictionary_keys() {
    let mut input = Amf3InputStream::new(NOSERIALIZER_DICTIONARY_KEY);
    let error = input.read_value().expect_err("NSE expected");
    assert_eq!(incomplete_kind(&error), "DictionaryType");
}

#[test]
fn test_unsupported_marker() {
    let mut input = Amf3InputStream::new(&[100]);
    let error = input.read_value().expect_err("unsupported marker");
    match &error {
        Amf3ReadError::Unsupported(unsupported) => {
            assert_eq!(unsupported.get_marker(), Some(100));
        }
        other => panic!("expected Unsupported, got {other}"),
    }
}

#[test]
fn test_read_utf8_vr() {
    // Port of testReadStringFromShortReadingStream's payload:
    // U29S value 7 = length 3 with no-reference flag.
    let mut input = Amf3InputStream::new(&[7, b'a', b'b', b'c']);
    let mut string_table: Vec<String> = Vec::new();
    assert_eq!(input.read_utf8_vr(&mut string_table).expect("vr"), "abc");
    assert_eq!(string_table, vec!["abc".to_string()]);
}

#[test]
fn test_recompile_round_trip_byte_exact() {
    let serializers = get_serializers();
    let fixtures: &[(&str, &[u8])] = &[
        ("all.bin", ALL),
        ("custom.bin", CUSTOM),
        (
            "noserializer_array_associative.bin",
            NOSERIALIZER_ARRAY_ASSOCIATIVE,
        ),
        ("noserializer_array_dense.bin", NOSERIALIZER_ARRAY_DENSE),
        (
            "noserializer_dictionary_key.bin",
            NOSERIALIZER_DICTIONARY_KEY,
        ),
        (
            "noserializer_dictionary_value.bin",
            NOSERIALIZER_DICTIONARY_VALUE,
        ),
        (
            "noserializer_object_dynamic.bin",
            NOSERIALIZER_OBJECT_DYNAMIC,
        ),
        ("noserializer_object_sealed.bin", NOSERIALIZER_OBJECT_SEALED),
        ("noserializer_vector.bin", NOSERIALIZER_VECTOR),
    ];
    for (name, original) in fixtures {
        let mut input = Amf3InputStream::new(original);
        let value = input
            .read_value_with_serializers(&serializers)
            .unwrap_or_else(|error| panic!("{name}: read failed: {error}"));
        let mut output = Amf3OutputStream::new();
        output
            .write_value_with_serializers(&value, &serializers)
            .unwrap_or_else(|error| panic!("{name}: write failed: {error}"));
        assert_eq!(output.bytes(), *original, "{name}: recompiled bytes differ");
    }
}

#[test]
fn test_importer_round_trip() {
    // Port of Amf3ImporterTest.testRecompile: export → import
    // → export must reproduce the exported text exactly.
    let serializers = get_serializers();
    let mut input = Amf3InputStream::new(ALL);
    let value = input
        .read_value_with_serializers(&serializers)
        .expect("all.bin reads");
    let exported1 = amf_to_string(&value);
    let imported = string_to_amf(&exported1).expect("exported text imports");
    let ImportedValue::Amf(imported_value) = imported else {
        panic!("expected converted AMF value, got {imported:?}");
    };
    let exported2 = amf_to_string(&imported_value);
    assert_eq!(exported2, exported1);
}

#[test]
fn test_swf_stream_amf3_round_trip() {
    // SWFInputStream.readAmf3Object + SWFOutputStream.
    // writeAmf3Object over a fixture.
    let mut input = SwfInputStream::new(SIMPLE);
    let wrapped = input.read_amf3_object().expect("reads via SwfInputStream");
    assert_eq!(input.available(), 0);
    let mut output = SwfOutputStream::new(10, "UTF-8");
    output
        .write_amf3_object(&wrapped)
        .expect("writes via SwfOutputStream");
    assert_eq!(output.finish(), SIMPLE.to_vec());
}

#[test]
fn test_amf3_value_wrapper_validation() {
    // ByteArrayType is invalid in Java (no Amf3ValueType).
    let byte_array =
        Amf3Value::ByteArray(Rc::new(std::cell::RefCell::new(ByteArrayType::new(vec![
            1, 2, 3,
        ]))));
    assert!(Amf3TextValue::with_value(Some(&byte_array)).is_err());
    assert!(Amf3TextValue::is_value_valid(Some(&Amf3Value::Int(1))));
    assert!(Amf3TextValue::is_value_valid(None));

    // Parse failures surface as BasicType.UNKNOWN (Java).
    let mut wrapped = Amf3TextValue::new();
    wrapped.set_data("{{{ garbage".to_string());
    assert_eq!(
        wrapped.get_value(),
        ImportedValue::Amf(Amf3Value::unknown())
    );

    // Empty text parses to EOF symbol → parse error → UNKNOWN.
    let empty = Amf3TextValue::new();
    assert_eq!(empty.get_value(), ImportedValue::Amf(Amf3Value::unknown()));
}

#[test]
fn test_importer_small_values() {
    assert_eq!(
        string_to_amf("42").expect("int"),
        ImportedValue::Amf(Amf3Value::Int(42))
    );
    assert_eq!(
        string_to_amf("\"hi\"").expect("string"),
        ImportedValue::Amf(Amf3Value::Str("hi".to_string()))
    );
    assert_eq!(
        string_to_amf("3.5").expect("double"),
        ImportedValue::Amf(Amf3Value::Double(3.5))
    );
    assert_eq!(
        string_to_amf("null").expect("null"),
        ImportedValue::Amf(Amf3Value::null())
    );
    assert_eq!(
        string_to_amf("undefined").expect("undefined"),
        ImportedValue::Amf(Amf3Value::undefined())
    );
    // Hex and octal integer literals (amf.flex rules).
    assert_eq!(
        string_to_amf("0x1F").expect("hex"),
        ImportedValue::Amf(Amf3Value::Int(31))
    );
    assert_eq!(
        string_to_amf("010").expect("octal"),
        ImportedValue::Amf(Amf3Value::Int(8))
    );
}
