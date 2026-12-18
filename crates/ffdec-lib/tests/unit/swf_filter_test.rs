// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-23 tests: FILTER types + readers.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::types::filters::color_matrix_filter::ColorMatrixFilter;
use ffdec_lib::flash::types::filters::drop_shadow_filter::DropShadowFilter;
use ffdec_lib::flash::types::filters::filter::{Filter, default_angle};
use ffdec_lib::flash::types::filters::glow_filter::GlowFilter;
use ffdec_lib::flash::types::rgba::Rgba;

#[allow(clippy::unwrap_used, reason = "test helper builds in-memory bytes")]
fn stream_for(bytes: Vec<u8>) -> SwfInputStream<'static> {
    let data: Arc<[u8]> = Arc::from(bytes);
    // Leak the backing store so the stream can be
    // 'static in this helper's return type.
    let leaked: &'static Arc<[u8]> = Box::leak(Box::new(data));
    SwfInputStream::new(leaked)
}

#[test]
fn filter_list_drop_shadow_and_blur() {
    let mut bytes: Vec<u8> = vec![0x02]; // two filters
    // DropShadow: id 0, RGBA, FIXED 2.5/0/0/1.0,
    // UFIXED8 0.5, flags byte 0x63.
    bytes.push(0x00);
    bytes.extend_from_slice(&[10, 20, 30, 40]);
    bytes.extend_from_slice(&0x0002_8000u32.to_le_bytes()); // blurX 2.5
    bytes.extend_from_slice(&0u32.to_le_bytes()); // blurY 0
    bytes.extend_from_slice(&0u32.to_le_bytes()); // angle 0
    bytes.extend_from_slice(&0x0001_0000u32.to_le_bytes()); // distance 1.0
    bytes.extend_from_slice(&0x0080u16.to_le_bytes()); // strength 0.5
    bytes.push(0x63); // inner0 knockout1 composite1 passes3
    // Blur: id 1, FIXED -1.0, FIXED 0, byte 0x15
    // (passes 2, reserved 5).
    bytes.push(0x01);
    bytes.extend_from_slice(&0xffff_0000u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.push(0x15);

    let mut stream = stream_for(bytes);
    let filters = stream.read_filter_list().unwrap();
    assert_eq!(filters.len(), 2);
    assert_drop_shadow(filters[0].as_ref());
    assert_blur(filters[1].as_ref());
}

fn assert_drop_shadow(filter: Option<&Filter>) {
    match filter {
        Some(Filter::DropShadow(f)) => {
            assert_eq!(f.base.id, 0);
            assert!(f.base.enabled);
            assert_eq!(f.drop_shadow_color, Rgba::new(10, 20, 30, 40));
            assert_eq!(f.blur_x, 2.5);
            assert_eq!(f.blur_y, 0.0);
            assert_eq!(f.distance, 1.0);
            assert_eq!(f.strength, 0.5);
            assert!(!f.inner_shadow);
            assert!(f.knockout);
            assert!(f.composite_source);
            assert_eq!(f.passes, 3);
        }
        other => panic!("expected DropShadow, got {other:?}"),
    }
}

fn assert_blur(filter: Option<&Filter>) {
    match filter {
        Some(Filter::Blur(f)) => {
            assert_eq!(f.base.id, 1);
            assert_eq!(f.blur_x, -1.0);
            assert_eq!(f.passes, 2);
            assert_eq!(f.reserved, 5);
        }
        other => panic!("expected Blur, got {other:?}"),
    }
}

#[test]
fn convolution_filter_and_unknown_id() {
    let mut bytes: Vec<u8> = vec![0x05, 0x02, 0x01]; // id, matrixX 2, matrixY 1
    bytes.extend_from_slice(&2.0f32.to_le_bytes()); // divisor
    bytes.extend_from_slice(&0.5f32.to_le_bytes()); // bias
    bytes.extend_from_slice(&1.0f32.to_le_bytes());
    bytes.extend_from_slice(&(-1.0f32).to_le_bytes());
    bytes.extend_from_slice(&[1, 2, 3, 4]); // defaultColor RGBA
    bytes.push(0x02); // reserved6=0 clamp1 preserveAlpha0
    let mut stream = stream_for(bytes);
    match stream.read_filter().unwrap() {
        Some(Filter::Convolution(f)) => {
            assert_eq!(f.matrix_x, 2);
            assert_eq!(f.matrix_y, 1);
            assert_eq!(f.divisor, 2.0);
            assert_eq!(f.bias, 0.5);
            assert_eq!(f.matrix, vec![1.0, -1.0]);
            assert_eq!(f.default_color, Rgba::new(1, 2, 3, 4));
            assert!(f.clamp);
            assert!(!f.preserve_alpha);
        }
        other => panic!("expected Convolution, got {other:?}"),
    }

    // Unknown id -> None (Java null).
    let mut stream = stream_for(vec![0x63]);
    assert!(stream.read_filter().unwrap().is_none());
}

#[test]
fn filter_defaults() {
    let shadow = DropShadowFilter::new();
    assert_eq!(shadow.blur_x, 5.0);
    assert_eq!(shadow.angle, default_angle());
    assert_eq!(shadow.drop_shadow_color, Rgba::new(0, 0, 0, 255));
    assert!(shadow.composite_source);

    let glow = GlowFilter::new();
    assert_eq!(glow.glow_color, Rgba::new(255, 0, 0, 255));

    let matrix = ColorMatrixFilter::new();
    assert_eq!(matrix.matrix.len(), 20);
    assert_eq!(matrix.matrix[0], 1.0);
    assert_eq!(matrix.matrix[6], 1.0);
    assert_eq!(matrix.base.id, 6);
}
