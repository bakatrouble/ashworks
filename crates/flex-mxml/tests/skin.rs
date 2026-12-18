//! Skin-class golden tests (`SkinClass.vm` port).
//!
//! Each `SkinFlags` combo must generate the exact AS3 in
//! `tests/snapshots/gen/skin-*.as` (`BLESS=1` regenerates).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::env;
use std::fs;
use std::path::PathBuf;

use flex_mxml::skin::{SkinFlags, generate_skin};

/// Package dir at run time (`CARGO_MANIFEST_DIR` is set by cargo
/// test/nextest; never bake it at compile time — FLEX-262).
/// Fallback for direct binary execution: nearest cwd ancestor
/// holding a `Cargo.toml`.
fn manifest_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        assert!(
            dir.pop(),
            "CARGO_MANIFEST_DIR unset and no Cargo.toml above cwd; run via cargo test/nextest"
        );
    }
}

fn snap(name: &str) -> PathBuf {
    manifest_dir()
        .join("tests")
        .join("snapshots")
        .join("gen")
        .join(format!("{name}.as"))
}

fn check(flags: &SkinFlags, name: &str) {
    let generated = generate_skin(flags);
    let path = snap(name);
    if env::var("BLESS").is_ok() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &generated).unwrap();
        return;
    }
    let blessed = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing snapshot for {name}; run with BLESS=1"));
    assert_eq!(generated, blessed, "AS3 diff for {name}");
}

#[test]
fn skin_minimal() {
    let flags = SkinFlags::minimal("", "MySkin", "spark.components.supportClasses.Skin");
    check(&flags, "skin-minimal");
}

#[test]
fn skin_full() {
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
    check(&flags, "skin-full");
}

#[test]
fn skin_border_only() {
    let mut flags = SkinFlags::minimal("skins", "BorderSkin", "mx.core.UIComponent");
    flags.needs_iborder = true;
    flags.needs_border_metrics = true;
    check(&flags, "skin-border");
}
