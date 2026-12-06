//! Launcher copies and pointer capture; only the UI thread publishes this state.
use super::{LAUNCHER_APPS, LAUNCHER_NO_ITEM};

const OLD_BYTES: usize = 9 + 5 * LAUNCHER_APPS.len();
pub const DOCK_CAPACITY: usize = 16;
pub const STATE_BYTES: usize = OLD_BYTES + (DOCK_CAPACITY-1) * 17;
const LEGACY_STATE_BYTES: usize = 84;
const PATH_PREFIX: &[u8] = b"/home/default/.launcher-layout-";
// ------------------------=
// FUNC: user_path
// DESC: Derives a collision-free user-specific storage path without hand-counted slice lengths.
// ------------------=
pub fn user_path(user: [u8; 16]) -> [u8; PATH_PREFIX.len() + 32] {
    let mut path = [0; PATH_PREFIX.len() + 32];
    path[..PATH_PREFIX.len()].copy_from_slice(PATH_PREFIX);
    for (i, b) in user.iter().enumerate() {
        path[PATH_PREFIX.len() + i * 2] = b"0123456789abcdef"[(b >> 4) as usize];
        path[PATH_PREFIX.len() + i * 2 + 1] = b"0123456789abcdef"[(b & 15) as usize];
    }
    path
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub pins: [[u8;17];DOCK_CAPACITY-1],
    pub positions: [[u16; 2]; LAUNCHER_APPS.len()],
    pub drag: Option<(usize, i32, i32, bool)>,
    pub pointer: [i32; 2],
}
impl State {
    // ------------------------=
    // FUNC: pin
    // DESC: Replaces one app slot, retaining a stable catalog identity across logins.
    // ------------------=
    pub fn pin(&mut self, slot: usize, entry: super::VisibleEntry) -> bool {
        if slot==7 {return false;}
        let Some(pin) = slot.checked_sub(1).and_then(|i|self.pins.get_mut(i)) else {return false;};
        let mut key = [0;17];
        if let super::LauncherAction::Generated(id) = entry.action {
            key[0]=2;
            key[1..].copy_from_slice(&id);
        } else if let Some(index)=LAUNCHER_APPS.iter().position(|app|app.action==entry.action && app.label==entry.label()) {
            key[0]=1;
            key[1]=index as u8;
        } else {return false;}
        *pin=key;
        true
    }

    // ------------------------=
    // FUNC: pinned
    // DESC: Resolves current artwork and action, including registered generated applications.
    // ------------------=
    pub fn pinned(&self, slot: usize) -> Option<super::VisibleEntry> {
        let pin=self.pins.get(slot.checked_sub(1)?)?;
        match pin[0] {
            1=>LAUNCHER_APPS.get(pin[1] as usize).copied().map(super::VisibleEntry::from_builtin),
            2=>super::generated_entries().into_iter().flatten().find(|e|matches!(e.action,super::LauncherAction::Generated(id) if id[..]==pin[1..])),
            _=>None,
        }
    }

    // ------------------------=
    // FUNC: visible
    // DESC: Keeps default apps until explicitly removed and reserves stable launcher and Trash identities.
    // ------------------=
    pub fn visible(&self, slot:usize)->bool {
        slot==0 || slot==7 || self.pins.get(slot.wrapping_sub(1)).is_some_and(|pin|
            pin[0]!=3 && (slot<7 || pin[0]==1 || pin[0]==2))
    }
    // ------------------------=
    // FUNC: remove
    // DESC: Removes a shortcut without deleting its application or restoring the default underneath it.
    // ------------------=
    pub fn remove(&mut self,slot:usize)->bool {
        if slot==0 || slot==7 || !self.visible(slot) {return false;}
        let Some(pin)=self.pins.get_mut(slot-1) else{return false;};
        *pin=[0;17];pin[0]=3;true
    }
    // ------------------------=
    // FUNC: append
    // DESC: Fills a removed or additional slot with a stable launcher identity, bounded by dock capacity.
    // ------------------=
    pub fn append(&mut self,entry:super::VisibleEntry)->Option<usize> {
        let slot=(1..DOCK_CAPACITY).find(|&slot|slot!=7 && !self.visible(slot))?;
        self.pin(slot,entry).then_some(slot)
    }
    // ------------------------=
    // FUNC: slots
    // DESC: Produces compact visual ordering while keeping the launcher first and Trash last.
    // ------------------=
    pub fn slots(&self)->([usize;DOCK_CAPACITY],usize) {
        let mut slots=[0;DOCK_CAPACITY];let mut n=0;
        for slot in (0..DOCK_CAPACITY).filter(|&i|i!=7).chain(core::iter::once(7)) {
            if self.visible(slot) {slots[n]=slot;n+=1;}
        }
        (slots,n)
    }

    // ------------------------=
    // FUNC: stationary_positions
    // DESC: Omits the captured shortcut while its single moving presentation is visible.
    // ------------------=
    pub fn stationary_positions(self) -> [[u16; 2]; LAUNCHER_APPS.len()] {
        let mut positions = self.positions;
        if let Some((id, _, _, true)) = self.drag {
            positions[id] = [0, 0];
        }
        positions
    }
    // ------------------------=
    // FUNC: new
    // DESC: Creates an empty shortcut collection without duplicating the app catalog.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            pins: [[0;17];DOCK_CAPACITY-1],
            positions: [[0; 2]; LAUNCHER_APPS.len()],
            drag: None,
            pointer: [0; 2],
        }
    }
    // ------------------------=
    // FUNC: begin
    // DESC: Captures a catalog identity, independent of filtered launcher slot indices.
    // ------------------=
    pub fn begin(&mut self, id: usize, x: i32, y: i32, moved: bool) {
        if id < LAUNCHER_APPS.len() {
            self.drag = Some((id, x, y, moved));
            self.pointer = [x, y];
        }
    }
    // ------------------------=
    // FUNC: motion
    // DESC: Retains click slop while making an established drag follow both axes.
    // ------------------=
    pub fn motion(&mut self, x: i32, y: i32) {
        self.pointer = [x, y];
        if let Some((id, ox, oy, moved)) = self.drag {
            self.drag = Some((id, ox, oy, moved || (x - ox).abs() + (y - oy).abs() >= 8));
        }
    }
    // ------------------------=
    // FUNC: drag_position
    // DESC: Preserves a desktop shortcut's grab offset; new launcher copies originate at the pointer.
    // ------------------=
    pub fn drag_position(self) -> [i32; 2] {
        let Some((id,x,y,_)) = self.drag else { return self.pointer; };
        let p=self.positions[id];
        if p==[0,0] {self.pointer} else {
            [(i32::from(p[0])+self.pointer[0]-x).clamp(35,930),
             (i32::from(p[1])+self.pointer[1]-y).clamp(90,840)]
        }
    }
    // ------------------------=
    // FUNC: place
    // DESC: Places one desktop copy without removing its source launcher application.
    // ------------------=
    pub fn place(&mut self, id: usize, x: i32, y: i32) {
        if id < self.positions.len() {
            self.positions[id] = [x.clamp(35, 930) as u16, y.clamp(90, 840) as u16];
        }
    }
    // ------------------------=
    // FUNC: encode
    // DESC: Writes versioned app identities, normalized positions and launcher order with a checksum.
    // ------------------=
    pub fn encode(self, order: [u8; LAUNCHER_APPS.len()]) -> [u8; STATE_BYTES] {
        let mut out = [0; STATE_BYTES];
        out[..4].copy_from_slice(b"IAP4");
        out[4..4 + LAUNCHER_APPS.len()].copy_from_slice(&order);
        let positions_at = 4 + LAUNCHER_APPS.len() + 1;
        for (i, p) in self.positions.iter().enumerate() {
            out[positions_at + i * 4..positions_at + 2 + i * 4]
                .copy_from_slice(&p[0].to_le_bytes());
            out[positions_at + 2 + i * 4..positions_at + 4 + i * 4]
                .copy_from_slice(&p[1].to_le_bytes());
        }
        for (i,pin) in self.pins.iter().enumerate() {
            let start = OLD_BYTES - 4 + 17*i;
            out[start..start+17].copy_from_slice(pin);
        }
        let checksum_at = STATE_BYTES - 4;
        let sum = checksum(&out[..checksum_at]);
        out[checksum_at..].copy_from_slice(&sum.to_le_bytes());
        out
    }
    // ------------------------=
    // FUNC: decode
    // DESC: Rejects corrupt coordinates or non-permutation orders before publishing any state.
    // ------------------=
    pub fn decode(bytes: &[u8]) -> Option<(Self, [u8; LAUNCHER_APPS.len()])> {
        let legacy = bytes.len() == LEGACY_STATE_BYTES && &bytes[..4] == b"IAP1";
        // IAP2 contains five bytes per registered app and nine bytes of framing.
        // New entries append to the permutation without moving saved shortcuts.
        let expanded = bytes.len()==STATE_BYTES && bytes.starts_with(b"IAP4");
        let with_pins = (94+102..=OLD_BYTES+102).contains(&bytes.len()) && (bytes.len()-111)%5==0 && bytes.starts_with(b"IAP3");
        let current = (94..=OLD_BYTES).contains(&bytes.len()) && (bytes.len()-9)%5==0;
        let current = current && bytes.get(..4) == Some(b"IAP2");
        let checksum_at = bytes.len().checked_sub(4)?;
        if (!legacy && !current && !with_pins && !expanded)
            || checksum(&bytes[..checksum_at])
                != u32::from_le_bytes(bytes[checksum_at..].try_into().ok()?)
        {
            return None;
        }
        let stored_count = if expanded {LAUNCHER_APPS.len()} else if with_pins { (bytes.len()-111)/5 } else if legacy { 15 } else { (bytes.len() - 9) / 5 };
        if stored_count > LAUNCHER_APPS.len() {
            return None;
        }
        let mut order = core::array::from_fn(|index| index as u8);
        order[..stored_count].copy_from_slice(&bytes[4..4 + stored_count]);
        let mut seen = 0u32;
        for id in order {
            if id as usize >= LAUNCHER_APPS.len() || seen & (1 << id) != 0 {
                return None;
            }
            seen |= 1 << id;
        }
        let mut state = Self::new();
        let positions_at = 4 + stored_count + 1;
        for (i, p) in state.positions.iter_mut().take(stored_count).enumerate() {
            p[0] = u16::from_le_bytes(
                bytes[positions_at + i * 4..positions_at + 2 + i * 4]
                    .try_into()
                    .ok()?,
            );
            p[1] = u16::from_le_bytes(
                bytes[positions_at + 2 + i * 4..positions_at + 4 + i * 4]
                    .try_into()
                    .ok()?,
            );
            if *p != [0, 0] && (!(35..=930).contains(&p[0]) || !(90..=840).contains(&p[1])) {
                return None;
            }
        }
        if with_pins || expanded {
            for (i,pin) in state.pins.iter_mut().take(if expanded {DOCK_CAPACITY-1}else{6}).enumerate() {
                let start = 5 + stored_count*5 + 17*i;
                pin.copy_from_slice(&bytes[start..start+17]);
                if pin[0]>if expanded {3}else{2} || pin[0]==1 && pin[1] as usize>=LAUNCHER_APPS.len(){return None;}
            }
        }
        Some((state, order))
    }
}
// ------------------------=
// FUNC: checksum
// DESC: Detects damaged shortcut state without accepting a partial record.
// ------------------=
fn checksum(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(2166136261u32, |h, b| (h ^ *b as u32).wrapping_mul(16777619))
}
static mut STATE: State = State::new();
static mut DIRTY: bool = false;
static mut PREVIOUS: State = State::new();
// ------------------------=
// FUNC: current
// DESC: Reads the UI-thread shortcut presentation snapshot.
// ------------------=
pub fn current() -> State {
    unsafe { STATE }
}
// ------------------------=
// FUNC: publish
// DESC: Retains old geometry for bounded desktop recomposition after a drag change.
// ------------------=
pub fn publish(state: State) {
    unsafe {
        if STATE != state {
            if !DIRTY {
                PREVIOUS = STATE;
            }
            STATE = state;
            DIRTY = true;
        }
    }
}
// ------------------------=
// FUNC: take_changed
// DESC: Returns old and new shortcut geometry once for the compositor.
// ------------------=
pub fn take_changed() -> Option<(State, State)> {
    unsafe {
        if !DIRTY {
            return None;
        }
        DIRTY = false;
        Some((PREVIOUS, STATE))
    }
}
// ------------------------=
// FUNC: icon_rect
// DESC: Shares pixel bounds for icon art, label, desktop hit testing and damage.
// ------------------=
pub fn icon_rect(
    position: [u16; 2],
    width: usize,
    height: usize,
) -> Option<(usize, usize, usize, usize)> {
    if position == [0, 0] {
        return None;
    }
    let size = (height / 21).max(44);
    Some((
        width * position[0] as usize / 1000,
        height * position[1] as usize / 1000,
        size + 120,
        size + 40,
    ))
}
// ------------------------=
// FUNC: take_damage
// DESC: Bounds old and new shortcut pixels so dragging does not invalidate the full framebuffer.
// ------------------=
pub fn take_damage(width: usize, height: usize) -> Option<(usize, usize, usize, usize)> {
    let (old, new) = take_changed()?;
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for state in [old, new] {
        let mut positions = state.positions;
        if let Some((id, _, _, true)) = state.drag {
            positions[id] = [
                state.drag_position()[0].clamp(0, 1000) as u16,
                state.drag_position()[1].clamp(0, 1000) as u16,
            ];
        }
        for (id, p) in positions.iter().enumerate() {
            if old.positions[id] == new.positions[id]
                && old.drag.map(|d| d.0) != Some(id)
                && new.drag.map(|d| d.0) != Some(id)
            {
                continue;
            }
            if let Some((x, y, w, h)) = icon_rect(*p, width, height) {
                // Labels use the shared 16-pixel cell font, not the icon's
                // narrower hit region. Cover every catalog label and badge.
                let w = w.max(LAUNCHER_APPS[id].label.len() * 16 + 16);
                bounds = Some(match bounds {
                    None => (x, y, w, h),
                    Some((a, b, c, d)) => {
                        let l = a.min(x);
                        let t = b.min(y);
                        (l, t, (a + c).max(x + w) - l, (b + d).max(y + h) - t)
                    }
                });
            }
        }
    }
    bounds.map(|(x, y, w, h)| {
        (
            x.min(width),
            y.min(height),
            w.min(width.saturating_sub(x)),
            h.min(height.saturating_sub(y)),
        )
    })
}
// ------------------------=
// FUNC: cancel_launcher_drag
// DESC: Releases launcher capture without activating or reordering an app during a desktop transfer.
// ------------------=
pub fn cancel_launcher_drag() {
    super::LAUNCHER_DRAG_SOURCE.store(LAUNCHER_NO_ITEM, core::sync::atomic::Ordering::Relaxed);
    super::LAUNCHER_DRAG_TARGET.store(LAUNCHER_NO_ITEM, core::sync::atomic::Ordering::Relaxed);
    super::LAUNCHER_DRAG_MOVED.store(false, core::sync::atomic::Ordering::Relaxed);
}
