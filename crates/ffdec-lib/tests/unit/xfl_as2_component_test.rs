// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS2 compiled-component matching in the converter
//! (L503): compiled
//! definitions match only with the `__Packages.
//! <class>` character plus an `Object.registerClass`
//! registration in the character's DoInitAction
//! (Java As2ComponentConverter ctor gates,
//! As2ComponentConverter.java:176-184 via the landed
//! `as2_registration` scan). Fixture builders mirror
//! `as2_registration_test`.

use ffdec_lib::flash::swf::Swf;
use ffdec_lib::flash::xfl::FlaVersion;
use ffdec_lib::flash::xfl::XflExportSettings;
use ffdec_lib::flash::xfl::export::convert_swf;

#[expect(clippy::unwrap_used, reason = "test fixture sizes are tiny")]
fn tag_bytes(id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if payload.len() < 63 {
        let word = u32::from(id) << 6 | u32::try_from(payload.len()).unwrap();
        out.extend_from_slice(&word.to_le_bytes()[..2]);
    } else {
        let word = u32::from(id) << 6 | 63;
        out.extend_from_slice(&word.to_le_bytes()[..2]);
        out.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    out.extend_from_slice(payload);
    out
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn swf_bytes(tags: &[Vec<u8>]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"FWS");
    data.push(8);
    data.extend_from_slice(&0u32.to_le_bytes());
    data.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    data.extend_from_slice(&6144u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    for tag in tags {
        data.extend_from_slice(tag);
    }
    data.extend_from_slice(&tag_bytes(0, &[]));
    let file_size = u32::try_from(data.len()).expect("tiny fixture");
    data[4..8].copy_from_slice(&file_size.to_le_bytes());
    data
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn push_str(text: &str) -> Vec<u8> {
    let mut out = vec![0x96, u8::try_from(text.len() + 2).expect("tiny"), 0, 0];
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    out
}

fn push_int(value: i32) -> Vec<u8> {
    let mut out = vec![0x96, 5, 0, 7];
    out.extend_from_slice(&value.to_le_bytes());
    out
}

fn get_variable(name: &str) -> Vec<u8> {
    let mut out = push_str(name);
    out.push(0x1C);
    out
}

/// `Object.registerClass("Accordion", mx.containers.Accordion)`.
fn registration_script() -> Vec<u8> {
    let mut code = Vec::new();
    code.extend(get_variable("mx"));
    code.extend(push_str("containers"));
    code.push(0x4E);
    code.extend(push_str("Accordion"));
    code.push(0x4E);
    code.extend(push_str("Accordion"));
    code.extend(push_int(2));
    code.extend(get_variable("Object"));
    code.extend(push_str("registerClass"));
    code.push(0x52);
    code.push(0);
    code
}

fn sprite_tag(id: u16) -> Vec<u8> {
    let mut payload = id.to_le_bytes().to_vec();
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&tag_bytes(1, &[]));
    payload.extend_from_slice(&tag_bytes(0, &[]));
    tag_bytes(39, &payload)
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn fixture_swf(with_registration: bool) -> Swf {
    let mut symbols: Vec<u8> = Vec::new();
    symbols.extend_from_slice(&2u16.to_le_bytes());
    symbols.extend_from_slice(&5u16.to_le_bytes());
    symbols.extend_from_slice(b"Accordion\0");
    symbols.extend_from_slice(&6u16.to_le_bytes());
    symbols.extend_from_slice(b"__Packages.mx.containers.Accordion\0");
    let mut place: Vec<u8> = vec![0x22];
    place.extend_from_slice(&1u16.to_le_bytes());
    place.extend_from_slice(&5u16.to_le_bytes());
    place.extend_from_slice(b"acc\0");
    // ExportAssets (tag 56) carries the export names the
    // AS2 matcher looks up; SymbolClass carries linkage.
    let mut exports: Vec<u8> = Vec::new();
    exports.extend_from_slice(&2u16.to_le_bytes());
    exports.extend_from_slice(&5u16.to_le_bytes());
    exports.extend_from_slice(b"Accordion\0");
    exports.extend_from_slice(&6u16.to_le_bytes());
    exports.extend_from_slice(b"__Packages.mx.containers.Accordion\0");
    let mut tags = vec![
        sprite_tag(5),
        sprite_tag(6),
        tag_bytes(56, &exports),
        tag_bytes(76, &symbols),
    ];
    if with_registration {
        let mut init = 5u16.to_le_bytes().to_vec();
        init.extend_from_slice(&registration_script());
        tags.push(tag_bytes(59, &init));
    }
    tags.push(tag_bytes(26, &place));
    tags.push(tag_bytes(1, &[]));
    Swf::from_bytes(&swf_bytes(&tags)).expect("fixture swf")
}

#[expect(clippy::expect_used, reason = "test fixture sizes are tiny")]
fn acc_element(swf: &Swf) -> ash_xfl::TimelineElement {
    let export = convert_swf(
        swf,
        XflExportSettings::default(),
        FlaVersion::Mx2004,
        "Fixture",
    )
    .expect("convert succeeds");
    export.document.timelines[0].layers[0].frames[0]
        .elements
        .iter()
        .find(|e| e.name.as_deref() == Some("acc"))
        .expect("acc instance placed")
        .clone()
}

#[test]
fn compiled_as2_component_matches_only_with_registration() {
    let registered = acc_element(&fixture_swf(true));
    assert_eq!(
        registered
            .raw_attrs
            .get("componentInstance")
            .map(String::as_str),
        Some("true"),
        "registered compiled component marked: {registered:?}"
    );
    let unregistered = acc_element(&fixture_swf(false));
    assert!(
        !unregistered.raw_attrs.contains_key("componentInstance"),
        "unregistered compiled definition stays ordinary: {unregistered:?}"
    );
}
