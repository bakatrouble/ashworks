// SPDX-License-Identifier: LGPL-3.0-or-later
//! `DefineScalingGridTag.getSlices` nine-slice
//! decomposition (FLEX-220 tags2 slice 15; Java
//! `DefineScalingGridTag.java:103-118,189-224`).

use ffdec_lib::flash::exporters::commonshape::export_rectangle::ExportRectangle;
use ffdec_lib::flash::tags::define_scaling_grid_tag::DefineScalingGridTag;
use ffdec_lib::flash::types::rect::Rect;

#[test]
fn nine_slice_rects_and_transforms() {
    let bounds_rect = ExportRectangle::new(0.0, 0.0, 100.0, 100.0);
    let scaling_grid = ExportRectangle::new(25.0, 25.0, 75.0, 75.0);
    // Target is twice as wide, same height, offset by (10, 10).
    let target_bounds = ExportRectangle::new(10.0, 10.0, 210.0, 110.0);

    let (source, target, transforms) =
        DefineScalingGridTag::get_slices(&target_bounds, &bounds_rect, &scaling_grid);

    // Corners and center keep their source identity:
    // edges stretch, the center slice stretches 3x in X.
    assert_eq!(source[0], ExportRectangle::new(0.0, 0.0, 25.0, 25.0));
    assert_eq!(target[0], ExportRectangle::new(10.0, 10.0, 35.0, 35.0));
    assert_eq!(source[4], ExportRectangle::new(25.0, 25.0, 75.0, 75.0));
    assert_eq!(target[4], ExportRectangle::new(35.0, 35.0, 185.0, 85.0));
    assert_eq!(source[8], ExportRectangle::new(75.0, 75.0, 100.0, 100.0));
    assert_eq!(target[8], ExportRectangle::new(185.0, 85.0, 210.0, 110.0));

    // Every slice transform maps its source corners onto
    // the target corners (rectToRectMatrix), and the center
    // slice scales X by 150/50 = 3.
    for i in 0..9 {
        let mapped_min = transforms[i].transform_xy(source[i].x_min, source[i].y_min);
        let mapped_max = transforms[i].transform_xy(source[i].x_max, source[i].y_max);
        assert!(
            (mapped_min.x - target[i].x_min).abs() < 1e-9
                && (mapped_min.y - target[i].y_min).abs() < 1e-9,
            "slice {i} min: {mapped_min:?} vs {:?}",
            target[i]
        );
        assert!(
            (mapped_max.x - target[i].x_max).abs() < 1e-9
                && (mapped_max.y - target[i].y_max).abs() < 1e-9,
            "slice {i} max: {mapped_max:?} vs {:?}",
            target[i]
        );
    }
    assert_eq!(transforms[4].scale_x, 3.0);
    assert_eq!(transforms[4].scale_y, 1.0);
    assert_eq!(transforms[0].scale_x, 1.0);
}

#[test]
fn slices_from_tag_splitter_rect() {
    // The instance path used by getOutline: the scaling grid
    // comes from the tag's splitter RECT (twips widened).
    let mut tag = DefineScalingGridTag::new();
    tag.character_id = 7;
    tag.splitter = Rect::new(25, 75, 25, 75);

    let bounds_rect = ExportRectangle::new(0.0, 0.0, 100.0, 100.0);
    let scaling_grid = ExportRectangle::from_rect(&tag.splitter);
    let (source, target, _) =
        DefineScalingGridTag::get_slices(&bounds_rect, &bounds_rect, &scaling_grid);

    // Identity target: dst borders coincide with src borders.
    assert_eq!(source[4], ExportRectangle::new(25.0, 25.0, 75.0, 75.0));
    assert_eq!(target[4], source[4]);
    assert_eq!(target[0], source[0]);
    assert_eq!(target[8], source[8]);
}
