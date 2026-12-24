// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthetic regression tests for malformed-input
//! panic hardening (AVM2 execute loops, lossless
//! image dimensions). See `panic_regression_test`
//! for the companion set.

use std::sync::Arc;

#[test]
fn avm2_execute_huge_arg_count_on_empty_stack_completes() {
    use std::rc::Rc;

    use ffdec_avm2::abc::avm2::avm2_constant_pool::Avm2ConstantPool;
    use ffdec_avm2::abc::avm2::instructions::avm2_instruction::Avm2Instruction;
    use ffdec_avm2::abc::avm2::instructions::avm2_instructions;
    use ffdec_avm2::abc::avm2::instructions::ins_behavior::behavior_for;
    use ffdec_avm2::abc::avm2::local_data_area::LocalDataArea;

    use crate::avm2_property_fixture::make_abc;

    let abc_rc = Rc::new(make_abc());
    let constants = Avm2ConstantPool::new(abc_rc);
    let ins =
        Avm2Instruction::new_with_code(0, avm2_instructions::CallSuper, vec![0, 1_000_000_000]);
    let mut lda = LocalDataArea::new();
    assert!(
        behavior_for(avm2_instructions::CallSuper)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
    assert_eq!(lda.operand_stack.len(), 1);

    let ins = Avm2Instruction::new_with_code(0, avm2_instructions::ApplyType, vec![1_000_000_000]);
    let mut lda = LocalDataArea::new();
    assert!(
        !behavior_for(avm2_instructions::ApplyType)
            .expect("registered")
            .execute(&mut lda, &constants, &ins)
            .expect("execute ok")
    );
}

#[test]
fn lossless_image_zero_and_huge_dimensions_are_none() {
    use std::io::Write as _;

    use ffdec_swf::numconv::byte_array_range::ByteArrayRange;
    use ffdec_swf::tags::define_bits_lossless_tag::DefineBitsLosslessTag;
    use ffdec_swf::tags::resolved_tag::ResolvedTag;
    use ffdec_swf::tags::tag::Tag;
    use ffdec_xfl::xfl::converter::image_data::{convert_image, encode_png_rgba};

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(data).expect("write");
        enc.finish().expect("finish")
    }
    fn lossless_tag(width: i32, height: i32) -> ResolvedTag {
        ResolvedTag::DefineBitsLossless(DefineBitsLosslessTag {
            tag: Tag::new(20, "DefineBitsLossless", None),
            export_name: None,
            class_names: Vec::new(),
            character_id: 1,
            bitmap_format: 5,
            bitmap_width: width,
            bitmap_height: height,
            bitmap_color_table_size: 0,
            zlib_bitmap_data: ByteArrayRange::new(Arc::from(zlib(&[0u8; 16]))),
        })
    }

    // width 0 panicked in chunks(0) pre-fix.
    assert!(convert_image(&lossless_tag(0, 5), &[]).is_none());
    // i32::MAX squared overflowed capacity pre-fix.
    assert!(convert_image(&lossless_tag(i32::MAX, i32::MAX), &[]).is_none());
    assert!(encode_png_rgba(0, 5, &[]).is_empty());
    assert!(encode_png_rgba(5, 0, &[]).is_empty());
}
