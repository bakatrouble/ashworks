//! Symbol sprite entry: dedup, component gate, scale-grid
//! emission, timeline-class recording (extracted from
//! `xfl_sprite` for the file-size cap).

use crate::xfl_place::MAX_NESTING_DEPTH;
use crate::xfl_sprite::Lowerer;
use ash_xfl::{SymbolItem, SymbolType};

impl<'a> Lowerer<'a> {
    /// Lower (or fetch deduped) the sprite for one symbol.
    pub fn symbol_sprite(&mut self, symbol: &'a SymbolItem) -> Option<u16> {
        self.symbol_sprite_at(symbol, 0)
    }

    /// `symbol_sprite` with the current instance-nesting depth: cycles
    /// gate via `in_progress`; distinct-symbol chains cap here.
    pub(crate) fn symbol_sprite_at(
        &mut self,
        symbol: &'a SymbolItem,
        nesting: usize,
    ) -> Option<u16> {
        if nesting > MAX_NESTING_DEPTH {
            return None;
        }
        let name = symbol.name.as_deref()?;
        if let Some(id) = self.sprite_ids.get(name) {
            return Some(*id);
        }
        if symbol.symbol_type == SymbolType::Component {
            return None;
        }
        let scale_grid = crate::xfl_scale_grid::authored_scale_grid(symbol)?;
        if symbol.symbol_type == SymbolType::Button {
            return self.button_char_at(symbol, nesting, scale_grid);
        }
        let timeline = symbol.timeline.as_ref()?;
        // Script handling decided before lowering (scriptless
        // proceeds; tweened/scripted gate via the seam below).
        let linkage_class = crate::xfl_registration::symbol_linkage_class(symbol);
        let (pending_class, externally_owned) =
            match self.prepare_timeline_class(name, timeline, linkage_class.as_deref()) {
                crate::xfl_scripts::TimelinePrep::Scriptless => (None, false),
                crate::xfl_scripts::TimelinePrep::Ready(class_name, abc) => {
                    (Some((class_name, abc)), false)
                }
                crate::xfl_scripts::TimelinePrep::ExternallyOwned => (None, true),
                crate::xfl_scripts::TimelinePrep::Gated => return None,
            };
        if !self.in_progress.insert(name.to_string()) {
            return None;
        }
        let allow_scripts = pending_class.is_some() || externally_owned;
        let (tags, num_frames, _) = self.timeline_tags(timeline, nesting, allow_scripts)?;
        self.in_progress.remove(name);
        let id = self.alloc()?;
        self.sprite_ids.insert(name.to_string(), id);
        self.defs.push(swf::Tag::DefineSprite(swf::Sprite {
            id,
            num_frames,
            tags,
        }));
        self.emit_symbol_scale_grid(scale_grid, id);
        if let Some((class_name, abc)) = pending_class {
            self.record_timeline_class(class_name, id, abc);
        }
        Some(id)
    }

    /// Force-lower every exported linkage symbol (name order for
    /// deterministic ids) and record its binding: Flash publish
    /// defines the whole linkage library, including symbols only
    /// instantiated from code. `None` gates like placement.
    pub(crate) fn lower_linkage_symbols(&mut self) -> Option<()> {
        let mut names: Vec<&str> = self.symbols.keys().copied().collect();
        names.sort_unstable();
        for name in names {
            let symbol = *self.symbols.get(name)?;
            let Some(class_name) = crate::xfl_registration::symbol_linkage_class(symbol) else {
                continue;
            };
            let id = self.symbol_sprite(symbol)?;
            self.record_linkage_binding(class_name, id);
        }
        Some(())
    }
}
