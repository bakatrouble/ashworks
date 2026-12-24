//! Character-id allocation for the XFL lowerer.
use crate::xfl_sprite::Lowerer;

impl Lowerer<'_> {
    pub(crate) fn alloc(&mut self) -> Option<u16> {
        let id = self.next_id;
        self.next_id = self.next_id.checked_add(1)?;
        Some(id)
    }
}
