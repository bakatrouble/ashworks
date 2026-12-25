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
        let name = symbol.name.as_deref()?;
        if nesting > MAX_NESTING_DEPTH {
            self.note_gate(format!(
                "symbol '{name}': instance nesting is deeper than {MAX_NESTING_DEPTH}"
            ));
            return None;
        }
        if let Some(id) = self.sprite_ids.get(name) {
            return Some(*id);
        }
        if symbol.symbol_type == SymbolType::Component {
            self.note_gate(format!("symbol '{name}' is a component (not supported)"));
            return None;
        }
        let Some(scale_grid) = crate::xfl_scale_grid::authored_scale_grid(symbol) else {
            self.note_gate(format!("symbol '{name}' has a malformed scale grid"));
            return None;
        };
        if symbol.symbol_type == SymbolType::Button {
            return self.button_char_at(symbol, nesting, scale_grid);
        }
        let Some(timeline) = symbol.timeline.as_ref() else {
            self.note_gate(format!("symbol '{name}' has no timeline"));
            return None;
        };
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
                crate::xfl_scripts::TimelinePrep::Gated => {
                    self.note_gate(format!(
                        "symbol '{name}': frame scripts could not be turned into a timeline class"
                    ));
                    return None;
                }
            };
        if !self.in_progress.insert(name.to_string()) {
            self.note_gate(format!("symbol '{name}' contains itself (instance cycle)"));
            return None;
        }
        let allow_scripts = pending_class.is_some() || externally_owned;
        let Some((tags, num_frames, _)) = self.timeline_tags(timeline, nesting, allow_scripts)
        else {
            self.note_gate(format!(
                "symbol '{name}': a layer, frame or element of its timeline is unsupported"
            ));
            return None;
        };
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
            let Some(id) = self.symbol_sprite(symbol) else {
                self.note_gate(format!(
                    "exported library symbol '{name}' (linkage '{class_name}') could not be lowered"
                ));
                return None;
            };
            self.record_linkage_binding(class_name, id);
        }
        Some(())
    }
}
