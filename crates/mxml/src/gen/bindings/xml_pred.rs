//! Filter-predicate (`xdata.item.(…)`) sides: binary-operand splits
//! and per-side watcher chains/id simulation. Inside the `with`
//! reset every side evaluates with fresh roots
//! (`WithStatementNode` `:609-649`, `BinaryExpressionNode`
//! `:279-302`): plain/member paths resolve on the document class,
//! calls create their `FunctionReturnWatcher`s, and `@attr`
//! selectors consume one suppressed root id.

use super::super::Codegen;
use super::compound::parse_call;
use super::sim::Sim;
use super::watchers::{is_builtin_call_path, split_plain_path};
use super::watchers_extra::{fr_segment, suppressed_segment};
use super::xml_path::{find_matching_close, parse_qname_at};

/// Split a filter predicate on its top-level binary operators
/// (string/paren/bracket aware): Java resets the watcher list
/// between binary operands (`BinaryExpressionNode` `:279-302`), so
/// each side evaluates with fresh roots inside the `with` reset
/// (`WithStatementNode` `:609-649`).
pub(super) fn split_pred_sides(content: &str) -> Option<Vec<String>> {
    const OPS: &[&str] = &[
        "===", "!==", ">>>", "<<", ">>", "==", "!=", "<=", ">=", "&&", "||", "<", ">", "+", "-",
        "*", "/", "%", "&", "|", "^",
    ];
    let chars: Vec<(usize, char)> = content.char_indices().collect();
    let mut sides = Vec::new();
    let mut depth = 0i32;
    let mut in_str: Option<char> = None;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let (bp, c) = chars[i];
        if let Some(q) = in_str {
            if c == '\\' {
                i += 2;
                continue;
            }
            if c == q {
                in_str = None;
            }
            i += 1;
            continue;
        }
        match c {
            '"' | '\'' => in_str = Some(c),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth == 0 => {
                // Conditional (`cond ? a: b`): Java evaluates the
                // condition and both branches under the same resets;
                // `::` qualified names never split.
                let ternary = (c == '?')
                    || (c == ':'
                        && !content[..bp].ends_with(':')
                        && !content[bp + 1..].starts_with(':'));
                if ternary && !content[start..bp].trim().is_empty() {
                    sides.push(content[start..bp].trim().to_string());
                    start = bp + 1;
                    i += 1;
                    continue;
                }
                let rest = &content[bp..];
                if let Some(op) = OPS.iter().find(|op| rest.starts_with(**op)).filter(|op| {
                    let prev = content[..bp].chars().next_back();
                    !((**op == "+" && rest[1..].starts_with('+'))
                        || (**op == "-" && rest[1..].starts_with('-'))
                        || (**op == "+" && prev == Some('+'))
                        || (**op == "-" && prev == Some('-')))
                }) && !content[start..bp].trim().is_empty()
                {
                    sides.push(content[start..bp].trim().to_string());
                    start = bp + op.len();
                    i += op.len();
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if in_str.is_some() || depth != 0 {
        return None;
    }
    let last = content[start..].trim();
    if last.is_empty() {
        return None;
    }
    sides.push(last.to_string());
    Some(sides)
}

/// One classified filter-predicate side.
pub(super) enum PredSide {
    /// `@name` / `@ns::name` attribute selector alone.
    Attr(String),
    /// Literal side (no creations).
    Literal,
    /// Any other expression side, evaluated with fresh roots.
    Expr(String),
}

pub(super) fn pred_side_kind(side: &str) -> Option<PredSide> {
    let mut s = side.trim();
    while s.starts_with('(') && find_matching_close(s, 0, '(', ')') == Some(s.len() - 1) {
        s = s[1..s.len() - 1].trim();
    }
    if let Some(rest) = s.strip_prefix('@') {
        let (name, next) = parse_qname_at(rest, 0)?;
        return rest[next..]
            .trim()
            .is_empty()
            .then_some(PredSide::Attr(name));
    }
    if super::watchers_extra::is_literal_source(s) {
        return Some(PredSide::Literal);
    }
    Some(PredSide::Expr(s.to_string()))
}

/// The whole text as one (possibly qualified) identifier.
fn pred_qname(text: &str) -> Option<String> {
    let t = text.trim();
    let (name, next) = parse_qname_at(t, 0)?;
    (next == t.len()).then_some(name)
}

impl Codegen<'_> {
    /// Watcher chains for one predicate expression side (fresh
    /// roots): member calls and bare calls keep their FR/argument
    /// shapes, plain paths resolve as document paths, and a lone
    /// identifier becomes its root segment.
    pub(super) fn pred_expr_chains(&self, text: &str) -> Option<Vec<Vec<String>>> {
        if let Some((elems, method, args)) = super::member_call::parse_member_call(text) {
            return self.member_call_chains(&elems, &method, &args);
        }
        if let Some((path, args)) = parse_call(text) {
            let mut out = Vec::new();
            if !is_builtin_call_path(&path) {
                let info = self.bare_call_fr_info(&path);
                if info.written() {
                    out.push(vec![fr_segment(
                        &path,
                        &info,
                        &self.eval_watcher_segment(&args),
                    )]);
                }
            }
            for arg in &args {
                out.extend(self.pred_arg_chains(arg)?);
            }
            return Some(out);
        }
        if let Some(segs) = self.source_chain_segs(text) {
            return Some(if segs.is_empty() {
                Vec::new()
            } else {
                vec![segs]
            });
        }
        if let Some(chains) = self.call_result_chains(text) {
            return Some(chains);
        }
        if let Some(chains) = self.source_chains(text) {
            return Some(chains);
        }
        if let Some(segs) = self.pred_unknown_root_segs(text) {
            return Some(vec![segs]);
        }
        pred_qname(text).map(|name| vec![vec![self.root_seg_encode(&name)]])
    }

    /// Encoded segments for a predicate side whose dotted root no
    /// document trait resolves (`foo.bar`): inside the `with`
    /// reset the root watches as a document property
    /// (`watchRootProperty`, `:1526-1567`) — suppressed alone, but
    /// a written deeper segment (null events on the unknown
    /// receiver) promotes it effective-written
    /// (`PropertyWatcher.java:43-62`), so every segment encodes
    /// null-events written. Legacy/sim parity with
    /// [`Self::sim_pred_unknown_root`].
    fn pred_unknown_root_segs(&self, text: &str) -> Option<Vec<String>> {
        let (segs, index) = split_plain_path(text)?;
        if index.is_some()
            || segs.len() < 2
            || self.root_seg_info(&segs[0]).is_some()
            || self.is_xml_root(&segs[0])
        {
            return None;
        }
        Some(segs.iter().map(|seg| format!("{seg}@-")).collect())
    }

    /// Creation-order simulation for [`Self::pred_unknown_root_segs`].
    fn sim_pred_unknown_root(
        sim: &mut Sim,
        extras: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        encoded: &[String],
    ) {
        let raw: Vec<&str> = encoded
            .iter()
            .map(|seg| seg.split('@').next().unwrap_or(seg))
            .collect();
        let root_name = raw[0];
        let mut parent = sim.root(root_name);
        let root_seg = super::repeater::repcomp_root_seg(sim, root_name, encoded[0].clone());
        let mut annotated = vec![format!("{root_seg}:{parent}")];
        for (i, seg) in raw.iter().enumerate().skip(1) {
            let id = sim.child(parent, seg);
            annotated.push(format!("{}:{id}", encoded[i]));
            parent = id;
        }
        extras.push((bid, annotated));
    }

    /// Chains for one call argument inside a predicate side: the
    /// general source walk, falling back to a lone root segment for
    /// a plain identifier the walk cannot resolve.
    fn pred_arg_chains(&self, arg: &str) -> Option<Vec<Vec<String>>> {
        if let Some(chains) = self.source_chains(arg) {
            return Some(chains);
        }
        if let Some(segs) = self.pred_unknown_root_segs(arg) {
            return Some(vec![segs]);
        }
        pred_qname(arg).map(|name| vec![vec![self.root_seg_encode(&name)]])
    }

    /// Creation-order simulation for one predicate side (see
    /// [`Self::pred_expr_chains`]); side chains append to `extras`
    /// in side order.
    pub(super) fn sim_pred_side(
        &self,
        sim: &mut Sim,
        extras: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        side: &str,
    ) -> Option<()> {
        match pred_side_kind(side)? {
            PredSide::Attr(name) => {
                let rid = sim.root(&name);
                extras.push((bid, vec![format!("{}:{rid}", suppressed_segment(&name))]));
            }
            PredSide::Literal => {}
            PredSide::Expr(text) => {
                if let Some(name) = pred_qname(&text) {
                    let rid = sim.root(&name);
                    let seg =
                        super::repeater::repcomp_root_seg(sim, &name, self.root_seg_encode(&name));
                    extras.push((bid, vec![format!("{seg}:{rid}")]));
                } else if let Some((elems, method, args)) =
                    super::member_call::parse_member_call(&text)
                {
                    self.sim_member_call(sim, extras, bid, &elems, &method, &args)?;
                } else if let Some((path, args)) = parse_call(&text) {
                    if !is_builtin_call_path(&path) {
                        let info = self.bare_call_fr_info(&path);
                        if info.written() {
                            let id = sim.fresh();
                            let seg = fr_segment(&path, &info, &self.eval_watcher_segment(&args));
                            extras.push((bid, vec![format!("{seg}:{id}")]));
                        } else {
                            sim.fresh();
                        }
                    }
                    for arg in &args {
                        self.sim_pred_arg(sim, extras, bid, arg)?;
                    }
                } else if self.source_chain_segs(&text).is_some() {
                    self.sim_plain(sim, extras, bid, &text)?;
                } else if super::casts::parse_call_head(&text)
                    .is_some_and(|(path, _, rest)| path.contains('.') && !rest.trim().is_empty())
                {
                    // Member-call result with trailing segments
                    // (`name.toUpperCase().length`): the general
                    // call-result walk (`:1214-1242`).
                    self.sim_call_result(sim, extras, bid, &text)?;
                } else if self.sim_source(sim, extras, bid, &text).is_some() {
                    // Compound/paren/unary side (`(count + other)`):
                    // the general walk (`:279-302,395-428`).
                } else {
                    let encoded = self.pred_unknown_root_segs(&text)?;
                    Self::sim_pred_unknown_root(sim, extras, bid, &encoded);
                }
            }
        }
        Some(())
    }

    /// Simulation for one predicate call argument (see
    /// [`Self::pred_arg_chains`]); only covered shapes recurse,
    /// anything else stays outside the slice.
    fn sim_pred_arg(
        &self,
        sim: &mut Sim,
        extras: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        arg: &str,
    ) -> Option<()> {
        let arg = arg.trim();
        if let Some(name) = pred_qname(arg) {
            let rid = sim.root(&name);
            let seg = super::repeater::repcomp_root_seg(sim, &name, self.root_seg_encode(&name));
            extras.push((bid, vec![format!("{seg}:{rid}")]));
            return Some(());
        }
        if self.source_chain_segs(arg).is_some()
            || super::member_call::parse_member_call(arg).is_some()
            || parse_call(arg).is_some()
            || self.is_xml_source(arg)
            || self.parse_cast_prefix(arg).is_some()
            || super::compound::split_compound_sides(arg).is_some_and(|p| p.len() > 1)
            || super::compound::normalize_source(arg) != arg
            || super::casts::parse_call_head(arg)
                .is_some_and(|(path, _, rest)| path.contains('.') && !rest.trim().is_empty())
        {
            return self.sim_source(sim, extras, bid, arg);
        }
        if let Some(encoded) = self.pred_unknown_root_segs(arg) {
            Self::sim_pred_unknown_root(sim, extras, bid, &encoded);
            return Some(());
        }
        None
    }
}
