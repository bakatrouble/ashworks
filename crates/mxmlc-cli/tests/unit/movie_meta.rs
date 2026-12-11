//! `movie` metadata/settings tests: `[SWF]` probing, MXML root,
//! color/dimension parsing and settings precedence — all through the public
//! `movie::meta`/`movie::settings` functions.

use mxmlc_cli::movie::meta::{parse_color, probe_mxml_root, probe_swf_meta};
use mxmlc_cli::movie::settings::resolve_movie_settings;
use mxmlc_cli::movie::DEFAULT_BACKGROUND;
use mxmlc_cli::movie::{MovieOverrides, MovieSettings, SwfMeta};
use mxmlc_cli::staging::ExtraConfig;

fn extra_with(size: Option<(&str, &str)>, bg: Option<&str>) -> ExtraConfig {
    ExtraConfig {
        default_size: size.map(|(w, h)| (w.to_string(), h.to_string())),
        default_background_color: bg.map(str::to_string),
        ..ExtraConfig::default()
    }
}

#[test]
fn swf_meta_parses_quoted_pairs() {
    let meta = probe_swf_meta("[SWF(backgroundColor=\"0x0000FF\", width=\"176\", height=\"81\")]");
    assert_eq!(meta.background_color.as_deref(), Some("0x0000FF"));
    assert_eq!(meta.width.as_deref(), Some("176"));
    assert_eq!(meta.height.as_deref(), Some("81"));
    assert!(meta.page_title.is_none());
}

#[test]
fn swf_meta_parses_bare_and_single_quoted_values() {
    let meta = probe_swf_meta("[SWF(width=800, pageTitle='My App', frameRate='30')]");
    assert_eq!(meta.width.as_deref(), Some("800"));
    assert_eq!(meta.page_title.as_deref(), Some("My App"));
    assert_eq!(meta.frame_rate.as_deref(), Some("30"));
}

#[test]
fn swf_meta_absent_or_unterminated_is_empty() {
    assert_eq!(probe_swf_meta("package { }"), SwfMeta::default());
    assert_eq!(probe_swf_meta("[SWF(width=\"10\""), SwfMeta::default());
    // First complete block wins; unknown keys are ignored.
    let meta = probe_swf_meta("[SWF(width=\"10\", bogus=\"x\")]");
    assert_eq!(meta.width.as_deref(), Some("10"));
}

#[test]
fn colors_parse_hex_hash_and_decimal() {
    assert_eq!(parse_color("0x0000FF"), Some((0, 0, 255)));
    assert_eq!(parse_color("#EEEEEE"), Some((0xEE, 0xEE, 0xEE)));
    assert_eq!(parse_color("16711680"), Some((255, 0, 0)));
    assert_eq!(parse_color("banana"), None);
    assert_eq!(parse_color("0xZZZZZZ"), None);
}

#[test]
fn mxml_root_reports_local_name_and_background() {
    let text = "<?xml version=\"1.0\"?>\n<!-- comment -->\n<mx:Canvas \
            xmlns:mx=\"library://ns.adobe.com/flex/mx\" backgroundColor=\"#EEEEEE\" \
            width=\"200\" height=\"200\">";
    let (local, bg) = probe_mxml_root(text).expect("root");
    assert_eq!(local, "Canvas");
    assert_eq!(bg.as_deref(), Some("#EEEEEE"));
}

#[test]
fn mxml_root_skips_prolog_and_pi() {
    let text = "<?xml version=\"1.0\"?>\n<s:Application xmlns:s=\"x\">\n</s:Application>";
    let (local, bg) = probe_mxml_root(text).expect("root");
    assert_eq!(local, "Application");
    assert!(bg.is_none());
    assert!(probe_mxml_root("   \n   ").is_none());
}

#[test]
fn settings_precedence_is_meta_over_cli_over_config_over_default() {
    let meta = SwfMeta {
        width: Some("176".to_string()),
        ..SwfMeta::default()
    };
    let cli = MovieOverrides {
        size: Some((800, 600)),
        background: Some((1, 2, 3)),
        ..MovieOverrides::default()
    };
    let extra = extra_with(Some(("500", "375")), Some("0xFFFFFF"));
    let settings = resolve_movie_settings(&meta, Some("#EEEEEE"), &cli, &extra);
    // `[SWF]` width wins; CLI height wins (meta has none); meta has no
    // background so the MXML root attr wins over CLI/config.
    assert_eq!((settings.width, settings.height), (176, 600));
    assert_eq!(settings.background, (0xEE, 0xEE, 0xEE));
}

#[test]
fn settings_fall_back_to_baked_defaults() {
    let settings = resolve_movie_settings(
        &SwfMeta::default(),
        None,
        &MovieOverrides::default(),
        &ExtraConfig::default(),
    );
    assert_eq!(settings, MovieSettings::default());
}

#[test]
fn settings_invalid_values_fall_back_silently() {
    let meta = SwfMeta {
        width: Some("huge".to_string()),
        background_color: Some("banana".to_string()),
        ..SwfMeta::default()
    };
    let settings = resolve_movie_settings(
        &meta,
        None,
        &MovieOverrides::default(),
        &ExtraConfig::default(),
    );
    assert_eq!((settings.width, settings.height), (500, 375));
    assert_eq!(settings.background, DEFAULT_BACKGROUND);
}
