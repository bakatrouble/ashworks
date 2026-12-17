//! SWF tests: SHA-256 known answers, payload masking and the
//! hand-rolled inflate against real reference output.

use golden_harness::corpus::case_dir;
use golden_harness::inflate::swf_uncompressed;
use golden_harness::sha256::sha256_hex;
use golden_harness::swf::{mask_swf, metadata_date_size_excused};
use golden_harness::swf_diff::{describe_live_tag, describe_swf_diff};

#[test]
fn sha256_known_answer() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn swf_masking_zeroes_windows_and_date() {
    let payload = b"<rdf><dc:date>Dec 10, 2026</dc:date></rdf>\x01\x02\x03".to_vec();
    let masked = mask_swf(&payload, &[(27, 2)]);
    assert!(masked.windows(9).all(|w| w != b"</dc:date>"));
    assert!(String::from_utf8_lossy(&masked).contains("<dc:date/>"));
}

/// Minimal ABC (all u30 values fit one byte): empty pool sections,
/// one unnamed method, one body holding a single code byte.
fn tiny_abc(code_byte: u8) -> Vec<u8> {
    let mut abc: Vec<u8> = vec![16, 0, 46, 0];
    abc.extend_from_slice(&[0; 7]); // empty pool: 7 zero counts
    abc.extend_from_slice(&[1, 0, 0, 0, 0]); // 1 method: 0 params, name 0
    abc.extend_from_slice(&[0, 0, 0]); // metadata, classes, scripts
    // 1 body: method 0, stack 1, regs 1, scopes 0/0, code len 1, code, no exc/traits
    abc.extend_from_slice(&[1, 0, 1, 1, 0, 0, 1, code_byte, 0, 0]);
    abc
}

/// Hand-built FWS: RECT (0,0)-(1,1) twips, 24fps, 1 frame,
/// SetBackgroundColor, optional DoAbc2, ShowFrame, End.
fn tiny_swf(bg: u8, abc_code: Option<u8>) -> Vec<u8> {
    let mut body: Vec<u8> = vec![0x10, 0x88, 0x00, 0x18, 0x01, 0x00];
    body.extend_from_slice(&[0x43, 0x02, bg, bg, bg]);
    if let Some(code) = abc_code {
        let abc = tiny_abc(code);
        let mut payload: Vec<u8> = vec![0, 0, 0, 0]; // DoAbc2 flags
        payload.extend_from_slice(b"frame1\0");
        payload.extend_from_slice(&abc);
        let len_part = u16::try_from(payload.len()).unwrap_or(u16::MAX);
        let header = (82u16 << 6) | len_part;
        body.extend_from_slice(&header.to_le_bytes());
        body.extend_from_slice(&payload);
    }
    body.extend_from_slice(&[0x40, 0x00, 0x00, 0x00]);
    let mut out: Vec<u8> = b"FWS".to_vec();
    out.push(10);
    let total = u32::try_from(8 + body.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[test]
fn swf_diff_describes_first_tag_divergence() {
    let blessed = tiny_swf(0xFF, None);
    let live = tiny_swf(0x00, None);
    let desc = describe_swf_diff(&live, &blessed).expect("both sides parse");
    assert!(desc.contains("tag[0]"), "{desc}");
    assert!(desc.contains("field=color"), "{desc}");
    assert!(desc.contains("#FFFFFF"), "{desc}");
    assert!(desc.contains("#000000"), "{desc}");
}

#[test]
fn swf_diff_describes_abc_body_divergence() {
    let blessed = tiny_swf(0xFF, Some(0x47));
    let live = tiny_swf(0xFF, Some(0x48));
    let desc = describe_swf_diff(&live, &blessed).expect("both sides parse");
    assert!(desc.contains("abc unit=0"), "{desc}");
    assert!(desc.contains("body=0"), "{desc}");
    assert!(desc.contains("offset_in_code=0"), "{desc}");
    assert!(desc.contains("blessed_byte=0x47"), "{desc}");
    assert!(desc.contains("live_byte=0x48"), "{desc}");
}

#[test]
fn swf_diff_equal_and_malformed() {
    let swf = tiny_swf(0xFF, Some(0x47));
    let desc = describe_swf_diff(&swf, &swf).expect("parses");
    assert!(desc.contains("semantically equal"), "{desc}");
    assert_eq!(describe_swf_diff(b"junk", &swf), None);
    assert_eq!(describe_swf_diff(&swf, b"junk"), None);
    assert_eq!(describe_live_tag(b"junk", 0), None);
    assert_eq!(describe_live_tag(&swf, 99), None);
    let live = describe_live_tag(&swf, 1).expect("tag 1 is DoAbc2");
    assert!(live.contains("code=82(DoAbc2)"), "{live}");
    assert!(live.contains("abc_unit=0"), "{live}");
    assert!(live.contains("bodies=1"), "{live}");
}

#[test]
fn metadata_date_size_guard_widths() {
    let payload =
        |date: &str| format!("<rdf:RDF><dc:date>{date}</dc:date></rdf:RDF>\0").into_bytes();
    // 11-char live vs 12-char blessed (+1) and the reverse (-1).
    let epoch = payload("Jan 1, 1970");
    let got = epoch.len() as u64;
    assert!(metadata_date_size_excused(&epoch, got + 1, got));
    let two_digit = payload("Dec 17, 2026");
    let got12 = two_digit.len() as u64;
    assert!(metadata_date_size_excused(&two_digit, got12 - 1, got12));
    // Wrong delta, non-MEDIUM date, leading-zero day, and a second
    // date element all stay rejected.
    assert!(!metadata_date_size_excused(&epoch, got + 2, got));
    let iso = payload("1970-01-01");
    assert!(!metadata_date_size_excused(
        &iso,
        iso.len() as u64 - 1,
        iso.len() as u64
    ));
    let padded = payload("Jan 01, 1970");
    assert!(!metadata_date_size_excused(
        &padded,
        padded.len() as u64 - 1,
        padded.len() as u64
    ));
    let mut two = payload("Jan 1, 1970");
    two.extend_from_slice(b"<dc:date>Jan 1, 1970</dc:date>");
    assert!(!metadata_date_size_excused(
        &two,
        two.len() as u64 + 1,
        two.len() as u64
    ));
    // Payload length must agree with the caller's live size.
    assert!(!metadata_date_size_excused(&epoch, got + 1, got + 1));
}

#[test]
fn swf_inflate_handles_real_reference_output() {
    // The hand-rolled DEFLATE must decode genuine SDK-emitted SWFs;
    // guards the inflate against real-world block mixes.
    let path = case_dir("ant-test-app").join("output.swf");
    let swf = std::fs::read(&path)
        .unwrap_or_else(|_| panic!("missing blessed swf: {} (re-bless first)", path.display()));
    let payload = swf_uncompressed(&swf).expect("blessed output.swf must be CWS");
    let text = String::from_utf8_lossy(&payload);
    assert!(
        text.contains("rdf:RDF"),
        "expected SDK metadata block in payload"
    );
    assert!(payload.len() > 100_000, "unexpectedly small payload");
}
