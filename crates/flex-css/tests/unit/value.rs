use flex_css::value::{
    absolute_size, function_value, hash_to_color, ident_value, length_to_px, named_color,
    rgb_function, time_to_int,
};
use flex_css::CssValue;

#[test]
fn standard_and_halo_colors() {
    assert_eq!(named_color("red"), Some("0xFF0000"));
    assert_eq!(named_color("White"), Some("0xFFFFFF"));
    assert_eq!(named_color("haloGreen"), Some("0x80FF4D"));
    assert_eq!(named_color("cyan"), Some("0x00FFFF"));
    assert_eq!(named_color("nope"), None);
}

#[test]
fn hash_colors() {
    assert_eq!(hash_to_color("FFFCEC"), Some("0xFFFCEC".into()));
    assert_eq!(hash_to_color("222"), Some("0x222222".into()));
    assert_eq!(hash_to_color("zzzzzz"), None);
}

#[test]
fn lengths() {
    assert_eq!(length_to_px(11.0, "px"), Some(11));
    assert_eq!(length_to_px(1.0, "in"), Some(72));
    assert_eq!(length_to_px(2.54, "cm"), Some(72));
    assert_eq!(length_to_px(12.0, "pt"), Some(12));
    assert_eq!(length_to_px(1.0, "em"), None);
    assert_eq!(absolute_size("xx-small"), Some(7));
}

#[test]
fn times() {
    assert_eq!(time_to_int(250.0, "ms"), Some(250));
    assert_eq!(time_to_int(2.0, "s"), Some(120));
    assert_eq!(time_to_int(1.0, "px"), None);
}

#[test]
fn rgb() {
    assert_eq!(
        rgb_function(&["255".into(), "0".into(), "0".into()]),
        Some("0xFF0000".into())
    );
    assert_eq!(
        rgb_function(&["100%".into(), "0%".into(), "0%".into()]),
        Some("0xFF0000".into())
    );
}

#[test]
fn idents() {
    assert_eq!(
        ident_value("color", "red"),
        Ok(CssValue::Color("0xFF0000".into()))
    );
    assert_eq!(ident_value("x", "true"), Ok(CssValue::Bool(true)));
    assert_eq!(
        ident_value("font-weight", "bold"),
        Ok(CssValue::IdentQuoted("\"bold\"".into()))
    );
}

#[test]
fn unknown_function_rejected() {
    assert!(function_value("x", "gradient", vec![]).is_err());
}
