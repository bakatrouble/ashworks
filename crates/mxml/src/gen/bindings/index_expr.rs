//! Index-expression simulation inside element paths: a
//! bare-identifier call head watches as a property root while
//! `insideGetExpression` (`watchIdentifier` `:1304-1324`,
//! `GetExpressionNode` `:531-567`), not as a
//! `FunctionReturnWatcher`.

use super::super::Codegen;
use super::casts::{SuffixTok, parse_call_head};
use super::sim::Sim;
use super::watchers::is_builtin_call_path;
use super::watchers_extra::{SegInfo, effective_flags, encode_seg, escape_eval};

impl Codegen<'_> {
    /// Simulation for one `[index]` expression inside an element
    /// path: a bare-identifier call head watches as a property
    /// root while `insideGetExpression` (`watchIdentifier`
    /// `:1304-1324`, `GetExpressionNode` `:531-567`), not as a
    /// `FunctionReturnWatcher`; every other shape walks the
    /// general source walk.
    pub(super) fn sim_index_expr(
        &self,
        sim: &mut Sim,
        deps: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        expr: &str,
    ) -> Option<()> {
        if let Some((path, args, rest)) = parse_call_head(expr)
            && !path.contains('.')
            && self.cast_type_for(&path).is_none()
            && !is_builtin_call_path(&path)
        {
            let toks = Self::parse_suffixes(&rest)?;
            if !toks.iter().any(|t| matches!(t, SuffixTok::Call(..))) {
                return self.sim_index_bare_call(sim, deps, bid, &path, &args, &toks);
            }
        }
        self.sim_source(sim, deps, bid, expr)
    }

    /// Bare-call head inside an index expression (see
    /// [`Self::sim_index_expr`]): property-watcher head (root
    /// deduped by name), arguments as roots, then trailing
    /// segments on the return type. Member-call suffixes fall
    /// back to the general walk at the caller.
    fn sim_index_bare_call(
        &self,
        sim: &mut Sim,
        deps: &mut Vec<(usize, Vec<String>)>,
        bid: usize,
        path: &str,
        args: &[String],
        toks: &[SuffixTok],
    ) -> Option<()> {
        enum Entry {
            Name(String, SegInfo, usize),
            Ae(String, usize),
        }
        let head_info = self.root_seg_info(path).unwrap_or(SegInfo {
            events: Vec::new(),
            ty: None,
            suppressed: true,
            operation: false,
        });
        let mut cur_ty = if head_info.ty.is_some() && self.root_seg_info(path).is_some() {
            head_info.ty.clone()
        } else {
            self.method_return_type(&self.root_class.clone(), path)
        };
        let head_id = sim.root(path);
        let mut entries = vec![Entry::Name(path.to_string(), head_info.clone(), head_id)];
        for arg in args {
            self.sim_source(sim, deps, bid, arg)?;
        }
        let mut parent = head_id;
        let mut parent_operation = head_info.operation;
        let mut after_typed_index = false;
        for tok in toks {
            match tok {
                SuffixTok::Seg(name) => {
                    let info = match cur_ty.as_deref() {
                        Some(t) => self.seg_info(t, name, parent_operation)?,
                        None if after_typed_index => SegInfo {
                            events: Vec::new(),
                            ty: None,
                            suppressed: true,
                            operation: false,
                        },
                        None => SegInfo::written(Vec::new(), None),
                    };
                    parent_operation = info.operation;
                    let id = sim.child(parent, name);
                    cur_ty.clone_from(&info.ty);
                    after_typed_index = false;
                    parent = id;
                    entries.push(Entry::Name(name.clone(), info, id));
                }
                SuffixTok::Index(expr) => {
                    let ae_id = sim.fresh();
                    entries.push(Entry::Ae(expr.clone(), ae_id));
                    self.sim_index_expr(sim, deps, bid, expr)?;
                    if super::sim::is_bare_literal(expr) {
                        sim.fresh();
                    }
                    after_typed_index = cur_ty.is_some();
                    cur_ty = super::plain_elements::element_type(cur_ty.as_deref());
                    parent_operation = false;
                    parent = ae_id;
                }
                SuffixTok::Call(..) => return None,
            }
        }
        let infos: Vec<SegInfo> = entries
            .iter()
            .filter_map(|e| match e {
                Entry::Name(_, info, _) => Some(info.clone()),
                Entry::Ae(..) => None,
            })
            .collect();
        let flags = effective_flags(&infos);
        let mut annotated = Vec::with_capacity(entries.len());
        let mut name_idx = 0usize;
        for entry in &entries {
            match entry {
                Entry::Name(name, info, id) => {
                    let seg = if name_idx == 0 {
                        let encoded = encode_seg(name, info, flags[0]);
                        super::repeater::repcomp_root_seg(sim, name, encoded)
                    } else {
                        encode_seg(name, info, flags[name_idx])
                    };
                    annotated.push(format!("{seg}:{id}"));
                    name_idx += 1;
                }
                Entry::Ae(expr, id) => {
                    let prev = name_idx - 1;
                    let seg = if infos[prev].suppressed && !flags[prev] {
                        format!("~suppressed~[{}]", escape_eval(expr))
                    } else {
                        format!("[{}]", escape_eval(expr))
                    };
                    annotated.push(format!("{seg}:{id}"));
                }
            }
        }
        deps.push((bid, annotated));
        Some(())
    }
}
