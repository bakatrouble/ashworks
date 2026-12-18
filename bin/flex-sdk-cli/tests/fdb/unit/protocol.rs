use flex_sdk_cli::fdb::protocol::ids;
use flex_sdk_cli::fdb::protocol::{
    Message, PayloadReader, PayloadWriter, decode_file, decode_line, encode_location, in_type_name,
    out_type_name, read_message, write_message,
};

#[test]
fn framing_round_trip() {
    let mut buffer: Vec<u8> = Vec::new();
    let mut payload = PayloadWriter::new(4);
    payload.dword(0xdead_beef);
    payload.string("hello");
    let message = Message {
        command: ids::IN_TRACE,
        payload: payload.into_bytes(),
    };
    write_message(&mut buffer, &message).expect("write");
    // u32le size | u32le command | payload
    assert_eq!(
        u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as usize,
        message.payload.len()
    );
    assert_eq!(
        u32::from_le_bytes([buffer[4], buffer[5], buffer[6], buffer[7]]),
        ids::IN_TRACE
    );
    let mut cursor = std::io::Cursor::new(buffer);
    let back = read_message(&mut cursor).expect("read");
    assert_eq!(back, message);
}

#[test]
fn payload_primitives_round_trip() {
    let mut writer = PayloadWriter::new(8);
    writer.byte(0x7f);
    writer.word(0x1234);
    writer.dword(0x89ab_cdef);
    writer.long(0x0123_4567_89ab_cdef);
    writer.ptr(0xfedc_ba98_7654_3210);
    writer.string("héllo");
    let bytes = writer.into_bytes();
    let mut reader = PayloadReader::new(&bytes, 8);
    assert_eq!(reader.byte().expect("byte"), 0x7f);
    assert_eq!(reader.word().expect("word"), 0x1234);
    assert_eq!(reader.dword().expect("dword"), 0x89ab_cdef);
    assert_eq!(reader.long().expect("long"), 0x0123_4567_89ab_cdef);
    assert_eq!(reader.ptr().expect("ptr"), 0xfedc_ba98_7654_3210);
    assert_eq!(reader.string().expect("string"), "héllo");
    assert_eq!(reader.remaining(), 0);
}

#[test]
fn ptr_size_four_truncates_to_dword() {
    let mut writer = PayloadWriter::new(4);
    writer.ptr(0x1_0000_0005);
    let bytes = writer.into_bytes();
    assert_eq!(bytes.len(), 4);
    let mut reader = PayloadReader::new(&bytes, 4);
    assert_eq!(reader.ptr().expect("ptr"), 5);
}

#[test]
fn payload_underflow_and_unterminated_string_error() {
    let mut reader = PayloadReader::new(&[1, 2], 4);
    assert!(reader.dword().is_err());
    let mut reader = PayloadReader::new(b"no terminator", 4);
    assert!(reader.string().is_err());
}

#[test]
fn location_codec() {
    assert_eq!(encode_location(3, 29), 0x001d_0003);
    assert_eq!(decode_file(0x001d_0003), 3);
    assert_eq!(decode_line(0x001d_0003), 29);
    assert_eq!(encode_location(0x1_0003, 0x1_001d), 0x001d_0003);
}

#[test]
fn type_names_cover_tables_and_unknowns() {
    assert_eq!(in_type_name(ids::IN_BREAK_AT_EXT), "InBreakAtExt");
    assert_eq!(
        in_type_name(ids::IN_REMOVE_EXCEPTION_BREAKPOINT),
        "InRemoveExceptionBreakpoint"
    );
    assert_eq!(in_type_name(999), "InUnknown(999)");
    assert_eq!(out_type_name(ids::OUT_SET_SQUELCH), "OutSetSquelch");
    assert_eq!(
        out_type_name(ids::OUT_GET_VARIABLE_INVOKE_GETTER),
        "OutGetVariableWhichInvokesGetter"
    );
    assert_eq!(out_type_name(999), "OutUnknown(999)");
}

#[test]
fn describe_formats_type_size_and_hex() {
    let message = Message {
        command: ids::IN_TRACE,
        payload: vec![0xab, 0xcd],
    };
    let text = message.describe(true);
    assert!(text.starts_with("InTrace[2] "), "{text}");
    assert!(text.contains("0xab"), "{text}");
    let big = Message {
        command: ids::IN_TRACE,
        payload: vec![0u8; 40],
    };
    assert!(big.describe(true).ends_with(" ..."));
}
