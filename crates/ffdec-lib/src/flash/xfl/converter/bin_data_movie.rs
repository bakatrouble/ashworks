// SPDX-License-Identifier: LGPL-3.0-or-later
//! FLV movie bin data (Java
//! `MovieBinDataGenerator.java:35-217`).

use crate::flash::xfl::bin_data_output_stream::BinDataOutputStream;

struct FlvTag {
    kind: u8,
    data: Vec<u8>,
}

fn parse_flv_tags(data: &[u8]) -> Vec<FlvTag> {
    let mut tags = Vec::new();
    if data.len() < 9 {
        return tags;
    }
    let header_len = u32::from_be_bytes([data[5], data[6], data[7], data[8]]) as usize;
    let mut pos = 9usize.saturating_add(header_len.saturating_sub(9));
    // PreviousTagSize0 at header_len..+4 when
    // header_len is the standard 9.
    if header_len == 9 {
        pos = 13;
    }
    while pos + 11 <= data.len() {
        let kind = data[pos];
        let size = (usize::from(data[pos + 1]) << 16)
            | (usize::from(data[pos + 2]) << 8)
            | usize::from(data[pos + 3]);
        let body_start = pos + 11;
        let body_end = body_start.saturating_add(size).min(data.len());
        if body_end < body_start {
            break;
        }
        tags.push(FlvTag {
            kind,
            data: data[body_start..body_end].to_vec(),
        });
        pos = body_end + 4;
    }
    tags
}

fn amf_string(data: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 2 > data.len() {
        return None;
    }
    let len = usize::from(u16::from_be_bytes([data[*pos], data[*pos + 1]]));
    *pos += 2;
    let end = pos.checked_add(len)?;
    if end > data.len() {
        return None;
    }
    let value = String::from_utf8_lossy(&data[*pos..end]).into_owned();
    *pos = end;
    Some(value)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Java (int) double casts of metadata dimensions"
)]
fn metadata_dimensions(data: &[u8]) -> Option<(i32, i32)> {
    // onMetaData script data: string name, then
    // ECMA array (type 8) of number values.
    let mut pos = 0usize;
    if data.get(pos) != Some(&2) {
        return None;
    }
    pos += 1;
    let name = amf_string(data, &mut pos)?;
    if name != "onMetaData" {
        return None;
    }
    if data.get(pos) != Some(&8) {
        return None;
    }
    pos += 1;
    if pos + 4 > data.len() {
        return None;
    }
    pos += 4;
    let (mut width, mut height) = (0, 0);
    while pos + 2 < data.len() {
        let key_len = usize::from(u16::from_be_bytes([data[pos], data[pos + 1]]));
        pos += 2;
        if key_len == 0 {
            break;
        }
        let key_end = pos.checked_add(key_len)?;
        if key_end >= data.len() {
            return None;
        }
        let key = String::from_utf8_lossy(&data[pos..key_end]).into_owned();
        pos = key_end;
        let value_type = *data.get(pos)?;
        pos += 1;
        if value_type == 0 {
            if pos + 8 > data.len() {
                return None;
            }
            let value = f64::from_be_bytes([
                data[pos],
                data[pos + 1],
                data[pos + 2],
                data[pos + 3],
                data[pos + 4],
                data[pos + 5],
                data[pos + 6],
                data[pos + 7],
            ]);
            pos += 8;
            if key == "width" {
                width = value as i32;
            } else if key == "height" {
                height = value as i32;
            }
        } else {
            // Unsupported value type: bail out
            // with what we have (Java casts would
            // fail the whole generate for non-number
            // width/height only).
            break;
        }
    }
    Some((width, height))
}

#[allow(dead_code, reason = "sampling fields kept for the audio decode branch")]
struct FlvScan {
    video_codec: i32,
    video_frame_count: i64,
    sound_format: i32,
    sampling_rate: i32,
    stereo: bool,
    sample16bit: bool,
    has_audio: bool,
    video_datas: Vec<(u8, Vec<u8>)>,
    audio: Vec<u8>,
}

fn scan_flv_tags(tags: &[FlvTag]) -> FlvScan {
    let mut scan = FlvScan {
        video_codec: 0,
        video_frame_count: 0,
        sound_format: 0,
        sampling_rate: 0,
        stereo: false,
        sample16bit: true,
        has_audio: false,
        video_datas: Vec::new(),
        audio: Vec::new(),
    };
    for tag in tags {
        match tag.kind {
            9 if !tag.data.is_empty() => {
                scan.video_frame_count += 1;
                let first = tag.data[0];
                scan.video_codec = i32::from(first & 0x0F);
                scan.video_datas.push((first >> 4, tag.data[1..].to_vec()));
            }
            8 if !tag.data.is_empty() => {
                let first = tag.data[0];
                scan.sound_format = i32::from(first >> 4);
                scan.sampling_rate = match (first >> 2) & 0x03 {
                    0 => 0,
                    1 => 1,
                    2 => 2,
                    _ => 3,
                };
                scan.sample16bit = (first >> 1) & 0x01 == 1;
                scan.stereo = first & 0x01 == 1;
                scan.has_audio = true;
                scan.audio.extend_from_slice(&tag.data[1..]);
            }
            _ => {}
        }
    }
    scan
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Java long-to-double duration division"
)]
fn write_movie_header(
    out: &mut BinDataOutputStream,
    scan: &FlvScan,
    width: i32,
    height: i32,
    fps: f32,
) {
    let video_codec = scan.video_codec;
    let video_frame_count = scan.video_frame_count;
    let stereo = scan.stereo;
    let has_audio = scan.has_audio;
    out.write_bytes(&[
        0x03,
        u8::try_from(video_codec & 0xFF).unwrap_or(0),
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x00,
        0x28,
        0x40,
        0x00,
        0x00,
        0x00,
        0x00,
    ]);
    if has_audio {
        out.write_bytes(&[0x80, 0x88, 0xE5, 0x40, 0x10]);
    } else {
        out.write_bytes(&[0x00, 0x00, 0x00, 0x00, 0x00]);
    }
    out.write_bytes(&[0x00, 0x00, 0x00]);
    if has_audio {
        out.write_byte(1 + u8::from(stereo));
    } else {
        out.write_byte(0);
    }
    out.write_bytes(&[0x00, 0x00, 0x00]);
    out.write_ui32(i64::from(width));
    out.write_ui32(i64::from(height));
    let duration = if fps > 0.0 {
        video_frame_count as f64 / f64::from(fps)
    } else {
        0.0
    };
    out.write_double(duration);
    out.write_bytes(&[
        0x00, 0x00, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x59, 0x40, 0x18, 0x00, 0x00, 0x00, 0x00, 0x01,
    ]);
}

/// Movie bin data from FLV bytes (Java
/// `MovieBinDataGenerator.generateBinData`).
#[must_use]
#[allow(
    clippy::cast_precision_loss,
    reason = "Java long-to-double duration division"
)]
pub fn generate_movie_bin_data(flv: &[u8], fps: f32) -> Vec<u8> {
    let tags = parse_flv_tags(flv);
    let mut out = BinDataOutputStream::new();
    let scan = scan_flv_tags(&tags);
    let sound_format = scan.sound_format;
    let video_frame_count = scan.video_frame_count;
    let has_audio = scan.has_audio;
    let video_datas_ref = &scan.video_datas;
    let audio_ref = &scan.audio;
    let _ = video_datas_ref;
    let _ = audio_ref;
    let mut last_offset = 0_i64;
    let mut video_index = 0_i64;
    for tag in &tags {
        if tag.kind == 18
            && let Some((width, height)) = metadata_dimensions(&tag.data)
        {
            write_movie_header(&mut out, &scan, width, height, fps);
        }
        if tag.kind == 9 && !tag.data.is_empty() {
            let first = tag.data[0];
            let payload_len = tag.data.len() - 1;
            out.write_ui32(last_offset);
            out.write_ui32(i64::try_from(payload_len).unwrap_or(i64::MAX));
            last_offset += i64::try_from(payload_len).unwrap_or(i64::MAX);
            out.write_bytes(&[
                0x01,
                0x00,
                0x00,
                0x00,
                if first >> 4 == 1 { 5 } else { 4 },
                0x00,
                0x00,
                0x00,
            ]);
            out.write_byte(u8::from(video_index < video_frame_count - 1));
            video_index += 1;
        }
    }
    out.write_ui32(last_offset);
    for (_, payload) in &scan.video_datas {
        out.write_slice(payload);
    }
    out.write_ui32(1);
    if has_audio {
        // PCM formats pass through; compressed
        // codecs decode empty (documented).
        let decoded: Vec<u8> = if matches!(sound_format, 0 | 3) {
            scan.audio.clone()
        } else {
            Vec::new()
        };
        out.write_ui32(1);
        out.write_byte(0);
        out.write_ui32(i64::try_from(decoded.len()).unwrap_or(i64::MAX));
        out.write_ui32(1);
        out.write_ui32(0);
        out.write_byte(0);
        out.write_ui32(i64::try_from(decoded.len()).unwrap_or(i64::MAX));
        out.write_slice(&decoded);
    } else {
        out.write_ui32(0);
        out.write_byte(0);
    }
    out.write_bytes(&[
        0x00, 0x00, 0x00, 0x00, 0xFF, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00,
    ]);
    out.into_bytes()
}
