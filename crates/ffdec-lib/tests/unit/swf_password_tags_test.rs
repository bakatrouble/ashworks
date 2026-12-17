// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-38 tests: `MD5Crypt` known answers
//! and the `PasswordTag` implementations.

use ffdec_lib::flash::helpers::md5_crypt::{
    check_password, crypt_apache_with_salt, crypt_with_salt,
};
use ffdec_lib::flash::tags::base::password_tag::PasswordTag;
use ffdec_lib::flash::tags::enable_debugger_tag::EnableDebuggerTag;
use ffdec_lib::flash::tags::enable_debugger2_tag::EnableDebugger2Tag;
use ffdec_lib::flash::tags::enable_telemetry_tag::EnableTelemetryTag;
use ffdec_lib::flash::tags::protect_tag::ProtectTag;

#[test]
fn md5_crypt_known_answers() {
    // OpenSSL `passwd -1` vectors.
    assert_eq!(
        crypt_with_salt("password", "salt"),
        "$1$salt$qJH7.N4xYta3aEG/dfqo/0"
    );
    assert_eq!(
        crypt_with_salt("", "salt"),
        "$1$salt$UsdFqFVB.FsuinRDK5eE.."
    );
    assert_eq!(
        crypt_with_salt("password", "abcd1234"),
        "$1$abcd1234$Kx528z52Ohx1JLSzliZmw0"
    );
    // OpenSSL `passwd -apr1` vector.
    assert_eq!(
        crypt_apache_with_salt("password", "salt"),
        "$apr1$salt$Xxd1irWT9ycqoYxGFn4cb."
    );
}

#[test]
fn md5_crypt_check_and_salt_rules() {
    let hash = crypt_with_salt("password", "salt");
    assert!(check_password("password", &hash));
    assert!(!check_password("wrong", &hash));
    assert!(check_password(
        "password",
        &crypt_apache_with_salt("password", "salt")
    ));
    assert!(!check_password("password", "not-a-hash"));
    // Salt truncates to 8 chars; a magic prefix is stripped.
    assert_eq!(
        crypt_with_salt("password", "abcd1234EXTRA"),
        crypt_with_salt("password", "abcd1234")
    );
    assert_eq!(
        crypt_with_salt("password", "$1$salt"),
        crypt_with_salt("password", "salt")
    );
}

#[test]
fn protect_and_debugger_password_tags() {
    // Protect fresh ctor: empty hash (Java `passwordHash = ""`).
    let mut protect = ProtectTag::new();
    assert_eq!(protect.password_hash, "");
    protect.set_password("secret");
    assert!(protect.password_hash.starts_with("$1$"));
    assert_eq!(protect.password_hash.len(), 28);
    // Empty stored hash can never equal the 28-char crypt (the
    // upstream fresh-salt comparison is otherwise random).
    protect.password_hash = String::new();
    assert!(!protect.has_password("secret"));

    // EnableDebugger/2 fresh ctors call setPassword("").
    let mut debugger = EnableDebuggerTag::new();
    let hash = debugger.password_hash.as_deref().unwrap_or("");
    assert!(hash.starts_with("$1$"));
    assert_eq!(hash.len(), 28);
    debugger.set_password("secret");
    assert!(
        debugger
            .password_hash
            .as_deref()
            .unwrap_or("")
            .starts_with("$1$")
    );
    // Null hash: Java NPEs; the port returns false.
    debugger.password_hash = None;
    assert!(!debugger.has_password("secret"));

    let debugger2 = EnableDebugger2Tag::new();
    assert!(
        debugger2
            .password_hash
            .as_deref()
            .unwrap_or("")
            .starts_with("$1$")
    );
}

#[test]
fn telemetry_sha256_password_tag() {
    // SHA-256("") lowercase hex.
    let mut telemetry = EnableTelemetryTag::new();
    assert_eq!(
        telemetry.password_hash.as_deref(),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
    assert!(telemetry.has_password(""));
    telemetry.set_password("password");
    assert_eq!(
        telemetry.password_hash.as_deref(),
        Some("5e884898da28047151d0e56f8dc6292773603d0d6aabbdd62a11ef721d1542d8")
    );
    assert!(telemetry.has_password("password"));
    assert!(!telemetry.has_password("wrong"));
}
