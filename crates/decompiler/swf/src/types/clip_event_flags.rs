// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port (core) of
//! `com.jpexs.decompiler.flash.types.CLIPEVENTFLAGS`
//! (flag fields + `isClear` + `getHeader`; the
//! v6+ tail fields ride the record parser in
//! `clip_actions`).

/// Clip event flags (Java `CLIPEVENTFLAGS`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipEventFlags {
    /// Event flag bits (see the `*_FLAG` consts
    /// in the impl below).
    flags: u32,
    /// Reserved UB[5] (Java `reserved`, SWF v6+
    /// tail — reader deferred, see bit_reads).
    pub reserved: i32,
    /// Reserved2 UB[8] (Java `reserved2`).
    pub reserved2: i32,
}

impl ClipEventFlags {
    pub const KEY_UP_FLAG: u32 = 1 << 0;
    pub const KEY_DOWN_FLAG: u32 = 1 << 1;
    pub const MOUSE_UP_FLAG: u32 = 1 << 2;
    pub const MOUSE_DOWN_FLAG: u32 = 1 << 3;
    pub const MOUSE_MOVE_FLAG: u32 = 1 << 4;
    pub const UNLOAD_FLAG: u32 = 1 << 5;
    pub const ENTER_FRAME_FLAG: u32 = 1 << 6;
    pub const LOAD_FLAG: u32 = 1 << 7;
    pub const DRAG_OVER_FLAG: u32 = 1 << 8;
    pub const ROLL_OUT_FLAG: u32 = 1 << 9;
    pub const ROLL_OVER_FLAG: u32 = 1 << 10;
    pub const RELEASE_OUTSIDE_FLAG: u32 = 1 << 11;
    pub const RELEASE_FLAG: u32 = 1 << 12;
    pub const PRESS_FLAG: u32 = 1 << 13;
    pub const INITIALIZE_FLAG: u32 = 1 << 14;
    pub const DATA_FLAG: u32 = 1 << 15;
    pub const CONSTRUCT_FLAG: u32 = 1 << 16;
    pub const KEY_PRESS_FLAG: u32 = 1 << 17;
    pub const DRAG_OUT_FLAG: u32 = 1 << 18;

    /// Builds one flag bit from a parsed condition.
    #[must_use]
    pub const fn bit(on: bool, flag: u32) -> u32 {
        if on { flag } else { 0 }
    }

    /// ORs another record's event flags into this one.
    pub fn union(&mut self, other: &Self) {
        self.flags |= other.flags;
    }

    /// Constructs from raw flag bits and reserved
    /// fields (the record parser path).
    #[must_use]
    pub const fn from_raw(flags: u32, reserved: i32, reserved2: i32) -> Self {
        Self {
            flags,
            reserved,
            reserved2,
        }
    }

    /// clip_event_key_up event flag.
    #[must_use]
    pub const fn clip_event_key_up(&self) -> bool {
        self.flags & Self::KEY_UP_FLAG != 0
    }

    /// Sets the clip_event_key_up event flag.
    pub fn set_clip_event_key_up(&mut self, on: bool) {
        if on {
            self.flags |= Self::KEY_UP_FLAG;
        } else {
            self.flags &= !Self::KEY_UP_FLAG;
        }
    }

    /// clip_event_key_down event flag.
    #[must_use]
    pub const fn clip_event_key_down(&self) -> bool {
        self.flags & Self::KEY_DOWN_FLAG != 0
    }

    /// Sets the clip_event_key_down event flag.
    pub fn set_clip_event_key_down(&mut self, on: bool) {
        if on {
            self.flags |= Self::KEY_DOWN_FLAG;
        } else {
            self.flags &= !Self::KEY_DOWN_FLAG;
        }
    }

    /// clip_event_mouse_up event flag.
    #[must_use]
    pub const fn clip_event_mouse_up(&self) -> bool {
        self.flags & Self::MOUSE_UP_FLAG != 0
    }

    /// Sets the clip_event_mouse_up event flag.
    pub fn set_clip_event_mouse_up(&mut self, on: bool) {
        if on {
            self.flags |= Self::MOUSE_UP_FLAG;
        } else {
            self.flags &= !Self::MOUSE_UP_FLAG;
        }
    }

    /// clip_event_mouse_down event flag.
    #[must_use]
    pub const fn clip_event_mouse_down(&self) -> bool {
        self.flags & Self::MOUSE_DOWN_FLAG != 0
    }

    /// Sets the clip_event_mouse_down event flag.
    pub fn set_clip_event_mouse_down(&mut self, on: bool) {
        if on {
            self.flags |= Self::MOUSE_DOWN_FLAG;
        } else {
            self.flags &= !Self::MOUSE_DOWN_FLAG;
        }
    }

    /// clip_event_mouse_move event flag.
    #[must_use]
    pub const fn clip_event_mouse_move(&self) -> bool {
        self.flags & Self::MOUSE_MOVE_FLAG != 0
    }

    /// Sets the clip_event_mouse_move event flag.
    pub fn set_clip_event_mouse_move(&mut self, on: bool) {
        if on {
            self.flags |= Self::MOUSE_MOVE_FLAG;
        } else {
            self.flags &= !Self::MOUSE_MOVE_FLAG;
        }
    }

    /// clip_event_unload event flag.
    #[must_use]
    pub const fn clip_event_unload(&self) -> bool {
        self.flags & Self::UNLOAD_FLAG != 0
    }

    /// Sets the clip_event_unload event flag.
    pub fn set_clip_event_unload(&mut self, on: bool) {
        if on {
            self.flags |= Self::UNLOAD_FLAG;
        } else {
            self.flags &= !Self::UNLOAD_FLAG;
        }
    }

    /// clip_event_enter_frame event flag.
    #[must_use]
    pub const fn clip_event_enter_frame(&self) -> bool {
        self.flags & Self::ENTER_FRAME_FLAG != 0
    }

    /// Sets the clip_event_enter_frame event flag.
    pub fn set_clip_event_enter_frame(&mut self, on: bool) {
        if on {
            self.flags |= Self::ENTER_FRAME_FLAG;
        } else {
            self.flags &= !Self::ENTER_FRAME_FLAG;
        }
    }

    /// clip_event_load event flag.
    #[must_use]
    pub const fn clip_event_load(&self) -> bool {
        self.flags & Self::LOAD_FLAG != 0
    }

    /// Sets the clip_event_load event flag.
    pub fn set_clip_event_load(&mut self, on: bool) {
        if on {
            self.flags |= Self::LOAD_FLAG;
        } else {
            self.flags &= !Self::LOAD_FLAG;
        }
    }

    /// clip_event_drag_over event flag.
    #[must_use]
    pub const fn clip_event_drag_over(&self) -> bool {
        self.flags & Self::DRAG_OVER_FLAG != 0
    }

    /// Sets the clip_event_drag_over event flag.
    pub fn set_clip_event_drag_over(&mut self, on: bool) {
        if on {
            self.flags |= Self::DRAG_OVER_FLAG;
        } else {
            self.flags &= !Self::DRAG_OVER_FLAG;
        }
    }

    /// clip_event_roll_out event flag.
    #[must_use]
    pub const fn clip_event_roll_out(&self) -> bool {
        self.flags & Self::ROLL_OUT_FLAG != 0
    }

    /// Sets the clip_event_roll_out event flag.
    pub fn set_clip_event_roll_out(&mut self, on: bool) {
        if on {
            self.flags |= Self::ROLL_OUT_FLAG;
        } else {
            self.flags &= !Self::ROLL_OUT_FLAG;
        }
    }

    /// clip_event_roll_over event flag.
    #[must_use]
    pub const fn clip_event_roll_over(&self) -> bool {
        self.flags & Self::ROLL_OVER_FLAG != 0
    }

    /// Sets the clip_event_roll_over event flag.
    pub fn set_clip_event_roll_over(&mut self, on: bool) {
        if on {
            self.flags |= Self::ROLL_OVER_FLAG;
        } else {
            self.flags &= !Self::ROLL_OVER_FLAG;
        }
    }

    /// clip_event_release_outside event flag.
    #[must_use]
    pub const fn clip_event_release_outside(&self) -> bool {
        self.flags & Self::RELEASE_OUTSIDE_FLAG != 0
    }

    /// Sets the clip_event_release_outside event flag.
    pub fn set_clip_event_release_outside(&mut self, on: bool) {
        if on {
            self.flags |= Self::RELEASE_OUTSIDE_FLAG;
        } else {
            self.flags &= !Self::RELEASE_OUTSIDE_FLAG;
        }
    }

    /// clip_event_release event flag.
    #[must_use]
    pub const fn clip_event_release(&self) -> bool {
        self.flags & Self::RELEASE_FLAG != 0
    }

    /// Sets the clip_event_release event flag.
    pub fn set_clip_event_release(&mut self, on: bool) {
        if on {
            self.flags |= Self::RELEASE_FLAG;
        } else {
            self.flags &= !Self::RELEASE_FLAG;
        }
    }

    /// clip_event_press event flag.
    #[must_use]
    pub const fn clip_event_press(&self) -> bool {
        self.flags & Self::PRESS_FLAG != 0
    }

    /// Sets the clip_event_press event flag.
    pub fn set_clip_event_press(&mut self, on: bool) {
        if on {
            self.flags |= Self::PRESS_FLAG;
        } else {
            self.flags &= !Self::PRESS_FLAG;
        }
    }

    /// clip_event_initialize event flag.
    #[must_use]
    pub const fn clip_event_initialize(&self) -> bool {
        self.flags & Self::INITIALIZE_FLAG != 0
    }

    /// Sets the clip_event_initialize event flag.
    pub fn set_clip_event_initialize(&mut self, on: bool) {
        if on {
            self.flags |= Self::INITIALIZE_FLAG;
        } else {
            self.flags &= !Self::INITIALIZE_FLAG;
        }
    }

    /// clip_event_data event flag.
    #[must_use]
    pub const fn clip_event_data(&self) -> bool {
        self.flags & Self::DATA_FLAG != 0
    }

    /// Sets the clip_event_data event flag.
    pub fn set_clip_event_data(&mut self, on: bool) {
        if on {
            self.flags |= Self::DATA_FLAG;
        } else {
            self.flags &= !Self::DATA_FLAG;
        }
    }

    /// clip_event_construct event flag.
    #[must_use]
    pub const fn clip_event_construct(&self) -> bool {
        self.flags & Self::CONSTRUCT_FLAG != 0
    }

    /// Sets the clip_event_construct event flag.
    pub fn set_clip_event_construct(&mut self, on: bool) {
        if on {
            self.flags |= Self::CONSTRUCT_FLAG;
        } else {
            self.flags &= !Self::CONSTRUCT_FLAG;
        }
    }

    /// clip_event_key_press event flag.
    #[must_use]
    pub const fn clip_event_key_press(&self) -> bool {
        self.flags & Self::KEY_PRESS_FLAG != 0
    }

    /// Sets the clip_event_key_press event flag.
    pub fn set_clip_event_key_press(&mut self, on: bool) {
        if on {
            self.flags |= Self::KEY_PRESS_FLAG;
        } else {
            self.flags &= !Self::KEY_PRESS_FLAG;
        }
    }

    /// clip_event_drag_out event flag.
    #[must_use]
    pub const fn clip_event_drag_out(&self) -> bool {
        self.flags & Self::DRAG_OUT_FLAG != 0
    }

    /// Sets the clip_event_drag_out event flag.
    pub fn set_clip_event_drag_out(&mut self, on: bool) {
        if on {
            self.flags |= Self::DRAG_OUT_FLAG;
        } else {
            self.flags &= !Self::DRAG_OUT_FLAG;
        }
    }
    /// Whether no event is flagged (Java `isClear`:
    /// every `clipEvent*` field false, reserved fields
    /// not consulted).
    #[must_use]
    pub fn is_clear(&self) -> bool {
        !self.clip_event_key_up()
            && !self.clip_event_key_down()
            && !self.clip_event_mouse_up()
            && !self.clip_event_mouse_down()
            && !self.clip_event_mouse_move()
            && !self.clip_event_unload()
            && !self.clip_event_enter_frame()
            && !self.clip_event_load()
            && !self.clip_event_drag_over()
            && !self.clip_event_roll_out()
            && !self.clip_event_roll_over()
            && !self.clip_event_release_outside()
            && !self.clip_event_release()
            && !self.clip_event_press()
            && !self.clip_event_initialize()
            && !self.clip_event_data()
            && !self.clip_event_construct()
            && !self.clip_event_key_press()
            && !self.clip_event_drag_out()
    }
}
