//! Approved diagnostics-shape mask (`DIAG-SHAPE`, fabricated comparator
//! only): two whole-stderr Java crash shapes collapse to the port's
//! clean one-line diagnostics, preserving the captured path /
//! destination id exactly. Exit codes, stdout, and every other stderr
//! shape stay byte-exact, and any deviation (different path/id, extra
//! or missing lines, non-frame lines, different second line) is left
//! unmasked so it still diverges. Python bless-side twins live in
//! `tests/fabricated/link-swc/gen/common.py` and
//! `tests/fabricated/cli-config/gen/common.py` (`mask_diag_shape` in
//! `norm`): a reference rebless therefore stores the canonical clean
//! text derived from the Java output, never hand-copied port output.

/// Canonicalize a whole-stderr diagnostic shape (see module doc).
/// Idempotent: the clean forms are fixed points.
#[must_use]
pub fn mask_diag_shape(text: &str) -> String {
    if let Some(canon) = bad_output_canon(text) {
        return canon;
    }
    if let Some(canon) = services_canon(text) {
        return canon;
    }
    if let Some(canon) = fontface_canon(text) {
        return canon;
    }
    if let Some(canon) = bad_attr_canon(text) {
        return canon;
    }
    text.to_string()
}

/// Java `ClassCastException` first line for a multi-src `@font-face`
/// collapses to the port's clean diagnostic, keeping the location
/// prefix and every following context line verbatim. Strict: the
/// generated-source token must contain `__embed__font_` and end with
/// the masked `<HASH>`, and the cast suffix must be exact and end
/// the line; anything else stays unmasked.
fn fontface_canon(text: &str) -> Option<String> {
    const MARKER: &str = ": Error: Unable to create source ";
    const SUFFIX: &str = ".: class java.lang.String cannot be cast to class \
        java.util.List (java.lang.String and java.util.List are in module \
        java.base of loader 'bootstrap')";
    let nl = text.find('\n')?;
    let (first, rest) = text.split_at(nl + 1);
    let at = first.find(MARKER)?;
    let tok_start = at + MARKER.len();
    let tok_end = tok_start + first[tok_start..].find(SUFFIX)?;
    let token = &first[tok_start..tok_end];
    if token.is_empty()
        || !token.contains("__embed__font_")
        || !token.ends_with("<HASH>")
        || token.contains(char::is_whitespace)
    {
        return None;
    }
    if !first[tok_end + SUFFIX.len()..].trim().is_empty() {
        return None;
    }
    Some(format!(
        "{}: Error: multiple @font-face sources are not supported\n{}",
        &first[..at],
        rest
    ))
}

/// Java transcoder class names in the unsupported-parameter shape
/// collapse to the port's Rust kind names. `JavaClass -> kind` pairs
/// verified against the SDK media package (`flex2.compiler.media.*`)
/// and the port's mime routing in `flex-media` (`transcoder_for` /
/// `embed_check`): renames are exact (e.g. `JPEGTranscoder` -> `Jpeg`,
/// `SoundTranscoder` -> `Mp3Sound` for `MimeMappings.MP3`). Strict:
/// only the `transcoding parameter '…' is not supported by '…'` shape
/// on a line is rewritten, and an unknown class leaves the whole
/// text unmasked (stack-frame mentions of the same classes are not
/// the shape and stay exact).
const JAVA_KIND_PAIRS: &[(&str, &str)] = &[
    // Suffixes after `flex2.compiler.media.` (the needle includes it).
    ("LosslessImageTranscoder", "LosslessImage"),
    ("JPEGTranscoder", "Jpeg"),
    ("FontTranscoder", "Font"),
    ("MovieTranscoder", "Movie"),
    ("PBJTranscoder", "Pbj"),
    ("SkinTranscoder", "Skin"),
    ("SVGTranscoder", "Svg"),
    ("XMLTranscoder", "Xml"),
    ("DataTranscoder", "Data"),
    ("SoundTranscoder", "Mp3Sound"),
];

fn bad_attr_canon(text: &str) -> Option<String> {
    const NEEDLE: &str = " is not supported by 'flex2.compiler.media.";
    if !text.contains(NEEDLE) {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut any = false;
    while let Some(at) = rest.find(NEEDLE) {
        let line_start = rest[..at].rfind('\n').map_or(0, |n| n + 1);
        if !rest[line_start..at].contains("transcoding parameter '") {
            return None;
        }
        let cls_start = at + NEEDLE.len();
        let rel_end = rest[cls_start..].find('\'')?;
        let class = &rest[cls_start..cls_start + rel_end];
        let kind = JAVA_KIND_PAIRS
            .iter()
            .find(|(java, _)| *java == class)
            .map(|(_, kind)| *kind)?;
        // Splice from just after the opening quote: the
        // `flex2.compiler.media.` prefix is dropped, kind replaces it.
        out.push_str(&rest[..cls_start - "flex2.compiler.media.".len()]);
        out.push_str(kind);
        rest = &rest[cls_start + rel_end..];
        any = true;
    }
    if !any {
        return None;
    }
    out.push_str(rest);
    Some(out)
}

const SERVICES_NPE_LINE: &str = "Error: Cannot invoke \"java.util.List.iterator()\" \
    because the return value of \
    \"flex2.compiler.config.ServicesDependenciesWrapper.getChannelClasses()\" is null";

fn services_canon(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.trim_end_matches('\n').lines().collect();
    if lines.len() != 2 || lines[1] != SERVICES_NPE_LINE {
        return None;
    }
    let id = lines[0]
        .strip_prefix("flex.messaging.config.ConfigurationException: Destination '")?
        .strip_suffix("' must specify at least one channel.")?;
    if id.is_empty() || id.contains('\'') {
        return None;
    }
    Some(format!(
        "Error: destination '{id}' must specify at least one channel.\n"
    ))
}

fn bad_output_canon(text: &str) -> Option<String> {
    let mut lines = text.trim_end_matches('\n').lines();
    let first = lines.next()?;
    let path = first
        .strip_prefix("java.io.FileNotFoundException: ")?
        .strip_suffix(" (No such file or directory)")?;
    if path.is_empty()
        || !std::path::Path::new(path)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tmp"))
    {
        return None;
    }
    let frames: Vec<&str> = lines.collect();
    if frames.is_empty() || !frames.iter().all(|f| is_java_frame(f)) {
        return None;
    }
    Some(format!(
        "error: cannot create output '{path}': No such file or directory\n"
    ))
}

/// `<tab>at <class>(<Native Method>|<file>.java:<digits>)` stack frames
/// only; anything else keeps the text unmasked.
fn is_java_frame(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("\tat ") else {
        return false;
    };
    let Some((klass, site)) = rest.split_once('(') else {
        return false;
    };
    if klass.is_empty() || klass.contains(char::is_whitespace) {
        return false;
    }
    let Some(site) = site.strip_suffix(')') else {
        return false;
    };
    if site == "Native Method" {
        return true;
    }
    site.rsplit_once(".java:").is_some_and(|(file, num)| {
        !file.is_empty() && !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::mask_diag_shape;

    const TRACE: &str = "java.io.FileNotFoundException: /nonexistent/dir/out.swc.tmp \
        (No such file or directory)\n\
        \tat java.io.FileOutputStream.open0(Native Method)\n\
        \tat flex2.tools.Compc.main(Compc.java:65)\n";
    const CLEAN_OUT: &str = "error: cannot create output \
        '/nonexistent/dir/out.swc.tmp': No such file or directory\n";
    const NPE: &str = "Error: Cannot invoke \"java.util.List.iterator()\" \
        because the return value of \
        \"flex2.compiler.config.ServicesDependenciesWrapper.getChannelClasses()\" \
        is null";

    #[test]
    fn java_shapes_collapse_preserving_path_and_id() {
        assert_eq!(mask_diag_shape(TRACE), CLEAN_OUT);
        assert_eq!(mask_diag_shape(CLEAN_OUT), CLEAN_OUT);
        let pair = format!(
            "flex.messaging.config.ConfigurationException: Destination 'MyDest' \
             must specify at least one channel.\n{NPE}\n"
        );
        assert_eq!(
            mask_diag_shape(&pair),
            "Error: destination 'MyDest' must specify at least one channel.\n"
        );
        let clean = "Error: destination 'MyDest' must specify at least one channel.\n";
        assert_eq!(mask_diag_shape(clean), clean);
    }

    #[test]
    fn deviations_stay_unmasked_and_sensitive() {
        // Extra line after the trace: not whole-shape, untouched.
        let extra = format!("{TRACE}extra\n");
        assert_eq!(mask_diag_shape(&extra), extra);
        // Non-frame line: untouched.
        let junk = TRACE.replace("Compc.main", "not a frame");
        assert_eq!(mask_diag_shape(&junk), junk);
        // Different destination id in the Java pair canonicalizes to
        // that id, so it still differs from the stored clean line.
        let pair = format!(
            "flex.messaging.config.ConfigurationException: Destination 'Other' \
             must specify at least one channel.\n{NPE}\n"
        );
        assert_ne!(
            mask_diag_shape(&pair),
            "Error: destination 'MyDest' must specify at least one channel.\n"
        );
        // Different second line: untouched.
        let bad2 = "flex.messaging.config.ConfigurationException: Destination 'MyDest' \
             must specify at least one channel.\nError: something else\n"
            .to_string();
        assert_eq!(mask_diag_shape(&bad2), bad2);
        // Unrelated text untouched.
        assert_eq!(mask_diag_shape("plain\n"), "plain\n");
    }

    #[test]
    fn s1_fontface_and_bad_attr_collapse() {
        let java_font = "<WORKDIR>/Main.css(2): Error: Unable to create source \
            Main__embed__font_MultiFace_medium_normal_<HASH>.: class \
            java.lang.String cannot be cast to class java.util.List \
            (java.lang.String and java.util.List are in module java.base \
            of loader 'bootstrap')\n\n  src: local(\"Arial\"), url(\"f.ttf\");\n";
        let clean_font = "<WORKDIR>/Main.css(2): Error: multiple @font-face \
            sources are not supported\n\n  src: local(\"Arial\"), url(\"f.ttf\");\n";
        assert_eq!(mask_diag_shape(java_font), clean_font);
        assert_eq!(mask_diag_shape(clean_font), clean_font);

        let java_attr = "<WORKDIR>/Main.as(4): col: 1: Error: transcoding \
            parameter 'bogusAttr' is not supported by \
            'flex2.compiler.media.LosslessImageTranscoder'\n\n\
            [Embed(source=\"a.png\", bogusAttr=\"1\")]\n^\n\n\
            <WORKDIR>/Main.as(4): col: 1: Error: Unable to transcode a.png.\n\n\n^\n";
        let clean_attr = java_attr.replace(
            "flex2.compiler.media.LosslessImageTranscoder",
            "LosslessImage",
        );
        assert_eq!(mask_diag_shape(java_attr), clean_attr);
        assert_eq!(mask_diag_shape(&clean_attr), clean_attr);
    }

    #[test]
    fn s1_shapes_stay_sensitive() {
        // Wrong cast suffix: untouched.
        let bad_font = "<WORKDIR>/Main.css(2): Error: Unable to create source \
            Main__embed__font_X_<HASH>.: something else\n";
        assert_eq!(mask_diag_shape(bad_font), bad_font);
        // Token without the masked hash: untouched.
        let no_hash = "<WORKDIR>/Main.css(2): Error: Unable to create source \
            Main__embed__font_X.: class java.lang.String cannot be cast to \
            class java.util.List (java.lang.String and java.util.List are in \
            module java.base of loader 'bootstrap')\n";
        assert_eq!(mask_diag_shape(no_hash), no_hash);
        // Unknown Java class in the shape: untouched.
        let unknown = "Error: transcoding parameter 'x' is not supported by \
            'flex2.compiler.media.MysteryTranscoder'\n";
        assert_eq!(mask_diag_shape(unknown), unknown);
        // Stack-frame mention (cm-i-cff-otf-00 shape): not the phrase, untouched.
        let frame =
            "\tat flex2.compiler.media.FontTranscoder.getDefineFont(FontTranscoder.java:270)\n";
        assert_eq!(mask_diag_shape(frame), frame);
        // Case-sensitive table: lowercase java class stays unmasked.
        let lower = "Error: transcoding parameter 'x' is not supported by \
            'flex2.compiler.media.jpegtranscoder'\n";
        assert_eq!(mask_diag_shape(lower), lower);
    }
}
