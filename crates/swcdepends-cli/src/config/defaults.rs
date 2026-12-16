//! `DefaultsConfigurator.loadDefaults` seed values
//! (`DefaultsConfigurator.java` — common defaults plus the
//! mxmlc extras).

use super::Buffer;

pub(super) const SOURCE_DEFAULTS: &str = "defaults";

pub(super) fn seed_defaults(buf: &mut Buffer) {
    let set = |buf: &mut Buffer, var: &str, vals: &[&str]| {
        let args: Vec<String> = vals.iter().map(|s| (*s).to_string()).collect();
        let _ = buf.set_var(var, args, SOURCE_DEFAULTS, -1, None, false);
    };
    // DefaultsConfigurator.loadCommonDefaults + loadDefaults (mxmlc).
    set(buf, "target-player", &["11.1"]);
    set(buf, "swf-version", &["14"]);
    for var in [
        "compiler.accessible",
        "compiler.es",
        "compiler.mobile",
        "compiler.verbose-stacktraces",
        "compiler.show-dependency-warnings",
        "compiler.keep-generated-actionscript",
        "compiler.keep-generated-signatures",
        "compiler.disable-incremental-optimizations",
        "compiler.allow-source-path-overlap",
    ] {
        set(buf, var, &["false"]);
    }
    for var in [
        "lazy-init",
        "compiler.omit-trace-statements",
        "compiler.optimize",
        "compiler.strict",
        "compiler.show-actionscript-warnings",
        "compiler.as3",
        "compiler.show-deprecation-warnings",
        "compiler.show-shadowed-device-font-warnings",
        "compiler.show-binding-warnings",
        "compiler.fonts.advanced-anti-aliasing",
        "generate-frame-loader",
        "use-network",
    ] {
        set(buf, var, &["true"]);
    }
    set(buf, "debug-password", &[""]);
    set(buf, "framework", &["halo"]);
    set(
        buf,
        "compiler.theme",
        &["${flexlib}/themes/Spark/spark.css"],
    );
    set(buf, "compiler.locale", &[&default_locale()]);
    set(
        buf,
        "compiler.translation-format",
        &["flex2.compiler.i18n.PropertyTranslationFormat"],
    );
    set(buf, "default-frame-rate", &["24"]);
    set(buf, "default-background-color", &["0xFFFFFF"]);
    set(buf, "default-size", &["500", "375"]);
    set(buf, "load-config", &["${flexlib}/${configname}-config.xml"]);
    set(buf, "default-script-limits", &["1000", "60"]);
    set(buf, "compiler.fonts.max-cached-fonts", &["20"]);
    set(buf, "compiler.fonts.max-glyphs-per-face", &["1000"]);
    set(
        buf,
        "compiler.fonts.managers",
        &["flash.fonts.JREFontManager", "flash.fonts.BatikFontManager"],
    );
    // Non-Windows/macOS branch of loadCommonDefaults.
    set(
        buf,
        "compiler.fonts.local-fonts-snapshot",
        &["${flexlib}/localFonts.ser"],
    );
    set(buf, "compiler.debug", &["false"]);
    set(buf, "compiler.use-resource-bundle-metadata", &["true"]);
}

/// JVM default locale string (`Locale.getDefault().toString()`):
/// derived from `LC_ALL`/`LANG` (encoding and modifier stripped);
/// `C`/`POSIX`/empty/unparseable fall back to `en_US` on this host
/// (the reference JVM resolves uninstalled locales the same way).
#[must_use]
pub fn default_locale() -> String {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(key)
            && let Some(loc) = normalize_locale(&v)
        {
            return loc;
        }
    }
    "en_US".to_string()
}

fn normalize_locale(v: &str) -> Option<String> {
    let base = v.split(['.', '@']).next()?.trim();
    if base.is_empty() || base == "C" || base == "POSIX" {
        return None;
    }
    let parts: Vec<&str> = base.split('_').collect();
    let lang_ok = !parts[0].is_empty()
        && parts[0].len() <= 8
        && parts[0].chars().all(|c| c.is_ascii_alphabetic());
    if !lang_ok {
        return None;
    }
    Some(base.to_string())
}
