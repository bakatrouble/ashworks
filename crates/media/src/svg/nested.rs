//! Nested `<image>` SVG inlining (pre-parse preprocessor).
//!
//! Java rule (both-compiler probes): Batik vectorizes a
//! nested SVG document into the same graphics at the image's x/y.
//! With an inner `viewBox`, the viewBox fits the image rect per
//! `preserveAspectRatio` (probes: 30→50 scale 1.6667; `none` 60×30
//! scale 2,1). Without a viewBox the inner width/height viewport
//! renders at scale 1.0 anchored at rect x/y — even when the rect
//! aspect letterboxes (probed `t200,400` twips, not the
//! aspect-aligned origin).
//!
//! usvg 0.51 exposes none of rect/aspect/viewBox on the resulting
//! `ImageKind::SVG` node, so the fit cannot be recovered post-parse.
//! Following the `strip_empty_mask_refs` precedent, resolvable SVG
//! image hrefs are inlined before parsing: inner root children move
//! under `<g transform="…">` with the computed fit, and inner ids
//! are prefixed (with `url(#…)`/`href="#…"` rewritten) so id scopes
//! stay per-document like Batik's. Unresolvable/non-SVG hrefs are
//! left for usvg (raster nodes, missing-image fault paths).
//! Expansion repeats to a depth cap (self-referencing documents
//! stop; survivors surface as the shape.rs loud gate).
//! Residuals: `<style>`-element id selectors inside the inner
//! document are not rewritten; CDATA/comment scanning follows the
//! refscan precedent (comments skipped, CDATA not).

use super::api::maybe_decompress;
use super::refscan::{attr_value, defined_ids};
use std::borrow::Cow;
use std::path::Path;

/// Inline resolvable nested-SVG `<image>` hrefs up to 8 passes deep.
pub(crate) fn inline_nested_svgs<'a>(xml: &'a [u8], resources_dir: &Path) -> Cow<'a, [u8]> {
    let mut current: Vec<u8> = xml.to_vec();
    let mut counter = 0usize;
    for _ in 0..8 {
        let Some(next) = inline_pass(&current, resources_dir, &mut counter) else {
            break;
        };
        if next == current {
            break;
        }
        current = next;
    }
    if current == xml {
        Cow::Borrowed(xml)
    } else {
        Cow::Owned(current)
    }
}

// One left-to-right pass; `None` when nothing inlined.
fn inline_pass(xml: &[u8], resources_dir: &Path, counter: &mut usize) -> Option<Vec<u8>> {
    let lower = xml.to_ascii_lowercase();
    let mut out: Vec<u8> = Vec::with_capacity(xml.len());
    let mut last = 0usize;
    let mut i = 0usize;
    let mut replaced = false;
    while i < xml.len() {
        let lt = match lower[i..].iter().position(|&b| b == b'<') {
            Some(p) => p + i,
            None => break,
        };
        if lower[lt..].starts_with(b"<!--") {
            i = lower[lt..]
                .windows(3)
                .position(|w| w == b"-->")
                .map_or(xml.len(), |p| p + lt + 3);
            continue;
        }
        if !lower[lt..].starts_with(b"<image") {
            i = lt + 1;
            continue;
        }
        // `<image` must be a whole tag name (not `<imagefoo`).
        let name_end = lt + 6;
        if !matches!(
            lower.get(name_end),
            Some(b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>')
        ) {
            i = lt + 1;
            continue;
        }
        let gt = match lower[lt..].iter().position(|&b| b == b'>') {
            Some(p) => p + lt,
            None => break,
        };
        let tag = &xml[lt..=gt];
        let tag_lower = &lower[lt..=gt];
        let self_closing = tag_lower.len() >= 2 && tag_lower[tag_lower.len() - 2] == b'/';
        let end = if self_closing {
            gt + 1
        } else if let Some(close_gt) = find_close_image(&lower, gt + 1) {
            close_gt + 1
        } else {
            i = gt + 1;
            continue;
        };
        if let Some(replacement) = replacement_for(tag, tag_lower, resources_dir, *counter) {
            *counter += 1;
            out.extend_from_slice(&xml[last..lt]);
            out.extend_from_slice(replacement.as_bytes());
            last = end;
            replaced = true;
        }
        i = end;
    }
    if !replaced {
        return None;
    }
    out.extend_from_slice(&xml[last..]);
    Some(out)
}

fn find_close_image(lower: &[u8], from: usize) -> Option<usize> {
    let close = lower[from..]
        .windows(7)
        .position(|w| w == b"</image")
        .map(|p| p + from)?;
    lower[close..]
        .iter()
        .position(|&b| b == b'>')
        .map(|p| p + close)
}

// Replacement `<g …>…</g>` for one `<image>` tag, when its href
// resolves to an SVG document.
fn replacement_for(
    tag: &[u8],
    tag_lower: &[u8],
    resources_dir: &Path,
    counter: usize,
) -> Option<String> {
    let href = attr_value(tag, tag_lower, b"xlink:href")
        .or_else(|| attr_value(tag, tag_lower, b"href"))?;
    let href = String::from_utf8_lossy(href).trim().to_string();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let bytes = resolve_href(&href, resources_dir)?;
    let inner = parse_inner_doc(&bytes)?;
    let num = |name: &[u8]| -> f32 {
        attr_value(tag, tag_lower, name)
            .and_then(|v| String::from_utf8_lossy(v).parse().ok())
            .unwrap_or(0.0)
    };
    let (x, y, w, h) = (num(b"x"), num(b"y"), num(b"width"), num(b"height"));
    if w <= 0.0 || h <= 0.0 {
        // Zero-size image: usvg drops it (invalid rect); Java renders
        // nothing. Inline as empty so no node survives either way.
        return Some(String::new());
    }
    let aspect = attr_value(tag, tag_lower, b"preserveaspectratio")
        .map_or_else(String::new, |v| String::from_utf8_lossy(v).into_owned());
    let fit = fit_transform(inner.view_box, x, y, w, h, &aspect);
    let elem_tf = attr_value(tag, tag_lower, b"transform")
        .map(|v| String::from_utf8_lossy(v).trim().to_string())
        .filter(|s| !s.is_empty());
    let transform = if let Some(tf) = elem_tf {
        format!("{tf} {fit}")
    } else {
        fit
    };
    let prefix = format!("__nx{counter}_");
    let fragment = prefix_fragment_ids(&inner.fragment, &prefix);
    Some(format!(
        "<g transform=\"{transform}\">{}</g>",
        String::from_utf8_lossy(&fragment)
    ))
}

struct NestedSvgDoc {
    view_box: Option<(f32, f32, f32, f32)>,
    fragment: Vec<u8>,
}

// Root `<svg>` viewBox + children bytes of one nested document.
fn parse_inner_doc(bytes: &[u8]) -> Option<NestedSvgDoc> {
    let xml = maybe_decompress(bytes).ok()?;
    let lower = xml.to_ascii_lowercase();
    let root = lower.windows(4).position(|w| w == b"<svg")?;
    let after = root + 4;
    if !matches!(
        lower.get(after),
        Some(b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>')
    ) {
        return None;
    }
    let gt = lower[root..]
        .iter()
        .position(|&b| b == b'>')
        .map(|p| p + root)?;
    let tag = &xml[root..=gt];
    let tag_lower = &lower[root..=gt];
    let view_box = attr_value(tag, tag_lower, b"viewbox").and_then(|v| {
        let nums: Vec<f32> = String::from_utf8_lossy(v)
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
            .then_some((nums[0], nums[1], nums[2], nums[3]))
    });
    let self_closing = tag_lower.len() >= 2 && tag_lower[tag_lower.len() - 2] == b'/';
    if self_closing {
        return Some(NestedSvgDoc {
            view_box,
            fragment: Vec::new(),
        });
    }
    let close = lower.windows(5).rposition(|w| w == b"</svg")?;
    if close < gt {
        return None;
    }
    Some(NestedSvgDoc {
        view_box,
        fragment: xml[gt + 1..close].to_vec(),
    })
}

// viewBox-fit transform (no-viewBox: translate(x,y) at scale 1).
fn fit_transform(
    view_box: Option<(f32, f32, f32, f32)>,
    ix: f32,
    iy: f32,
    iw: f32,
    ih: f32,
    aspect: &str,
) -> String {
    let fmt = |v: f32| {
        let v = if v == 0.0 { 0.0 } else { v };
        format!("{v}")
    };
    let Some((vx, vy, vw, vh)) = view_box else {
        return format!("translate({} {})", fmt(ix), fmt(iy));
    };
    let tokens: Vec<&str> = aspect.split_whitespace().collect();
    let align = tokens.first().copied().unwrap_or("xMidYMid");
    if align == "none" {
        return format!(
            "translate({} {}) scale({} {}) translate({} {})",
            fmt(ix),
            fmt(iy),
            fmt(iw / vw),
            fmt(ih / vh),
            fmt(-vx),
            fmt(-vy)
        );
    }
    // align like `xMidYMax`: x-part at [1..4], y-part at [5..8].
    let (xpart, ypart) = if align.len() >= 8 {
        (&align[1..4], &align[5..8])
    } else {
        ("Mid", "Mid")
    };
    let slice = tokens.get(1).is_some_and(|t| *t == "slice");
    let s = if slice {
        (iw / vw).max(ih / vh)
    } else {
        (iw / vw).min(ih / vh)
    };
    let off = |part: &str, rect: f32, aligned: f32| match part {
        "Min" => 0.0,
        "Max" => rect - aligned,
        _ => (rect - aligned) / 2.0,
    };
    format!(
        "translate({} {}) scale({} {}) translate({} {})",
        fmt(ix + off(xpart, iw, vw * s)),
        fmt(iy + off(ypart, ih, vh * s)),
        fmt(s),
        fmt(s),
        fmt(-vx),
        fmt(-vy)
    )
}

// Prefix every inner-document id in `id=`/`url(#…)`/`href="#…"` uses.
fn prefix_fragment_ids(fragment: &[u8], prefix: &str) -> Vec<u8> {
    let ids = defined_ids(fragment);
    if ids.is_empty() {
        return fragment.to_vec();
    }
    let mut text = String::from_utf8_lossy(fragment).into_owned();
    for id in &ids {
        let p = format!("{prefix}{id}");
        for (from, to) in [
            (format!("id=\"{id}\""), format!("id=\"{p}\"")),
            (format!("id='{id}'"), format!("id='{p}'")),
            (format!("url(#{id})"), format!("url(#{p})")),
            (format!("url('#{id}')"), format!("url('#{p}')")),
            (format!("url(\"#{id}\")"), format!("url(\"#{p}\")")),
            (format!("href=\"#{id}\""), format!("href=\"#{p}\"")),
            (format!("href='#{id}'"), format!("href='#{p}'")),
        ] {
            text = text.replace(&from, &to);
        }
    }
    text.into_bytes()
}

// Resolve one image href to candidate document bytes (data URI or
// file under `resources_dir`); SVG-ness is decided by the caller
// sniffing the parsed root.
fn resolve_href(href: &str, resources_dir: &Path) -> Option<Vec<u8>> {
    if let Some(rest) = href.strip_prefix("data:") {
        let (header, payload) = rest.split_once(',')?;
        if header.split(';').any(|p| p == "base64") {
            decode_base64(payload)
        } else {
            Some(percent_decode(payload))
        }
    } else {
        let path = Path::new(href);
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            resources_dir.join(path)
        };
        std::fs::read(&joined)
            .ok()
            .or_else(|| std::fs::read(path).ok())
    }
}

fn percent_decode(payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |b: u8| -> Option<u8> {
                match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn decode_base64(payload: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = payload
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut nbits = 0u32;
    for &b in &clean {
        if b == b'=' {
            break;
        }
        acc = (acc << 6) | val(b)?;
        nbits += 6;
        if nbits >= 8 {
            nbits -= 8;
            out.push(((acc >> nbits) & 0xFF) as u8);
            acc &= (1u32 << nbits) - 1;
        }
    }
    Some(out)
}
