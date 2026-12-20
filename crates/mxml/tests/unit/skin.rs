use flex_mxml::skin::{SkinFlags, generate_skin};

#[test]
fn minimal_skin_has_shell_only() {
    let out = generate_skin(&SkinFlags::minimal(
        "",
        "MySkin",
        "spark.components.supportClasses.Skin",
    ));
    assert!(out.contains("public class MySkin extends spark.components.supportClasses.Skin"));
    assert!(out.contains("[ExcludeClass]"));
    assert!(!out.contains("createUniqueName"));
    assert!(!out.contains("borderMetrics"));
}

#[test]
fn full_skin_has_every_block() {
    let flags = SkinFlags {
        package: "skins".to_string(),
        class_name: "FullSkin".to_string(),
        base_class: "mx.core.UIComponent".to_string(),
        needs_name: true,
        needs_measured_width: true,
        needs_measured_height: true,
        needs_iborder: true,
        needs_border_metrics: true,
        needs_iflexdisplayobject: true,
        needs_move: true,
        needs_set_actual_size: true,
        needs_to_string: true,
    };
    let out = generate_skin(&flags);
    assert!(out.contains("package skins"));
    assert!(out.contains("createUniqueName"));
    assert!(out.contains("borderMetrics"));
    assert!(out.contains("measuredWidth"));
    assert!(out.contains("setActualSize"));
    assert!(out.contains("displayObjectToString"));
    assert!(out.contains("import mx.core.EdgeMetrics;"));
}
