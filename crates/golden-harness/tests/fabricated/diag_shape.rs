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
    text.to_string()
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
}
