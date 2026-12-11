// SPDX-License-Identifier: LGPL-3.0-or-later
//! Transplant plan: which app ABC each replacement merges into.
//! Lazy per-tag ABC parsing with a cache, routing, parallel rebuilds,
//! untouched-tag identity check, and output validation.
use crate::delete::{fresh_classes, script_trait_keys, Valve};
use crate::merge::{transplant_replace_batch, MergeReport};
use crate::splice::{
    join_doabc2, parse_abc, parse_swf, split_doabc2, write_swf_tags, FreshFile, SwfFile, TagOut,
    TAG_DO_ABC2,
};
use rayon::prelude::*;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use swf::avm2::types::AbcFile;

pub use crate::spec::{parse_replace_spec, Replace};

#[derive(Debug)]
pub enum PlanError {
    Valve { source: Valve, context: String },
    Other(String),
}

impl std::fmt::Display for PlanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Valve { source, context } => write!(f, "VALVE {source} in {context}"),
            Self::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl From<String> for PlanError {
    fn from(msg: String) -> Self {
        Self::Other(msg)
    }
}

impl From<&str> for PlanError {
    fn from(msg: &str) -> Self {
        Self::Other(msg.to_string())
    }
}

#[must_use]
pub fn expect_key(dotted: &str) -> (Vec<u8>, Vec<u8>) {
    match dotted.rsplit_once('.') {
        Some((ns, name)) => (ns.as_bytes().to_vec(), name.as_bytes().to_vec()),
        None => (Vec::new(), dotted.as_bytes().to_vec()),
    }
}

/// One app DoABC2 tag: container location plus a parse-once ABC cache.
struct AppTag {
    idx: usize,
    flags: u32,
    name: Vec<u8>,
    range: Range<usize>,
    cached: Option<AbcFile>,
}

pub struct AppSet {
    sw: SwfFile,
    tags: Vec<AppTag>,
    default_pos: usize,
}

impl AppSet {
    /// Load the container and index every DoABC2 tag; locate `--main`.
    pub fn load(app_path: &str, main_tag: &str) -> Result<Self, PlanError> {
        let app_data = std::fs::read(app_path).map_err(|e| format!("read {app_path}: {e}"))?;
        let sw = parse_swf(&app_data).map_err(|e| e.to_string())?;
        let base = sw.data.as_ptr() as usize;
        let mut tags = Vec::new();
        let mut default_pos = None;
        for (i, loc) in sw.tags.iter().enumerate() {
            if loc.code != TAG_DO_ABC2 {
                continue;
            }
            let payload = &sw.data[loc.range.clone()];
            let (flags, name, rel) = split_doabc2(payload).map_err(|e| e.to_string())?;
            if name == main_tag.as_bytes() {
                if default_pos.is_some() {
                    return Err(format!("multiple DoABC2 tags named {main_tag}").into());
                }
                default_pos = Some(tags.len());
            }
            let start = payload.as_ptr() as usize - base + rel.start;
            tags.push(AppTag {
                idx: i,
                flags,
                name,
                range: start..start + rel.len(),
                cached: None,
            });
        }
        let default_pos = default_pos
            .ok_or_else(|| PlanError::Other(format!("no DoABC2 tag named {main_tag}")))?;
        Ok(Self {
            sw,
            tags,
            default_pos,
        })
    }

    fn abc_at(&mut self, pos: usize) -> Result<&AbcFile, PlanError> {
        if self.tags[pos].cached.is_none() {
            let bytes = &self.sw.data[self.tags[pos].range.clone()];
            let parsed = parse_abc(bytes).map_err(|e| e.to_string())?;
            self.tags[pos].cached = Some(parsed);
        }
        self.tags[pos]
            .cached
            .as_ref()
            .ok_or("internal: ABC cache empty".into())
    }

    fn abc_mut(&mut self, pos: usize) -> Result<&mut AbcFile, PlanError> {
        if self.tags[pos].cached.is_none() {
            let bytes = &self.sw.data[self.tags[pos].range.clone()];
            let parsed = parse_abc(bytes).map_err(|e| e.to_string())?;
            self.tags[pos].cached = Some(parsed);
        }
        self.tags[pos]
            .cached
            .as_mut()
            .ok_or("internal: ABC cache empty".into())
    }
}

/// Select the target ABC: expected class if given, else mxmlc's last.
pub fn select_target<'a>(
    abcs: &[&'a AbcFile],
    expected: Option<&str>,
    fresh_path: &str,
) -> Result<&'a AbcFile, PlanError> {
    match expected {
        Some(dotted) => {
            let (ns, name) = expect_key(dotted);
            let mut found = None;
            for (i, abc) in abcs.iter().enumerate() {
                // Lenient: dependency ABCs can carry class definitions the
                // key resolver rejects (non-QName names); the transplant
                // itself still resolves strictly.
                let keys = fresh_classes(abc);
                if keys
                    .iter()
                    .any(|(_, k_ns, k_name)| *k_ns == ns && *k_name == name)
                {
                    if found.is_some() {
                        eprintln!("warning: {dotted} defined by several ABCs; using first");
                        break;
                    }
                    found = Some(i);
                }
            }
            let i = found.ok_or_else(|| {
                PlanError::Other(format!(
                    "{fresh_path} defines no {dotted} ({} ABCs)",
                    abcs.len()
                ))
            })?;
            Ok(abcs[i])
        }
        None => abcs
            .last()
            .copied()
            .ok_or_else(|| PlanError::Other(format!("internal: {fresh_path} parsed zero ABCs"))),
    }
}

#[must_use]
pub fn route(
    names: &[Vec<u8>],
    abcs: &[&AbcFile],
    expected: Option<&str>,
    default_pos: usize,
) -> usize {
    let mut pos = default_pos;
    if let Some(dotted) = expected {
        let (ns, name) = expect_key(dotted);
        let mut hits = Vec::new();
        for (p, abc) in abcs.iter().enumerate() {
            let keys: HashSet<_> = script_trait_keys(&abc.constant_pool, &abc.scripts)
                .into_iter()
                .flat_map(|(_, ks)| ks)
                .collect();
            if keys
                .iter()
                .any(|(_, k_ns, k_name)| *k_ns == ns && *k_name == name)
            {
                hits.push(p);
            }
        }
        if hits.len() > 1 {
            eprintln!("warning: {dotted} defined by several tags; using first");
        }
        if let Some(&p) = hits.first() {
            pos = p;
        }
        if names[pos] != names[default_pos] {
            eprintln!(
                "routing {dotted} to tag {:?} (default {:?})",
                String::from_utf8_lossy(&names[pos]),
                String::from_utf8_lossy(&names[default_pos]),
            );
        }
    }
    pos
}

/// Serialize modified tags in parallel; untouched tags stay borrowed.
fn serialize_modified(
    app: &mut AppSet,
    modified: &HashSet<usize>,
) -> Result<HashMap<usize, Vec<u8>>, PlanError> {
    let mut jobs: Vec<(usize, u32, Vec<u8>, AbcFile)> = Vec::new();
    for t in &mut app.tags {
        if modified.contains(&t.idx) {
            let abc = t.cached.take().ok_or("internal: modified ABC not parsed")?;
            jobs.push((t.idx, t.flags, t.name.clone(), abc));
        }
    }
    let built: Vec<Result<(usize, Vec<u8>), PlanError>> = jobs
        .into_par_iter()
        .map(|(idx, flags, name, abc)| {
            let mut new_abc = Vec::new();
            swf::avm2::write::Writer::new(&mut new_abc)
                .write(abc)
                .map_err(|e| {
                    PlanError::Other(format!(
                        "serialize ABC {:?}: {e}",
                        String::from_utf8_lossy(&name)
                    ))
                })?;
            Ok((idx, join_doabc2(flags, &name, &new_abc)))
        })
        .collect();
    let mut out = HashMap::new();
    for r in built {
        let (idx, payload) = r?;
        out.insert(idx, payload);
    }
    Ok(out)
}

/// Validate the output: re-parse, re-parse merged ABCs, untouched identical.
fn validate_output(out: &[u8], app: &AppSet, modified: &HashSet<usize>) -> Result<(), PlanError> {
    let back = parse_swf(out).map_err(|e| format!("re-parse output: {e}"))?;
    if back.len() != app.sw.len() {
        return Err("internal: tag count changed by merge".into());
    }
    for t in &app.tags {
        let tag = back.tag(t.idx);
        if modified.contains(&t.idx) {
            let range = split_doabc2(tag.payload).map_err(|e| e.to_string())?.2;
            parse_abc(&tag.payload[range])
                .map_err(|e| format!("re-parse ABC {:?}: {e}", String::from_utf8_lossy(&t.name)))?;
        } else {
            let orig = &app.sw.data[app.sw.tags[t.idx].range.clone()];
            if tag.code != app.sw.tags[t.idx].code || tag.payload != orig {
                return Err(PlanError::Other(format!(
                    "internal: untouched tag {} changed",
                    t.idx
                )));
            }
        }
    }
    Ok(())
}

/// Transplant every `--replace` file; validated in memory before writing.
#[allow(
    clippy::too_many_lines,
    reason = "route-then-batch per tag plus output assembly"
)]
pub fn run(
    app_path: &str,
    main_tag: &str,
    replaces: &[Replace],
    out_path: &str,
) -> Result<(), PlanError> {
    let mut app = AppSet::load(app_path, main_tag)?;
    let names: Vec<Vec<u8>> = app.tags.iter().map(|t| t.name.clone()).collect();
    let default_pos = app.default_pos;

    // Preload containers in parallel; ABCs parse lazily in CLI order.
    let fresh_lists: Vec<Result<FreshFile, PlanError>> = replaces
        .par_iter()
        .map(|r| {
            let fresh_data = std::fs::read(&r.swf)
                .map_err(|e| PlanError::Other(format!("read {}: {e}", r.swf)))?;
            FreshFile::parse(&fresh_data).map_err(|e| PlanError::Other(format!("{}: {e}", r.swf)))
        })
        .collect();
    let mut fresh_lists = fresh_lists.into_iter();

    let t0 = std::time::Instant::now();
    // Route every replace to its tag first (pure over parsed ABCs).
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut order: Vec<usize> = Vec::new();
    let mut targets: Vec<FreshFile> = Vec::with_capacity(replaces.len());
    let mut target_idx: Vec<usize> = Vec::with_capacity(replaces.len());
    for (ri, rep) in replaces.iter().enumerate() {
        let mut fresh = fresh_lists
            .next()
            .ok_or("internal: preload count matches replaces")??;
        for i in 0..fresh.len() {
            fresh.abc(i).map_err(|e| format!("{}: {e}", rep.swf))?;
        }
        let refs: Vec<&AbcFile> = (0..fresh.len())
            .map(|i| {
                fresh
                    .cached(i)
                    .ok_or_else(|| PlanError::Other("internal: ABC cache empty".to_string()))
            })
            .collect::<Result<_, _>>()?;
        let picked = select_target(&refs, rep.class.as_deref(), &rep.swf)?;
        let ti = refs
            .iter()
            .position(|a| std::ptr::eq(*a, picked))
            .ok_or("internal: selected ABC not in file")?;
        for p in 0..app.tags.len() {
            app.abc_at(p)?;
        }
        let app_refs: Vec<&AbcFile> = (0..app.tags.len())
            .map(|p| {
                app.tags[p]
                    .cached
                    .as_ref()
                    .ok_or_else(|| PlanError::Other("internal: ABC cache empty".to_string()))
            })
            .collect::<Result<_, _>>()?;
        let pos = route(&names, &app_refs, rep.class.as_deref(), default_pos);
        if !groups.contains_key(&pos) {
            order.push(pos);
        }
        groups.entry(pos).or_default().push(ri);
        targets.push(fresh);
        target_idx.push(ti);
    }
    let mut modified: HashSet<usize> = HashSet::new();
    let mut total = MergeReport::default();
    for pos in order {
        let ris = &groups[&pos];
        let fresh_refs: Vec<&AbcFile> = ris
            .iter()
            .map(|&ri| {
                targets[ri]
                    .cached(target_idx[ri])
                    .ok_or_else(|| PlanError::Other("internal: ABC cache empty".to_string()))
            })
            .collect::<Result<_, _>>()?;
        let abc = app.abc_mut(pos)?;
        let reps = transplant_replace_batch(abc, &fresh_refs).map_err(|(s, fi)| {
            let ctx = replaces[ris[fi]].swf.clone();
            PlanError::Valve {
                source: s,
                context: ctx,
            }
        })?;
        modified.insert(app.tags[pos].idx);
        for (&ri, rep) in ris.iter().zip(reps) {
            total += rep;
            eprintln!("transplant {}: {rep}", replaces[ri].swf);
        }
    }

    eprintln!("phase transplant-loop: {:?}", t0.elapsed());
    let t1 = std::time::Instant::now();
    let mut rebuilt = serialize_modified(&mut app, &modified)?;

    // Assemble: untouched tags borrow; only rebuilt payloads are owned.
    let mut tags: Vec<TagOut<'_>> = Vec::with_capacity(app.sw.len());
    for (i, loc) in app.sw.tags.iter().enumerate() {
        if let Some(payload) = rebuilt.remove(&i) {
            tags.push(TagOut {
                code: loc.code,
                payload: Cow::Owned(payload),
                long: loc.long,
            });
        } else {
            tags.push(TagOut {
                code: loc.code,
                payload: Cow::Borrowed(&app.sw.data[loc.range.clone()]),
                long: loc.long,
            });
        }
    }
    let out = write_swf_tags(&app.sw.header, &tags).map_err(|e| e.to_string())?;
    validate_output(&out, &app, &modified)?;
    eprintln!("phase serialize+write: {:?}", t1.elapsed());
    std::fs::write(out_path, &out).map_err(|e| format!("write {out_path}: {e}"))?;
    println!("OK {total} out={out_path}");
    Ok(())
}
