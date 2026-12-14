//! Java-parity comparator masks for the reference (golden) compare:
//! link-report element-run ordering and the `_embed_css_` mangled-name
//! trailing hash. Both rules are documented in
//! [`crate::normalize::ALLOWED_DIFFS`] (`LINK-DEP-ORDER`,
//! `EMBED-MANGLED-HASH`); anything they do not cover stays byte-exact.

/// Element kinds whose link-report lines `DependencyWalker.dump`
/// emits by iterating hash-backed collections: `<def>`/`<pre>`/`<dep>`
/// per script (`DependencyWalker.java:307`, `:311`, `:315` iterator
/// loops) and `<ext>`/`<missing>` under `<external-defs>`
/// (`DependencyWalker.java:326`, `:334`). `defs` itself is a
/// `HashMap` key set (`DependencyWalker.java:121`).
const ELEMENT_KINDS: &[&str] = &["def", "pre", "dep", "ext", "missing"];

/// Sort each maximal consecutive run of same-kind self-closing
/// element lines (`<def … />` etc.). Runs never merge across a
/// different kind or a non-element line, and line content is exact —
/// a different id set still diverges after sorting.
#[must_use]
pub(crate) fn sort_element_runs(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    let mut run_kind: Option<&'static str> = None;
    for line in text.split('\n') {
        match (element_kind(line), run_kind) {
            (Some(kind), Some(current)) if kind == current => run.push(line.to_string()),
            (Some(kind), _) => {
                run.sort();
                out.append(&mut run);
                run_kind = Some(kind);
                run.push(line.to_string());
            }
            (None, _) => {
                run.sort();
                out.append(&mut run);
                run_kind = None;
                out.push(line.to_string());
            }
        }
    }
    run.sort();
    out.append(&mut run);
    out.join("\n")
}

fn element_kind(line: &str) -> Option<&'static str> {
    let t = line.trim_start();
    if !t.trim_end().ends_with("/>") {
        return None;
    }
    for kind in ELEMENT_KINDS {
        if t.starts_with(&format!("<{kind} ")) || t.starts_with(&format!("<{kind}/>")) {
            return Some(*kind);
        }
    }
    None
}

/// Mask the trailing `_<digits>` segment (at least six digits) of
/// `_embed_css_` carrier names: `…_<HASH>`.
/// `AtEmbed.createMangledName(String, int)` appends
/// `'_' + Math.abs(hash)` (`AtEmbed.java:395`, scrubbing
/// `[^A-Za-z0-9]` to `_`), where the hash is `attrs.hashCode()`
/// (`AtEmbed.java:358`) xor the resolved file's `hashCode()`
/// (`AtEmbed.java:369`) — both over absolute resolved paths, so the
/// segment is bless-machine-specific by construction. Only the final
/// segment masks: the source/symbol stem before it (including the
/// resolved-source segment `AtEmbed.java:213` appends, separately
/// handled for the one carrier that needs it) stays byte-exact, as
/// does every name without the literal `_embed_css_` carrier.
#[must_use]
pub(crate) fn mask_embed_css_trailing_hash(s: &str) -> String {
    const MARKER: &str = "_embed_css_";
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(MARKER) {
        let token_start = at;
        let after = &rest[token_start + MARKER.len()..];
        let token_len = MARKER.len()
            + after
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$')
                .count();
        let token = &rest[token_start..token_start + token_len];
        let tail = &rest[token_start + token_len..];
        out.push_str(&rest[..token_start]);
        match trailing_hash_segment(token) {
            Some(cut) if embed_name_boundary(tail.chars().next()) => {
                out.push_str(&token[..cut]);
                out.push_str("_<HASH>");
            }
            _ => out.push_str(token),
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

/// Byte offset in `token` of the `_` starting a trailing
/// `_<digits{6,}>` segment, when the final `_`-segment is all digits.
fn trailing_hash_segment(token: &str) -> Option<usize> {
    let cut = token.rfind('_')?;
    let digits = &token[cut + 1..];
    if digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_digit()) && cut > 0 {
        Some(cut)
    } else {
        None
    }
}

fn embed_name_boundary(next: Option<char>) -> bool {
    matches!(
        next,
        None | Some(
            '.' | '"' | '\'' | ':' | ',' | ')' | ']' | ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'
        )
    )
}
