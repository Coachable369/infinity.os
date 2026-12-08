//! Shared desktop assistant input metrics and transient menu state; no AI execution authority.
use super::geometry::{Point, Rect};
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

static METER: AtomicUsize = AtomicUsize::new(0);
// ------------------------=
// FUNC: update_meter
// DESC: Smooths bounded live amplitude with immediate attack and gradual release, without retaining audio.
// ------------------=
pub fn update_meter(peak: u16) {
    let old = METER.load(Ordering::Relaxed);
    METER.store((peak as usize).max(old * 3 / 4).min(32768), Ordering::Relaxed);
}
// ------------------------=
// FUNC: meter
// DESC: Returns the current normalized visual microphone envelope.
// ------------------=
pub fn meter() -> usize { METER.load(Ordering::Relaxed) }
// ------------------------=
// FUNC: clear_meter
// DESC: Removes residual amplitude immediately when capture visualization stops.
// ------------------=
pub fn clear_meter() { METER.store(0, Ordering::Relaxed); }

const METRICS: &[u8] = include_bytes!("../../assets/fonts/InfinityUI-Regular-16.metrics");
const KERN: &[u8] = include_bytes!("../../assets/fonts/InfinityUI-Regular-16.kern");
static MENU: AtomicU8 = AtomicU8::new(0);
static MODEL_MENU: AtomicU8 = AtomicU8::new(0);
pub const MODEL_CHOICES: usize = 7;
static PROMPT_START: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MenuAction { Voice = 0, Stop = 1, Settings = 2 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuState { pub open: bool, pub selected: usize }

impl MenuState {
    // ------------------------=
    // FUNC: move_selection
    // DESC: Moves keyboard focus through the three real status actions without leaving the menu.
    // ------------------=
    pub fn move_selection(&mut self, reverse: bool) {
        self.selected = if reverse { (self.selected + 2) % 3 } else { (self.selected + 1) % 3 };
    }

    // ------------------------=
    // FUNC: action
    // DESC: Resolves a menu row to its typed action, disabling Stop when no request is active.
    // ------------------=
    pub fn action(self, can_stop: bool) -> Option<MenuAction> {
        if !self.open { return None; }
        match self.selected {
            0 => Some(MenuAction::Voice),
            1 if can_stop => Some(MenuAction::Stop),
            2 => Some(MenuAction::Settings),
            _ => None,
        }
    }
}

// ------------------------=
// FUNC: current_menu
// DESC: Reads the nonpersistent status-menu presentation shared by input, painting and diagnostics.
// ------------------=
pub fn current_menu() -> MenuState {
    let value = MENU.load(Ordering::Relaxed);
    MenuState { open: value & 4 != 0, selected: (value & 3).min(2) as usize }
}

// ------------------------=
// FUNC: publish_menu
// DESC: Publishes a bounded menu selection without granting permissions or changing service state.
// ------------------=
pub fn publish_menu(menu: MenuState) {
    MODEL_MENU.store(0, Ordering::Relaxed);
    MENU.store((if menu.open { 4 } else { 0 }) | menu.selected.min(2) as u8, Ordering::Relaxed);
}

// ------------------------=
// FUNC: menu_hash
// DESC: Includes opening, dismissal and keyboard selection in the widget's retained damage key.
// ------------------=
pub fn menu_hash() -> u64 { MENU.load(Ordering::Relaxed) as u64 | ((MODEL_MENU.load(Ordering::Relaxed) as u64) << 8) }

// ------------------------=
// FUNC: model_menu
// DESC: Reads presentation-only model picker state without granting inference authority.
// ------------------=
pub fn model_menu() -> MenuState {
    let value=MODEL_MENU.load(Ordering::Relaxed);
    MenuState{open:value&8!=0,selected:((value&7) as usize).min(MODEL_CHOICES-1)}
}
// ------------------------=
// FUNC: publish_model_menu
// DESC: Keeps the model picker exclusive with the status menu and bounds its selection.
// ------------------=
pub fn publish_model_menu(menu:MenuState) {
    if menu.open {MENU.store(0,Ordering::Relaxed);}
    MODEL_MENU.store(if menu.open {8|menu.selected.min(MODEL_CHOICES-1) as u8}else{0},Ordering::Relaxed);
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ModelMenuGeometry {pub panel:Rect,pub rows:[Rect;MODEL_CHOICES]}
impl ModelMenuGeometry {
    // ------------------------=
    // FUNC: new
    // DESC: Uses the shared compact menu recipe with display-clamped model-card width and rows.
    // ------------------=
    pub fn new(anchor:Rect,width:usize,height:usize,scale:usize)->Self {
        let s=scale.max(1);let w=(anchor.width as usize).min(width.saturating_sub(16*s));
        let h=(12+28*MODEL_CHOICES)*s;
        let x=anchor.x.max(0).min(width.saturating_sub(w) as i32);
        let below=anchor.bottom()+ (6*s) as i32;
        let y=if below+h as i32<=height as i32 {below}else{anchor.y-h as i32-(6*s)as i32}.max(0);
        let panel=Rect{x,y,width:w as u32,height:h.min(height)as u32};
        let rows=core::array::from_fn(|i|Rect{x:x+(6*s)as i32,y:y+((6+28*i)*s)as i32,
            width:w.saturating_sub(12*s)as u32,height:(28*s)as u32});
        Self{panel,rows}
    }
    // ------------------------=
    // FUNC: hit
    // DESC: Accepts only visible row interiors, leaving menu padding inert.
    // ------------------=
    pub fn hit(self,point:Point)->Option<usize>{
        if !self.panel.contains(point){return None;}self.rows.iter().position(|r|r.contains(point))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuGeometry { pub panel: Rect, pub rows: [Rect; 3] }

impl MenuGeometry {
    // ------------------------=
    // FUNC: new
    // DESC: Anchors the reusable compact glass menu below its control and clamps it to the screen.
    // ------------------=
    pub fn new(control: Rect, width: usize, height: usize, scale: usize) -> Self {
        let s = scale.max(1);
        let w = (204 * s).min(width.saturating_sub(16 * s));
        let h = super::app_menu::panel_height(3, false) * s;
        let x = (control.right() - w as i32).max((8 * s) as i32)
            .min(width.saturating_sub(w + 8 * s) as i32);
        let y = (control.bottom() + (6 * s) as i32)
            .min(height.saturating_sub(h + 8 * s) as i32).max(0);
        let panel = Rect { x, y, width: w as u32, height: h as u32 };
        let rows = core::array::from_fn(|i| Rect {
            x: x + (6 * s) as i32, y: y + ((6 + i * 28) * s) as i32,
            width: w.saturating_sub(12 * s) as u32, height: (28 * s) as u32,
        });
        Self { panel, rows }
    }

    // ------------------------=
    // FUNC: hit
    // DESC: Maps only real row interiors to actions; menu gutters are deliberately inert.
    // ------------------=
    pub fn hit(self, point: Point) -> Option<usize> {
        self.rows.iter().position(|row| row.contains(point))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextViewport { pub start: usize, pub end: usize, pub caret_x: usize }

// ------------------------=
// FUNC: prompt_viewport
// DESC: Retains the horizontal scroll origin while the caret remains visible, so clicking a word does not shift it away.
// ------------------=
pub fn prompt_viewport(text: &[u8], caret: usize, width: usize, scale: usize) -> TextViewport {
    let view=retained_viewport(text,caret,width,scale,PROMPT_START.load(Ordering::Relaxed));
    PROMPT_START.store(view.start,Ordering::Relaxed);
    view
}

// ------------------------=
// FUNC: retained_viewport
// DESC: Scrolls only when the insertion caret leaves the previous viewport or its contents shrink.
// ------------------=
pub fn retained_viewport(text: &[u8], caret: usize, width: usize, scale: usize, previous: usize) -> TextViewport {
    let caret=caret.min(text.len());
    let start=previous.min(text.len());
    let available=width.saturating_sub(2*scale.max(1));
    if caret<start || text_width(&text[start..caret],scale)>available {
        return text_viewport(text,caret,width,scale);
    }
    let caret_x=text_width(&text[start..caret],scale);
    let mut end=caret;
    let mut measured=caret_x;
    while end<text.len() {
        let next=measured.saturating_add_signed(advance(
            end.checked_sub(1).filter(|index|*index>=start).map(|index|text[index]),text[end],scale));
        if next>available {break;}
        measured=next;end+=1;
    }
    TextViewport{start,end,caret_x}
}

// ------------------------=
// FUNC: advance
// DESC: Uses the same authored sixteen-pixel glyph advances and pair kerning as the native app painter.
// ------------------=
fn advance(previous: Option<u8>, current: u8, scale: usize) -> isize {
    if !(32..=126).contains(&current) { return 0; }
    let index = (current - 32) as usize;
    let pair = previous.filter(|c| (32..=126).contains(c)).map_or(0, |left| {
        KERN[(left - 32) as usize * 95 + index] as isize - 128
    });
    (METRICS[index] as isize + pair) * scale.max(1) as isize
}

// ------------------------=
// FUNC: text_width
// DESC: Measures one visible prompt slice using the exact native painter's proportional advances.
// ------------------=
pub fn text_width(text: &[u8], scale: usize) -> usize {
    let mut width = 0usize;
    let mut previous = None;
    for &byte in text {
        width = width.saturating_add_signed(advance(previous, byte, scale));
        if (32..=126).contains(&byte) { previous = Some(byte); }
    }
    width
}

// ------------------------=
// FUNC: text_viewport
// DESC: Keeps the insertion caret visible and returns a bounded horizontal slice without truncating stored input.
// ------------------=
pub fn text_viewport(text: &[u8], caret: usize, width: usize, scale: usize) -> TextViewport {
    let caret = caret.min(text.len());
    let available = width.saturating_sub(2 * scale.max(1));
    let mut start = caret;
    let mut measured = 0usize;
    while start > 0 {
        let candidate = start - 1;
        let mut next = measured.saturating_add_signed(advance(None, text[candidate], scale));
        if start < caret && (32..=126).contains(&text[candidate]) && (32..=126).contains(&text[start]) {
            next = next.saturating_add_signed((KERN[(text[candidate] - 32) as usize * 95
                + (text[start] - 32) as usize] as isize - 128) * scale.max(1) as isize);
        }
        if next > available { break; }
        measured = next;
        start = candidate;
    }
    let mut end = caret;
    let mut end_width = measured;
    while end < text.len() {
        let next = end_width.saturating_add_signed(advance(
            end.checked_sub(1).filter(|index| *index >= start).map(|index| text[index]), text[end], scale));
        if next > available { break; }
        end_width = next;
        end += 1;
    }
    TextViewport { start, end, caret_x: measured.min(available) }
}

// ------------------------=
// FUNC: caret_at
// DESC: Resolves a pointer to the nearest proportional insertion boundary in the currently visible slice.
// ------------------=
pub fn caret_at(text: &[u8], view: TextViewport, offset: i32, scale: usize) -> usize {
    let offset = offset.max(0) as usize;
    let mut position = 0usize;
    let mut previous = None;
    for index in view.start..view.end.min(text.len()) {
        let next = position.saturating_add_signed(advance(previous, text[index], scale));
        if offset < position + next.saturating_sub(position) / 2 { return index; }
        position = next;
        previous = Some(text[index]);
    }
    view.end.min(text.len())
}

// ------------------------=
// FUNC: child_bounds
// DESC: Aligns the child rail beside the widget and keeps the stack on screen after dragging.
// ------------------=
pub fn child_bounds(panel:Rect,position:usize,count:usize,width:usize,height:usize,scale:usize)->(Rect,Rect){
    let side=(44*scale) as i32;
    let gap=(8*scale) as i32;
    let total=(side+gap)*count as i32-gap;
    let top=panel.y.min(height as i32-total).max(0);
    let left=if panel.x>=side+gap {panel.x-side-gap}else{(panel.right()+gap).min(width as i32-side).max(0)};
    let icon=Rect{x:left,y:top+position as i32*(side+gap),width:side as u32,height:side as u32};
    let menu_width=(146*scale).min(width) as i32;
    let menu=Rect{x:if left>=menu_width+gap{left-menu_width-gap}else{(left+side+gap).min(width as i32-menu_width)},y:icon.y,width:menu_width as u32,height:(36*scale)as u32};
    (icon,menu)
}

// ------------------------=
// FUNC: child_bubble
// DESC: Places a readable chat card beside its node and keeps it inside the desktop.
// ------------------=
pub fn child_bubble(icon:Rect,panel:Rect,width:usize,height:usize,scale:usize)->Rect {
    let w=(300*scale).min(width) as u32;
    let h=(182*scale).min(height) as u32;
    let gap=(6*scale) as i32;
    let left=icon.x-gap-w as i32;
    let right=icon.right()+gap;
    let x=if (icon.x<panel.x && left>=0) || right+w as i32>width as i32 {left}else{right};
    Rect{x:x.clamp(0,width as i32-w as i32),y:icon.y.clamp(0,height as i32-h as i32),width:w,height:h}
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct ChildRailFrame {
    bounds: Option<Rect>,
    running: u8,
    hover: Option<(usize,usize)>,
    menu: Option<usize>,
    phase: u8,
}

impl ChildRailFrame {
    // ------------------------=
    // FUNC: new
    // DESC: Measures the visible nodes and open menu independently of the main widget's damage rectangle.
    // ------------------=
    pub fn new(panel: Rect, items: &[Option<(usize, bool)>], menu: Option<usize>,
        width: usize, height: usize, scale: usize, phase: u8) -> Self {
        let count = items.iter().flatten().count();
        let mut frame = Self::default();
        for (position, &(slot, active)) in items.iter().flatten().enumerate() {
            let (icon, popup) = child_bounds(panel, position, count, width, height, scale);
            let bounds = if menu == Some(slot) {
                frame.menu = menu;
                icon.union(popup)
            } else { icon };
            frame.bounds = Some(frame.bounds.map_or(bounds, |previous| previous.union(bounds)));
            if active {
                frame.running |= 1 << position;
                frame.phase = phase;
            }
        }
        frame
    }

    // ------------------------=
    // FUNC: bubble
    // DESC: Invalidates the previous and current hover card on selection, streaming or dismissal.
    // ------------------=
    pub fn bubble(mut self,slot:usize,length:usize,rect:Rect)->Self {
        self.hover=Some((slot,length));
        self.bounds=Some(self.bounds.map_or(rect,|bounds|bounds.union(rect)));
        self
    }

    // ------------------------=
    // FUNC: damage
    // DESC: Includes vacated pixels when nodes expire, move or close their inspection menu.
    // ------------------=
    pub fn damage(self, previous: Self) -> Option<Rect> {
        if self == previous { return None; }
        match (self.bounds, previous.bounds) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (a, b) => a.or(b),
        }
    }
}

#[cfg(test)]
mod coding_picker_tests {
    use super::*;
    // ------------------------=
    // FUNC: every_model_row_roundtrips_through_picker_state
    // DESC: Verifies every catalog row, including the appended fast model, survives publication and reading with bounded invalid selections.
    // ------------------=
    #[test]
    fn every_model_row_roundtrips_through_picker_state() {
        for selected in 0..MODEL_CHOICES {
            publish_model_menu(MenuState{open:true,selected});
            assert_eq!(model_menu(),MenuState{open:true,selected});
        }
        publish_model_menu(MenuState{open:true,selected:usize::MAX});
        assert_eq!(model_menu().selected,MODEL_CHOICES-1);
        publish_model_menu(MenuState::default());
        assert!(!model_menu().open);
    }
}
