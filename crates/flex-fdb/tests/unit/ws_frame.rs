use flex_fdb::ws_frame::{
    DecodedFrame, MessageAssembler, WsMessage, accept_key, base64_encode, decode_client_frame,
    encode_client_frame, encode_server_frame,
};

#[test]
fn accept_key_matches_rfc6455_example() {
    // RFC 6455 §1.3 worked example.
    assert_eq!(
        accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
}

#[test]
fn base64_vectors() {
    assert_eq!(base64_encode(b""), "");
    assert_eq!(base64_encode(b"f"), "Zg==");
    assert_eq!(base64_encode(b"fo"), "Zm8=");
    assert_eq!(base64_encode(b"foo"), "Zm9v");
    assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
    assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
    assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
}

#[test]
fn masked_text_roundtrip_short_and_extended_lengths() {
    for payload in [b"hi".to_vec(), vec![b'x'; 200], vec![b'y'; 70_000]] {
        let wire = encode_client_frame(0x1, &payload, [1, 2, 3, 4], true);
        let (frame, consumed) = decode_client_frame(&wire)
            .expect("decode")
            .expect("complete");
        assert_eq!(consumed, wire.len());
        assert!(frame.fin);
        assert_eq!(frame.opcode, 0x1);
        assert_eq!(frame.payload, payload);
    }
}

#[test]
fn incomplete_frame_waits_for_more_bytes() {
    let wire = encode_client_frame(0x1, b"hello", [9, 9, 9, 9], true);
    for cut in 0..wire.len() {
        assert!(
            decode_client_frame(&wire[..cut])
                .expect("partial")
                .is_none(),
            "cut {cut} must be incomplete"
        );
    }
}

#[test]
fn unmasked_client_frame_is_rejected() {
    // Server-frame encoding wire bytes fed to the client decoder.
    let wire = encode_server_frame(0x1, b"hello");
    assert!(decode_client_frame(&wire).is_err());
}

#[test]
fn oversized_control_frame_is_rejected() {
    let wire = encode_client_frame(0x9, &[0u8; 126], [0, 0, 0, 0], true);
    assert!(decode_client_frame(&wire).is_err());
}

#[test]
fn fragmentation_reassembles_and_ping_interleaves() {
    let mut assembler = MessageAssembler::default();
    let first = assembler
        .push(DecodedFrame {
            fin: false,
            opcode: 0x1,
            payload: b"hel".to_vec(),
        })
        .expect("first fragment");
    assert_eq!(first, None, "no message while fragmented");
    let ping = assembler
        .push(DecodedFrame {
            fin: true,
            opcode: 0x9,
            payload: b"p".to_vec(),
        })
        .expect("ping")
        .expect("ping completes immediately");
    assert_eq!(ping, WsMessage::Ping(b"p".to_vec()));
    let done = assembler
        .push(DecodedFrame {
            fin: true,
            opcode: 0x0,
            payload: b"lo".to_vec(),
        })
        .expect("continuation")
        .expect("completed message");
    assert_eq!(done, WsMessage::Text("hello".to_string()));
}

#[test]
fn assembler_rejects_stray_continuation_and_new_data_mid_fragment() {
    let mut assembler = MessageAssembler::default();
    assert!(
        assembler
            .push(DecodedFrame {
                fin: true,
                opcode: 0x0,
                payload: Vec::new(),
            })
            .is_err()
    );
    let mut assembler = MessageAssembler::default();
    let _ = assembler.push(DecodedFrame {
        fin: false,
        opcode: 0x1,
        payload: b"a".to_vec(),
    });
    assert!(
        assembler
            .push(DecodedFrame {
                fin: true,
                opcode: 0x1,
                payload: b"b".to_vec(),
            })
            .is_err()
    );
}

#[test]
fn close_frame_parses_code_and_reason() {
    let mut assembler = MessageAssembler::default();
    let mut payload = 1000u16.to_be_bytes().to_vec();
    payload.extend_from_slice(b"bye");
    let message = assembler
        .push(DecodedFrame {
            fin: true,
            opcode: 0x8,
            payload,
        })
        .expect("close")
        .expect("close message");
    match message {
        WsMessage::Close(info) => {
            assert_eq!(info.code, Some(1000));
            assert_eq!(info.reason, "bye");
        }
        other => panic!("expected Close, got {other:?}"),
    }
}

#[test]
fn server_frame_lengths_encode() {
    let small = encode_server_frame(0x1, b"ab");
    assert_eq!(small, vec![0x81, 0x02, b'a', b'b']);
    let medium = encode_server_frame(0x1, &[0u8; 126]);
    assert_eq!(medium[1], 126);
    assert_eq!(u16::from_be_bytes([medium[2], medium[3]]), 126);
    let large = encode_server_frame(0x1, &vec![0u8; 70_000]);
    assert_eq!(large[1], 127);
}
