//! Native spatial workflows, using the existing shell and object boundaries.
use super::*;
use crate::ui::app_launcher::motion::{DeferredSelection, Motion};
use crate::ui::spatial::{
    DropRequest, DropTarget, Item, Label, Preview, SpatialState, OVERVIEW_COUNT,
};

struct EditorSnapshot {
    document: TextDocument,
    path: [u8; 95],
    path_length: usize,
    name: [u8; 47],
    name_length: usize,
    scroll: usize,
    valid: bool,
}
const EMPTY_EDITOR: EditorSnapshot = EditorSnapshot {
    document: TextDocument::new(),
    path: [0; 95],
    path_length: 0,
    name: [0; 47],
    name_length: 0,
    scroll: 0,
    valid: false,
};
// BSP shell-owned storage, never copied or allocated in a paint/input-motion path.
static mut WORLD_EDITORS: [EditorSnapshot; 4] = [const { EMPTY_EDITOR }; 4];
type NavigatorSnapshot = (
    crate::runtime::object_navigation::FileNavigatorWorkspace,
    Option<crate::runtime::object_navigation::FileNavigatorState>,
);
static mut WORLD_NAVIGATORS: [Option<NavigatorSnapshot>; 4] = [None; 4];

pub(super) struct Controller {
    pub open: bool,
    switcher: bool,
    pub(super) state: SpatialState,
    owner: [u8; 16],
    tab: usize,
    focus: usize,
    notice: &'static [u8],
    motion: Motion,
    closing: bool,
    last_progress: i32,
    editing: u8,
    text: [u8; 192],
    length: usize,
    caret: usize,
    link: Option<usize>,
    writable: bool,
    drag: Option<(usize, i32, i32, SpatialState)>,
    damage: Option<(usize, usize, usize, usize)>,
    zoom: Motion,
    zoom_target: i32,
    last_zoom: i32,
    last_caret_phase: u64,
    selection: DeferredSelection,
    ghost: Option<(i32, i32)>,
    pub refresh: core::cell::Cell<bool>,
    previews: [Preview; OVERVIEW_COUNT],
    preview_count: usize,
    refreshed_at: u64,
    pub arriving: bool,
    arrival: Motion,
    pending_drop: Option<DropRequest>,
    settling: Option<(usize, usize, usize)>,
    settle: Motion,
    carousel_from: Option<i32>,
    carousel: Motion,
    last_carousel: i32,
    overflow_open: bool,
    footer_hover: Option<usize>,
    collection_detail: Option<usize>,
    last_orb_phase: u64,
    galaxy_planet: Option<usize>,
    galaxy_overview: bool,
    galaxy_birth_ms: [u64;16],
    galaxy_approach: Motion,
    galaxy_origin: (i32,i32),
}
impl Controller {
    // ------------------------=
    // FUNC: new
    // DESC: Initializes private, allocation-free interaction state.
    // ------------------=
    pub const fn new() -> Self {
        Self {
            open: false,
            switcher: false,
            state: SpatialState::new([0; 16]),
            owner: [0; 16],
            tab: 0,
            focus: 0,
            notice: b"Choose an open app to return to it.",
            motion: Motion::settled(0),
            closing: false,
            last_progress: -1,
            editing: 0,
            text: [0; 192],
            length: 0,
            caret: 0,
            link: None,
            writable: false,
            drag: None,
            damage: None,
            zoom: Motion::settled(0),
            zoom_target: 0,
            last_zoom: -1,
            last_caret_phase: 0,
            selection: DeferredSelection::new(),
            ghost: None,
            refresh: core::cell::Cell::new(false),
            previews: [Preview::EMPTY; OVERVIEW_COUNT],
            preview_count: 0,
            refreshed_at: 0,
            arriving: false,
            arrival: Motion::settled(255),
            pending_drop: None,
            settling: None,
            settle: Motion::settled(255),
            carousel_from: None,
            carousel: Motion::settled(255),
            last_carousel: -1,
            overflow_open: false,
            footer_hover: None,
            collection_detail: None,
            last_orb_phase: 0,
            galaxy_planet: None,
            galaxy_overview: true,
            galaxy_birth_ms: [0;16],
            galaxy_approach: Motion::settled(255),
            galaxy_origin:(500,480),
        }
    }
}
// ------------------------=
// FUNC: now
// DESC: Converts the shared monotonic clock to animation milliseconds.
// ------------------=
fn now() -> u64 {
    crate::ui::performance::monotonic_ns().unwrap_or(0) / 1_000_000
}

// Published scene state for the installed ARM input and animation harness.
#[unsafe(no_mangle)]
pub static mut INFINITY_GRAVITY_SCENE_STATE: [u64;8]=[0;8];

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: spatial_preserve_world_appearance
    // DESC: Keeps appearance edits in the active world when returning from Settings to the desktop.
    // ------------------=
    pub(super) fn spatial_preserve_world_appearance(&mut self) {
        if self.spatial.owner == self.current_user.0 && self.spatial.state.world_enabled {
            self.spatial_capture_appearance(self.spatial.state.active_world as usize);
        }
    }
    // ------------------------=
    // FUNC: spatial_capture_appearance
    // DESC: Saves the real current theme and palette alongside a world's window layout.
    // ------------------=
    fn spatial_capture_appearance(&mut self, index: usize) {
        if let Some((icon, accent, primary, skin)) = crate::runtime::with_runtime(|r| {
            let id = r.ui.skins.active().id;
            let skin = if id == crate::ui::skin::SkinId::from_bytes(b"infinity.diagnostic.light") {
                1
            } else if id == crate::ui::skin::SkinId::from_bytes(b"infinity.safe") {
                2
            } else {
                0
            };
            (
                r.ui.icons.active() as u8,
                r.ui.skins.accent_rgb(),
                r.ui.skins.primary_rgb(),
                skin,
            )
        }) {
            self.spatial.state.world_icons[index] = icon;
            self.spatial.state.world_accents[index] = accent;
            self.spatial.state.world_primary[index] = primary;
            self.spatial.state.world_skin[index] = skin;
        }
    }
    // ------------------------=
    // FUNC: spatial_apply_world_appearance
    // DESC: Applies the selected world wallpaper, icon family and accent through existing native appearance services.
    // ------------------=
    pub(super) fn spatial_apply_world_appearance(&mut self) {
        let state = self.spatial.state;
        crate::ui::spatial::publish_backdrop_tint(if self.spatial.owner == self.current_user.0 {
            state.backdrop_tint
        } else { [8, 23, 42, 165] });
        if self.spatial.owner != self.current_user.0 || !state.world_enabled {
            crate::ui::spatial::publish_world(255);
            return;
        }
        let world = state.active_world as usize;
        crate::ui::spatial::publish_world(world as u8);
        self.select_icon_theme(state.world_icons[world]);
        crate::runtime::with_runtime(|r| {
            let _ = r.ui.skins.activate(
                crate::ui::skin::SkinId::from_bytes(
                    [
                        b"infinity.default.dark".as_slice(),
                        b"infinity.diagnostic.light",
                        b"infinity.safe",
                    ][state.world_skin[world] as usize],
                ),
                crate::ui::skin::AppearanceScope::User,
            );
            let _ = r.ui.skins.set_accent(
                state.world_accents[world],
                crate::ui::skin::AppearanceScope::User,
            );
            let _ = r.ui.skins.set_primary(
                state.world_primary[world],
                crate::ui::skin::AppearanceScope::User,
            );
        });
    }
    // ------------------------=
    // FUNC: spatial_restore_world_appearance
    // DESC: Loads authenticated world metadata on installed login without opening the spatial overlay.
    // ------------------=
    pub(super) fn spatial_restore_world_appearance(&mut self) {
        crate::ui::spatial::publish_world(255);
        crate::ui::spatial::publish_backdrop_tint([8, 23, 42, 165]);
        if let Ok(state) =
            crate::storage::spatial_state::load(self.current_user.0, self.current_session.0)
        {
            self.spatial.state = state;
            self.spatial.owner = self.current_user.0;
            self.spatial.writable = true;
            self.spatial_apply_world_appearance();
        }
    }
    // ------------------------=
    // FUNC: spatial_choose_collection
    // DESC: Previews a named destination without changing source files or empty selections.
    // ------------------=
    fn spatial_choose_collection(&mut self, group: u8) {
        self.spatial.galaxy_planet=None;
        let start=if self.spatial.galaxy_overview && self.spatial.state.selected_ring==group { self.galaxy_camera().flight() } else {0};
        let origin=self.galaxy_camera().sun(&self.spatial.state,usize::from(group)).map_or((500,480),|b|(b.x,b.y));
        self.spatial.collection_detail=None;
        self.spatial.galaxy_overview=false;
        self.spatial.galaxy_origin=origin;
        self.spatial.galaxy_approach=Motion::settled(start);
        self.spatial.galaxy_approach.retarget(255,now(),1040,self.spatial.state.reduced_motion);
        if self.spatial.state.categories[group as usize]
            .get()
            .is_empty()
        {
            let old = self.spatial.state;
            let mut name = [0u8; 24];
            let label = crate::ui::spatial::collection_name(&self.spatial.state, group as usize);
            let length = label.len();
            name[..length].copy_from_slice(label);
            if self.spatial.state.categories.iter().any(|category| category.get().eq_ignore_ascii_case(&name[..length])) {
                self.spatial_action(1);
                return;
            }
            self.spatial.state.categories[group as usize].set(&name[..length]);
            self.spatial_commit(old);
        }
        let old = self.spatial.state;
        self.spatial.state.selected_ring = group;
        self.spatial.focus = self
            .spatial
            .state
            .items
            .iter()
            .position(|v| v.is_some_and(|i| i.collection == group))
            .unwrap_or(0);
        self.spatial_commit(old);
        self.spatial.notice = b"Solar system open. Add an idea planet or select a planet to explore its moons.";
    }
    // ------------------------=
    // FUNC: restore_font_preferences
    // DESC: Resets profile font state before loading the authenticated user's native checkpoint.
    // ------------------=
    pub(super) fn restore_font_preferences(&mut self) {
        let state=crate::storage::font_preferences(self.current_user.0,self.current_session.0,None)
            .unwrap_or(crate::runtime::font_preferences::Preferences::new());
        crate::runtime::font_preferences::publish(state);
        crate::runtime::font_faces::publish(state.selected);
        crate::ui::font_library::set_page(0);
        crate::ui::font_library::set_status(0);
    }
    // ------------------------=
    // FUNC: settings_font_pointer
    // DESC: Commits per-profile availability and selected face before changing live native UI rendering.
    // ------------------=
    pub(super) fn settings_font_pointer(&mut self, layout:SystemLayout, clicked:bool)->bool {
        use crate::ui::font_library::{self,Layout};
        if !clicked || self.system_focus!=1 || self.settings_window.expanded_row!=Some(6) {return false;}
        let geometry=layout.settings_window_geometry_for_section(self.settings_window,1);
        let detail=layout.settings_row_geometry_for_section(self.settings_window,6,1).detail;
        let p=crate::ui::geometry::Point{x:self.pointer_x*self.system.framebuffer_width as i32/1000,y:self.pointer_y*self.system.framebuffer_height as i32/1000};
        let Some(action)=Layout::new(detail,layout.scale()).hit(p,geometry.viewport,font_library::page()) else {return false;};
        self.settings_font_action(action);
        true
    }
    // ------------------------=
    // FUNC: settings_font_action
    // DESC: Applies the same durable font transaction for keyboard and pointer activation.
    // ------------------=
    fn settings_font_action(&mut self,action:crate::ui::font_library::Action) {
        use crate::ui::font_library::{self,Action};
        let mut state=crate::runtime::font_preferences::current();
        let changed=match action {
            Action::Previous=>{font_library::set_page(font_library::page().saturating_sub(1));return;},
            Action::Next=>{font_library::set_page(font_library::page()+1);return;},
            Action::Use(id)=>state.select(id),
            Action::Toggle(id)=>if state.contains(id) {state.remove(id)}else{state.install(id)},
        };
        if changed.is_err() {return;}
        match crate::storage::font_preferences(self.current_user.0,self.current_session.0,Some(state)) {
            Ok(saved)=>{
                crate::runtime::font_preferences::publish(saved);
                crate::runtime::font_faces::publish(saved.selected);
                font_library::set_status(1);
            },
            Err(_)=>font_library::set_status(2),
        }
    }
    // ------------------------=
    // FUNC: settings_font_key
    // DESC: Supports bounded arrow navigation, Enter selection, Delete availability and Escape dismissal.
    // ------------------=
    pub(super) fn settings_font_key(&mut self,key:ConsoleKey)->bool {
        use crate::ui::font_library::{self,Action};
        if self.mode!=ConsoleMode::Settings || self.system_focus!=1 || self.settings_window.expanded_row!=Some(6) {return false;}
        match key {
            ConsoleKey::Up=>font_library::set_focus(font_library::focus().saturating_sub(1)),
            ConsoleKey::Down=>font_library::set_focus(font_library::focus()+1),
            ConsoleKey::Left=>self.settings_font_action(Action::Previous),
            ConsoleKey::Right=>self.settings_font_action(Action::Next),
            ConsoleKey::Enter=>self.settings_font_action(Action::Use((font_library::page()*6+font_library::focus()+1) as u8)),
            ConsoleKey::Delete=>self.settings_font_action(Action::Toggle((font_library::page()*6+font_library::focus()+1) as u8)),
            ConsoleKey::Escape=>{self.settings_window.expanded_row=None;},
            _=>return false,
        }
        true
    }
    // ------------------------=
    // FUNC: settings_personalization_pointer
    // DESC: Captures native sliders, previews changes immediately and commits user-owned preferences only on release.
    // ------------------=
    pub(super) fn settings_personalization_pointer(&mut self, layout: SystemLayout, clicked: bool, released: bool, held: bool) -> bool {
        use crate::ui::personalization::{Layout, Target, TINTS};
        use crate::ui::input_preferences::{self, Preferences};
        let pointer=self.system_focus==5 && self.settings_window.expanded_row==Some(2);
        let tint=self.system_focus==1 && self.settings_window.expanded_row==Some(7);
        if !pointer && !tint {if self.personalization_drag.is_some(){self.cancel_personalization_drag();}return false;}
        let index=if pointer {2}else{7};
        let window=layout.settings_window_geometry_for_section(self.settings_window,self.system_focus);
        let detail=layout.settings_row_geometry_for_section(self.settings_window,index,self.system_focus).detail;
        let s=layout.scale();
        let controls=Layout::new(detail,s,pointer);
        let point=crate::ui::geometry::Point {x:self.pointer_x*self.system.framebuffer_width as i32/1000,y:self.pointer_y*self.system.framebuffer_height as i32/1000};
        let target=if clicked {controls.hit(point,window.viewport)} else {None};
        if target.is_none() && self.personalization_drag.is_none() {return false;}
        if tint && self.spatial.owner!=self.current_user.0 {
            match crate::storage::spatial_state::load(self.current_user.0,self.current_session.0) {
                Ok(state)=>{self.spatial.state=state;self.spatial.writable=true;},
                Err(crate::storage::object::ObjectError::NotFound | crate::storage::object::ObjectError::NamespaceNotFound)=>{self.spatial.state=SpatialState::new(self.current_user.0);self.spatial.writable=true;},
                Err(_)=>{crate::ui::personalization::set_save_status(3);return true;},
            }
            self.spatial.owner=self.current_user.0;
        }
        let before=input_preferences::current().encode();
        let old_tint=self.spatial.state.backdrop_tint;
        if let Some(Target::Slider(i))=target {self.personalization_drag=Some((pointer,i,before,old_tint));crate::ui::personalization::set_save_status(1);}
        if let Some((_,i,_,_))=self.personalization_drag {
            if held || released {
                if pointer {
                    let mut p=input_preferences::current();
                    let value=controls.value(i,point.x,if i==0 {9}else{5})+1;
                    if i==0 {p.speed=value;} else {p.cursor_size=value;}
                    input_preferences::apply(p);
                } else {
                    self.spatial.state.backdrop_tint[i]=controls.value(i,point.x,255);
                    crate::ui::spatial::publish_backdrop_tint(self.spatial.state.backdrop_tint);
                }
            }
        }
        if let Some(Target::Choice(i))=target {
            if pointer {let mut p=input_preferences::current();p.cursor_style=i as u8;input_preferences::apply(p);}
            else {self.spatial.state.backdrop_tint=TINTS[i];crate::ui::spatial::publish_backdrop_tint(TINTS[i]);}
        }
        if released || matches!(target,Some(Target::Choice(_))) {
            let (_,_,old_input,original_tint)=self.personalization_drag.take().unwrap_or((pointer,0,before,old_tint));
            if pointer {
                let saved=self.persist_desktop_layout();
                if !saved {input_preferences::apply(Preferences::decode(old_input));let _=self.checkpoint_desktop_layout();}
                crate::ui::personalization::set_save_status(if saved {2}else{3});
            } else {
                let mut old=self.spatial.state;old.backdrop_tint=original_tint;
                let saved=self.spatial_commit(old);
                crate::ui::personalization::set_save_status(if saved {2}else{3});
                crate::ui::spatial::publish_backdrop_tint(self.spatial.state.backdrop_tint);
                crate::bootstrap::spatial_invalidate_transition();
            }
        }
        true
    }
    // ------------------------=
    // FUNC: cancel_personalization_drag
    // DESC: Restores the pre-drag values if navigation or locking interrupts a preview before release.
    // ------------------=
    pub(super) fn cancel_personalization_drag(&mut self) {
        if let Some((pointer,_,input,tint))=self.personalization_drag.take() {
            if pointer {crate::ui::input_preferences::apply(crate::ui::input_preferences::Preferences::decode(input));}
            else {self.spatial.state.backdrop_tint=tint;crate::ui::spatial::publish_backdrop_tint(tint);}
        }
        crate::ui::personalization::set_save_status(0);
    }
    // ------------------------=
    // FUNC: spatial_confirm_drop
    // DESC: Applies an explicit drop only after confirmation, revalidating source identity and never moving originals.
    // ------------------=
    fn spatial_confirm_drop(&mut self) {
        let Some(request) = self.spatial.pending_drop.take() else {
            return;
        };
        let Some(item) = self.spatial.state.items[request.index] else {
            return;
        };
        self.spatial.focus = request.index;
        match request.target {
            DropTarget::Collection(group) => {
                let old = self.spatial.state;
                if self.spatial.state.categories[group as usize]
                    .get()
                    .is_empty()
                {
                    self.spatial.notice = b"Create the solar system first.";
                    return;
                }
                self.spatial.state.selected_ring = group;
                let (x, y, _, _) = crate::ui::spatial::item_card(request.index, &item);
                let target_x = (80 + usize::from(group) * 210).min(710) as u16;
                let target_y = (230 + request.index / 4 * 130) as u16;
                if self
                    .spatial
                    .state
                    .place(
                        self.current_user.0,
                        request.index,
                        group,
                        target_x,
                        target_y,
                    )
                    .is_ok()
                    && self.spatial_commit(old)
                {
                    self.spatial.settling = Some((request.index, x, y));
                    self.spatial.settle = Motion::settled(0);
                    self.spatial.settle.retarget(
                        255,
                        now(),
                        180,
                        self.spatial.state.reduced_motion
                            || crate::ui::performance::monotonic_ns().is_none(),
                    );
                }
            }
            DropTarget::Editor | DropTarget::Folder(_) => {
                if crate::storage::namespace_resolve(item.path.get())
                    .ok()
                    .map(|id| id.0)
                    != Some(item.object)
                {
                    self.spatial.notice =
                        b"Source moved or unavailable. Recollect it before dropping.";
                    return;
                }
                if matches!(request.target, DropTarget::Editor) {
                    if !crate::storage::object_inspect_path(item.path.get()).is_ok_and(|(m, _)| {
                        m.content_type == crate::storage::object::ContentType::Utf8Text
                    }) {
                        self.spatial.notice =
                            b"The editor accepts text files. Source files are unchanged.";
                        return;
                    }
                    self.spatial_close();
                    self.open_text_editor_path(item.path.get());
                    self.redraw();
                    return;
                }
                let DropTarget::Folder(parent) = request.target else {
                    return;
                };
                let leaf = crate::runtime::object_navigation::namespace_basename(item.path.get());
                for suffix in 0..100usize {
                    let mut name = [0u8; 64];
                    if leaf.len() > 48 {
                        break;
                    }
                    name[..leaf.len()].copy_from_slice(leaf);
                    let mut length = leaf.len();
                    if suffix != 0 {
                        name[length..length + 6].copy_from_slice(b" copy ");
                        length += 6;
                        length += write_decimal(&mut name[length..], suffix);
                    }
                    let Ok(destination) = crate::runtime::object_navigation::namespace_child_path(
                        parent.get(),
                        &name[..length],
                    ) else {
                        break;
                    };
                    match crate::storage::object_copy_path(item.path.get(), destination.as_bytes())
                    {
                        Ok(_) => {
                            self.spatial.notice =
                                b"Copy created in File Navigator. Original file unchanged.";
                            self.spatial.refresh.set(true);
                            return;
                        }
                        Err(crate::storage::object::ObjectError::NameConflict) => continue,
                        Err(_) => break,
                    }
                }
                self.spatial.notice = b"Copy failed or unsupported. No source file was moved.";
            }
        }
    }
    // ------------------------=
    // FUNC: spatial_previews
    // DESC: Projects independent navigator identities and application visibility outside the paint path.
    // ------------------=
    fn spatial_previews(&mut self) {
        let mut entries = [Preview::EMPTY; OVERVIEW_COUNT];
        let mut count = 0;
        crate::runtime::with_runtime(|r| {
            for index in 0..crate::runtime::object_navigation::MAX_FILE_NAVIGATOR_INSTANCES {
                if let Some(window) = r.file_navigators.window(index) {
                    if !window.visible {
                        continue;
                    }
                    let mut p = Preview::EMPTY;
                    p.slot = 6 + index;
                    p.navigator = Some(index);
                    p.visible = true;
                    p.label.set(window.state.active_namespace_ref.as_bytes());
                    entries[count] = p;
                    count += 1;
                }
            }
        });
        if count == 0 {
            entries[0].label.set(b"Files");
            entries[0].visible = self.home_window_visible;
            count = 1;
        }
        let (editor, command, tasks) = self.desktop_app_windows();
        for (app, visible, label) in [
            (1, command.visible, b"Command".as_slice()),
            (2, editor.visible, b"Text Editor"),
            (3, tasks.visible, b"Task Manager"),
            (4, self.settings_open, b"Settings"),
        ] {
            let mut p = Preview::EMPTY;
            p.app = app;
            p.slot = app as usize;
            p.visible = visible;
            p.label.set(label);
            entries[count] = p;
            count += 1;
        }
        self.spatial.previews = entries;
        self.spatial.preview_count = count;
        if self.spatial.tab == 0 {
            self.spatial.focus = self.spatial.focus.min(count - 1);
        }
    }
    // ------------------------=
    // FUNC: spatial_open
    // DESC: Opens the native overlay after loading only this authenticated user's checkpoint.
    // ------------------=
    pub(super) fn spatial_open(&mut self) {
        self.spatial_open_surface(false, 2);
    }
    // ------------------------=
    // FUNC: spatial_assistant_action
    // DESC: Routes explicit spatial assistant operations through normal selection and editor workflows without bypassing confirmation.
    // ------------------=
    pub(super) fn spatial_assistant_action(&mut self,action:crate::ui::app_assistant::Action)->bool {
        use crate::ui::app_assistant::Action;
        if !self.spatial.open || self.spatial.editing!=0 || self.spatial.pending_drop.is_some() {return false;}
        let key=match action {
            Action::NextItem=>Some(ConsoleKey::Right),Action::PreviousItem=>Some(ConsoleKey::Left),
            Action::ActivateItem=>Some(ConsoleKey::Enter),
            Action::AddIdea if self.spatial.tab==2=>Some(ConsoleKey::Character(b't')),
            Action::NewCategory if self.spatial.tab==2=>Some(ConsoleKey::Character(b'n')),
            Action::ZoomIn if matches!(self.spatial.tab,0|2)=>Some(ConsoleKey::Character(b'+')),
            Action::ZoomOut if matches!(self.spatial.tab,0|2)=>Some(ConsoleKey::Character(b'-')),_=>None};
        let Some(key)=key else{return false;};self.spatial_input(key);true
    }
    // ------------------------=
    // FUNC: holographic_open
    // DESC: Opens Holographic Desktop as an independent app-switching surface.
    // ------------------=
    pub(super) fn holographic_open(&mut self) {
        self.spatial_open_surface(true, 0);
    }
    // ------------------------=
    // FUNC: worldshift_open
    // DESC: Opens World Shift as an independent environment-selection interface.
    // ------------------=
    pub(super) fn worldshift_open(&mut self) {
        self.spatial_open_surface(false, 1);
    }
    // ------------------------=
    // FUNC: spatial_select_named_world
    // DESC: Uses the persisted World Shift workflow and confirms stored and published destination state.
    // ------------------=
    pub(super) fn spatial_select_named_world(&mut self,name:&[u8])->bool {
        self.worldshift_open();
        if self.spatial.owner!=self.current_user.0 || !self.spatial.writable {return false;}
        let defaults=[b"Home".as_slice(),b"Create",b"Research",b"Explore"];
        let name=if name.eq_ignore_ascii_case(b"reserch"){b"Research".as_slice()}else{name};
        let Some(index)=(0..4).find(|i| {
            let saved=self.spatial.state.worlds[*i].name.get();
            let label=if saved.is_empty(){defaults[*i]}else{saved};
            label.eq_ignore_ascii_case(name)
        }) else{return false;};
        self.spatial.focus=index;
        self.spatial_execute_action(0);
        self.spatial.state.world_enabled && self.spatial.state.active_world as usize==index
            && crate::ui::spatial::desktop_world() as usize==index
            && crate::storage::spatial_state::load(self.current_user.0,self.current_session.0)
                .is_ok_and(|state|state.world_enabled && state.active_world as usize==index)
    }
    // ------------------------=
    // FUNC: spatial_open_surface
    // DESC: Opens either the independent app switcher or the configuration workspace.
    // ------------------=
    fn spatial_open_surface(&mut self, switcher: bool, tab: usize) {
        if self.current_session.is_zero() {
            return;
        }
        if self.mode == ConsoleMode::AppLauncher {
            self.close_app_launcher();
        }
        if self.mode == ConsoleMode::SystemMenu {
            self.close_shell_menu();
        }
        if self.spatial.owner != self.current_user.0 {
            unsafe {
                for snapshot in &mut *(&raw mut WORLD_EDITORS) {
                    *snapshot = EMPTY_EDITOR;
                }
                *(&raw mut WORLD_NAVIGATORS) = [None; 4];
            }
            self.spatial = Controller::new();
            self.spatial.owner = self.current_user.0;
            match crate::storage::spatial_state::load(self.current_user.0, self.current_session.0) {
                Ok(state) => {
                    self.spatial.state = state;
                    self.spatial.writable = true;
                }
                Err(
                    crate::storage::object::ObjectError::NotFound
                    | crate::storage::object::ObjectError::NamespaceNotFound,
                ) => {
                    self.spatial.state = SpatialState::new(self.current_user.0);
                    self.spatial.writable = true;
                }
                Err(_) => {
                    self.spatial.notice =
                        b"Checkpoint unavailable. Existing data will not be overwritten.";
                }
            }
        }
        self.checkpoint_active_file_navigator();
        self.spatial.switcher = switcher;
        self.spatial.tab = tab.min(4);
        self.spatial.galaxy_planet=None;
        self.spatial.focus = 0;
        self.spatial_previews();
        self.redraw();
        if !self.ensure_app_task(crate::runtime::task_manager::IMAGE_SPATIAL){return;}
        self.spatial.open = true;
        self.spatial.notice = if switcher {
            b"Choose a window. Inspect its live surface, then return to work."
        } else if tab == 1 {
            b"Choose a world. Your windows, appearance, and locations travel with you."
        } else {
            b"Shape collections, matter, and relationships in your spatial workspace."
        };
        self.spatial.closing = false;
        self.spatial.carousel_from = None;
        self.spatial.last_progress = -1;
        self.spatial.motion = Motion::settled(0);
        self.spatial.motion.retarget(
            255,
            now(),
            220,
            self.spatial.state.reduced_motion || crate::ui::performance::monotonic_ns().is_none(),
        );
        self.spatial_present();
        // Preparation is not animation time: retain the full visual scene before
        // starting the finite reveal so slow cold capture cannot skip its frames.
        self.spatial.motion = Motion::settled(0);
        self.spatial.motion.retarget(
            255,
            now(),
            220,
            self.spatial.state.reduced_motion || crate::ui::performance::monotonic_ns().is_none(),
        );
    }
    // ------------------------=
    // FUNC: spatial_close
    // DESC: Restores the desktop without discarding any running application or document.
    // ------------------=
    pub(super) fn spatial_close(&mut self) {
        if let Some((_, _, _, old)) = self.spatial.drag.take() {
            self.spatial.state = old;
        }
        self.end_surface_task(crate::runtime::task_manager::IMAGE_SPATIAL);
        self.spatial.open = false;
        self.spatial.selection.cancel();
        self.spatial.ghost = None;
        self.spatial.pending_drop = None;
        self.spatial.settling = None;
        self.spatial.closing = false;
        self.spatial.editing = 0;
        self.spatial.text.fill(0);
        self.spatial.length = 0;
        crate::bootstrap::spatial_close();
        self.redraw();
    }
    // ------------------------=
    // FUNC: spatial_present
    // DESC: Renders retained previews; no application query or layout work is performed in painting.
    // ------------------=
    pub(super) fn spatial_present(&self) {
        unsafe {core::ptr::write_volatile(&raw mut INFINITY_GRAVITY_SCENE_STATE,[
            self.spatial.open as u64,self.spatial.tab as u64,self.spatial.editing as u64,
            self.spatial.galaxy_overview as u64,self.spatial.galaxy_planet.map_or(0,|i|i as u64+1),
            self.spatial.state.items.iter().flatten().count() as u64,self.spatial.last_orb_phase,self.spatial.state.reduced_motion as u64]);}
        let mut painted = self.spatial.state;
        if let Some((index, x, y)) = self.spatial.settling {
            if let Some(item) = painted.items[index].as_mut() {
                let t = self.spatial.settle.value(now()).clamp(0, 255) as u8;
                item.x = crate::ui::app_launcher::motion::settle_position(
                    x as i32,
                    i32::from(item.x),
                    t,
                )
                .clamp(80, 710) as u16;
                item.y = crate::ui::app_launcher::motion::settle_position(
                    y as i32,
                    i32::from(item.y),
                    t,
                )
                .clamp(230, 620) as u16;
            }
        }
        crate::bootstrap::spatial_present(
            &painted,
            self.spatial.switcher,
            self.spatial.tab,
            self.spatial.focus,
            &self.spatial.previews[..self.spatial.preview_count],
            self.spatial.notice,
            self.spatial.motion.value(now()).clamp(0, 255) as u8,
            self.pointer_x,
            self.pointer_y,
            if self.spatial.editing != 0 {
                Some((
                    &self.spatial.text[..self.spatial.length],
                    self.spatial.caret,
                    self.spatial.editing,
                ))
            } else {
                None
            },
            self.spatial.damage,
            self.spatial.zoom.value(now()).clamp(0, 255) as u8,
            if self.spatial.tab == 2 {
                self.spatial.drag.filter(|(_,x,y,_)| (self.pointer_x-*x).abs()+(self.pointer_y-*y).abs()>6).map(|d|d.0)
            } else {
                self.spatial.ghost.and(self.spatial.drag.map(|d| d.0))
            },
            self.spatial.pending_drop,
            self.spatial.overflow_open,
            self.spatial.collection_detail,
            self.galaxy_camera(),
            if self.spatial.tab == 0 {
                self.spatial
                    .carousel_from
                    .map(|from| (from, self.spatial.carousel.value(now()).clamp(0, 255) as u8))
            } else {
                None
            },
        );
    }
    // ------------------------=
    // FUNC: spatial_tick
    // DESC: Schedules only changing animation frames and settles without idle repaints.
    // ------------------=
    pub(super) fn spatial_tick(&mut self) -> bool {
        if self.spatial.tab == 0 && self.spatial.carousel_from.is_some() && !self.spatial.closing {
            let progress = self.spatial.carousel.value(now());
            if progress != self.spatial.last_carousel {
                self.spatial.last_carousel = progress;
                if progress == 255 {
                    self.spatial.carousel_from = None;
                    crate::bootstrap::spatial_invalidate_transition();
                }
                self.spatial_present();
                return true;
            }
        }
        if self.spatial.settling.is_some() {
            if !self.spatial.settle.active(now()) {
                self.spatial.settling = None;
            }
            self.spatial.damage = Some((70, 220, 850, 530));
            self.spatial_present();
            self.spatial.damage = None;
            return true;
        }
        if crate::ui::spatial::refresh_due(
            self.spatial.refresh.get(),
            now().saturating_sub(self.spatial.refreshed_at),
            self.spatial.motion.active(now())
                || self.spatial.zoom.active(now())
                || self.spatial.carousel.active(now()),
            self.spatial.closing,
        ) {
            self.spatial.refresh.set(false);
            self.spatial.refreshed_at = now();
            crate::bootstrap::spatial_refresh_begin();
            self.redraw_scene();
            crate::bootstrap::spatial_refresh_end();
            self.spatial_previews();
            self.spatial_present();
            return true;
        }
        let progress = self.spatial.motion.value(now());
        if self.spatial.closing && progress == 0 {
            if let Some((tab, focus)) = self.spatial.selection.finish(progress) {
                self.spatial.closing = false;
                self.spatial.tab = tab;
                self.spatial.focus = focus;
                if tab == 1 {
                    crate::bootstrap::spatial_arrival_begin();
                }
                self.spatial_execute_action(0);
                if tab == 1 {
                    if self.spatial.open {
                        crate::bootstrap::spatial_arrival_cancel();
                    } else {
                        crate::bootstrap::spatial_arrival_capture();
                        self.spatial.arriving = true;
                        self.spatial.arrival = Motion::settled(0);
                        self.spatial.arrival.retarget(
                            255,
                            now(),
                            180,
                            self.spatial.state.reduced_motion
                                || crate::ui::performance::monotonic_ns().is_none(),
                        );
                        self.spatial_arrival_tick();
                    }
                }
                if self.spatial.open {
                    self.spatial.motion.retarget(
                        255,
                        now(),
                        220,
                        self.spatial.state.reduced_motion,
                    );
                }
                return true;
            }
            self.spatial_close();
            return true;
        }
        if self.spatial.tab == 2 && progress == 255 && !self.spatial.state.reduced_motion && self.spatial.editing==0 && self.spatial.drag.is_none() && self.spatial.collection_detail.is_none() && !self.spatial.overflow_open && self.spatial.pending_drop.is_none() {
            let orb_phase = now() / 34;
            if orb_phase != self.spatial.last_orb_phase {
                self.spatial.last_orb_phase = orb_phase;
                self.spatial.damage = Some((0, 140, 1000, 680));
                self.spatial_present();
                self.spatial.damage = None;
                return true;
            }
        }
        let zoom = self.spatial.zoom.value(now());
        let phase = now() / 500;
        if self.spatial.editing != 0 && phase != self.spatial.last_caret_phase {
            self.spatial.last_caret_phase = phase;
            self.spatial.damage = Some((95, 385, 810, 160));
            self.spatial_present();
            self.spatial.damage = None;
            return true;
        }
        if progress == self.spatial.last_progress && zoom == self.spatial.last_zoom {
            return false;
        }
        self.spatial.last_progress = progress;
        self.spatial.last_zoom = zoom;
        self.spatial_present();
        true
    }
    // ------------------------=
    // FUNC: spatial_arrival_tick
    // DESC: Presents the committed destination from a retained frame without rerunning app painters.
    // ------------------=
    pub(super) fn spatial_arrival_tick(&mut self) -> bool {
        let value = self.spatial.arrival.value(now()).clamp(0, 255) as u8;
        crate::bootstrap::spatial_arrival_present(value, self.pointer_x, self.pointer_y);
        if value == 255 {
            self.spatial.arriving = false;
        }
        true
    }
    // ------------------------=
    // FUNC: spatial_finish_arrival
    // DESC: Finishes presentation immediately before accepting new user input.
    // ------------------=
    pub(super) fn spatial_finish_arrival(&mut self) {
        if self.spatial.arriving {
            crate::bootstrap::spatial_arrival_present(255, self.pointer_x, self.pointer_y);
            self.spatial.arriving = false;
        }
    }
    // ------------------------=
    // FUNC: spatial_commit
    // DESC: Persists a complete checkpoint, rolling back visible metadata on storage failure.
    // ------------------=
    fn spatial_commit(&mut self, previous: SpatialState) -> bool {
        if !self.spatial.writable
            || crate::storage::spatial_state::commit(
                self.current_user.0,
                self.current_session.0,
                &self.spatial.state,
            )
            .is_err()
        {
            self.spatial.state = previous;
            self.spatial.notice = b"Could not save. No references or source files were changed.";
            return false;
        }
        self.spatial.notice = b"Saved to your installed workspace.";
        true
    }
    // ------------------------=
    // FUNC: spatial_cycle
    // DESC: Opens the holographic carousel and advances its selection without activating or discarding edits.
    // ------------------=
    pub(super) fn spatial_cycle(&mut self, reverse: bool) {
        if self.spatial.pending_drop.is_some() || self.spatial.editing != 0 {
            return;
        }
        if !self.spatial.open || !self.spatial.switcher {
            if self.spatial.open { self.spatial_close(); }
            self.spatial_open_surface(true, 0);
            self.spatial.motion = Motion::settled(255);
            self.spatial_present();
        }
        self.spatial_input(if reverse {
            ConsoleKey::Left
        } else {
            ConsoleKey::Right
        });
    }
    // ------------------------=
    // FUNC: spatial_input
    // DESC: Provides keyboard navigation, explicit reference removal, and normal bounded text editing.
    // ------------------=
    pub(super) fn spatial_input(&mut self, key: ConsoleKey) {
        if !matches!(key, ConsoleKey::Escape)
            || self.spatial.pending_drop.is_some()
            || self.spatial.editing != 0
            || self.spatial.drag.is_some()
            || self.spatial.closing
        {
            crate::bootstrap::spatial_invalidate_transition();
        }
        if self.spatial.pending_drop.is_some() {
            match key {
                ConsoleKey::Enter => self.spatial_confirm_drop(),
                ConsoleKey::Escape => {
                    self.spatial.pending_drop = None;
                    self.spatial.notice = b"Drop cancelled. Source files are unchanged.";
                }
                _ => {}
            }
            if self.spatial.open {
                self.spatial_present();
            }
            return;
        }
        self.spatial.settling = None;
        if self.spatial.closing && self.spatial.selection.cancel() {
            self.spatial.closing = false;
            self.spatial
                .motion
                .retarget(255, now(), 180, self.spatial.state.reduced_motion);
            self.spatial.notice = b"Switch cancelled. Your workspace is unchanged.";
            self.spatial_present();
            return;
        }
        if let Some((_, _, _, old)) = self.spatial.drag.take() {
            self.spatial.state = old;
        }
        self.spatial.ghost = None;
        if self.spatial.editing != 0 {
            if matches!(key, ConsoleKey::Escape) {
                self.spatial.editing = 0;
            } else if matches!(key, ConsoleKey::Enter) {
                self.spatial_accept_text();
            } else if self.spatial.editing != 6 {
                let s = &mut self.spatial;
                match key {
                    ConsoleKey::Character(c) => {
                        crate::ui::text_input::insert_ascii(
                            &mut s.text,
                            &mut s.length,
                            &mut s.caret,
                            c,
                        );
                    }
                    ConsoleKey::Backspace => {
                        crate::ui::text_input::backspace(&mut s.text, &mut s.length, &mut s.caret);
                    }
                    ConsoleKey::Delete => {
                        crate::ui::text_input::delete(&mut s.text, &mut s.length, &mut s.caret);
                    }
                    ConsoleKey::Left => {
                        crate::ui::text_input::move_caret(&mut s.caret, s.length, -1);
                    }
                    ConsoleKey::Right => {
                        crate::ui::text_input::move_caret(&mut s.caret, s.length, 1);
                    }
                    ConsoleKey::Home => {
                        s.caret = 0;
                    }
                    ConsoleKey::End => {
                        s.caret = s.length;
                    }
                    _ => {}
                }
                self.spatial.damage = Some((95, 385, 810, 160));
            }
            self.spatial_present();
            self.spatial.damage = None;
            return;
        }
        let count = if self.spatial.tab == 0 {
            self.spatial.preview_count.max(1)
        } else if self.spatial.tab == 1 {
            4
        } else {
            16
        };
        let previous_focus = self.spatial.focus;
        let previous_tab = self.spatial.tab;
        match key {
            ConsoleKey::Character(b'c') if self.spatial.tab >= 2 => self.spatial_action(0),
            ConsoleKey::Character(b's') if self.spatial.tab == 1 => self.spatial_action(1),
            ConsoleKey::Character(b'r') if self.spatial.tab == 1 => self.spatial_action(2),
            ConsoleKey::Character(b't') if self.spatial.tab == 3 => self.spatial_action(1),
            ConsoleKey::Character(b'l') if self.spatial.tab == 4 => self.spatial_action(1),
            ConsoleKey::Character(value @ b'1'..=b'4') if self.spatial.tab == 2 => {
                self.spatial_choose_collection(value - b'1')
            }
            ConsoleKey::Character(b't') if self.spatial.tab == 2 => self.spatial_action(0),
            ConsoleKey::Character(b'n') if self.spatial.tab == 2 => self.spatial_action(1),
            ConsoleKey::Character(b'i') if self.spatial.tab == 2 => self.spatial_action(4),
            ConsoleKey::Character(b' ') if self.spatial.tab == 2 => self.spatial_action(5),
            ConsoleKey::Character(b'+' | b'=') if self.spatial.tab == 2 => {
                self.spatial_scroll(1);
            }
            ConsoleKey::Character(b'-') if self.spatial.tab == 2 => {
                self.spatial_scroll(-1);
            }
            ConsoleKey::Character(b'm') if self.spatial.tab < 2 => self.spatial_action(3),
            ConsoleKey::Character(b'+' | b'=') if self.spatial.tab == 0 => {
                self.spatial_scroll(1);
            }
            ConsoleKey::Character(b'-') if self.spatial.tab == 0 => {
                self.spatial_scroll(-1);
            }
            ConsoleKey::Escape if self.spatial.tab==2 && !self.spatial.galaxy_overview=>{self.galaxy_back();},
            ConsoleKey::Escape | ConsoleKey::Shortcut(b'K') => {
                self.spatial.carousel_from = None;
                crate::bootstrap::spatial_invalidate_transition();
                self.spatial.closing = true;
                self.spatial.motion.retarget(
                    0,
                    now(),
                    160,
                    self.spatial.state.reduced_motion
                        || crate::ui::performance::monotonic_ns().is_none(),
                );
            }
            ConsoleKey::Tab(back) => {
                if self.spatial.switcher { self.spatial_cycle(back); return; }
                if self.spatial.tab == 1 { return; }
                self.spatial.tab = 2 + (self.spatial.tab - 2 + if back { 2 } else { 1 }) % 3;
                self.spatial.focus = 0;
                self.spatial.link = None;
                self.spatial_reveal();
            }
            ConsoleKey::Left | ConsoleKey::Right if self.spatial.tab >= 2 => {
                self.spatial.focus = crate::ui::spatial::next_reference(
                    &self.spatial.state,
                    self.spatial.focus,
                    matches!(key, ConsoleKey::Left),
                );
                if self.spatial.tab == 2 {
                    for _ in 0..16 {
                        if self.spatial.state.items[self.spatial.focus]
                            .is_some_and(|i| i.collection == self.spatial.state.selected_ring)
                            && self.galaxy_camera().body(&self.spatial.state,self.spatial.focus).is_some()
                        {
                            break;
                        }
                        self.spatial.focus = crate::ui::spatial::next_reference(
                            &self.spatial.state,
                            self.spatial.focus,
                            matches!(key, ConsoleKey::Left),
                        );
                    }
                }
            }
            ConsoleKey::Left => self.spatial.focus = (self.spatial.focus + count - 1) % count,
            ConsoleKey::Right => self.spatial.focus = (self.spatial.focus + 1) % count,
            ConsoleKey::Up => {
                self.spatial.focus =
                    self.spatial
                        .focus
                        .saturating_sub(if self.spatial.tab == 0 && count <= 5 {
                            3
                        } else {
                            4
                        })
            }
            ConsoleKey::Down => {
                self.spatial.focus = (self.spatial.focus
                    + if self.spatial.tab == 0 && count <= 5 {
                        3
                    } else {
                        4
                    })
                .min(count - 1)
            }
            ConsoleKey::Enter if self.spatial.tab==2 && self.spatial.galaxy_overview => { self.spatial_choose_collection(self.spatial.state.selected_ring); },
            ConsoleKey::Enter if self.spatial.tab==2 => { self.galaxy_enter(self.spatial.focus); },
            ConsoleKey::Enter => self.spatial_action(if self.spatial.tab < 2 { 0 } else { 3 }),
            ConsoleKey::Delete if self.spatial.tab >= 2 => self.spatial_action(2),
            _ => {}
        }
        if self.spatial.switcher && previous_tab == 0 && self.spatial.tab == 0 && self.spatial.focus != previous_focus {
            self.spatial_start_carousel(previous_focus);
        }
        if self.spatial.open {
            self.spatial_present();
        }
    }
    // ------------------------=
    // FUNC: spatial_pointer
    // DESC: Routes explicit clicks while keeping ordinary pointer motion cursor-only.
    // ------------------=
    pub(super) fn spatial_pointer(&mut self, clicked: bool, released: bool) {
        if clicked || released || self.spatial.drag.is_some() {
            crate::bootstrap::spatial_invalidate_transition();
        }
        if self.spatial.pending_drop.is_some() {
            if clicked && (540..588).contains(&self.pointer_y) {
                if (540..830).contains(&self.pointer_x) {
                    self.spatial_input(ConsoleKey::Enter);
                } else if (170..460).contains(&self.pointer_x) {
                    self.spatial_input(ConsoleKey::Escape);
                }
            }
            crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            return;
        }
        if clicked {
            self.spatial.settling = None;
        }
        if self.spatial.closing {
            if clicked {
                self.spatial_input(ConsoleKey::Escape);
            } else {
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            }
            return;
        }
        crate::ui::text_input::set_pointer_shape(
            if self.spatial.editing != 0
                && (100..900).contains(&self.pointer_x)
                && (415..500).contains(&self.pointer_y)
            {
                crate::ui::text_input::PointerShape::Text
            } else {
                crate::ui::text_input::PointerShape::Default
            },
        );
        if let Some((index, x, y, old)) = self.spatial.drag {
            let moved = (self.pointer_x - x).abs() + (self.pointer_y - y).abs() > 6;
            if self.spatial.tab == 3 {
                if released {
                    self.spatial.drag = None;
                    self.spatial.ghost = None;
                    if moved
                        && self.pointer_y < 570
                        && self.mode == ConsoleMode::Desktop
                        && self.desktop_app == DesktopAppKind::TextEditor
                    {
                        let (editor, _, _) = self.desktop_app_windows();
                        let layout = SystemLayout::new(
                            self.system.framebuffer_width,
                            self.system.framebuffer_height,
                        );
                        let content = layout
                            .desktop_app_window_geometry(
                                editor.x,
                                editor.y,
                                editor.width,
                                editor.height,
                                editor.maximized,
                            )
                            .content;
                        let point = crate::ui::geometry::Point {
                            x: self.pointer_x * self.system.framebuffer_width as i32 / 1000,
                            y: self.pointer_y * self.system.framebuffer_height as i32 / 1000,
                        };
                        if editor.visible && content.contains(point) {
                            if self.spatial.state.items[index].is_some_and(|i| i.object != [0; 16])
                            {
                                self.spatial.pending_drop = DropRequest::new(
                                    &self.spatial.state,
                                    index,
                                    DropTarget::Editor,
                                );
                                self.spatial_present();
                            } else {
                                self.spatial_action(3);
                            }
                            return;
                        }
                    }
                    if moved
                        && self.pointer_y < 570
                        && self.mode == ConsoleMode::Desktop
                        && self.desktop_app == DesktopAppKind::None
                        && self.home_window_visible
                    {
                        let layout = SystemLayout::new(
                            self.system.framebuffer_width,
                            self.system.framebuffer_height,
                        );
                        let (x, y, w, h) = layout.home_window_geometry_sized(
                            self.home_window_x,
                            self.home_window_y,
                            self.home_window_width,
                            self.home_window_height,
                            self.home_window_maximized,
                        );
                        let px = self.pointer_x * self.system.framebuffer_width as i32 / 1000;
                        let py = self.pointer_y * self.system.framebuffer_height as i32 / 1000;
                        if px >= x as i32
                            && px < (x + w) as i32
                            && py >= (y + 100 * layout.scale()) as i32
                            && py < (y + h) as i32
                        {
                            if let Some(path) = crate::runtime::with_runtime(|r| {
                                r.file_navigator.map(|n| n.active_namespace_ref)
                            })
                            .flatten()
                            {
                                let mut target = Label::empty();
                                if target.set(path.as_bytes()) {
                                    self.spatial.pending_drop = DropRequest::new(
                                        &self.spatial.state,
                                        index,
                                        DropTarget::Folder(target),
                                    );
                                }
                            }
                        }
                    }
                    self.spatial_present();
                } else if moved && self.pointer_pressed {
                    let next = (self.pointer_x.clamp(45, 745), self.pointer_y.clamp(80, 760));
                    let previous = self.spatial.ghost.unwrap_or(next);
                    self.spatial.ghost = Some(next);
                    let left = previous.0.min(next.0).saturating_sub(8) as usize;
                    let top = previous.1.min(next.1).saturating_sub(8) as usize;
                    self.spatial.damage = Some((
                        left,
                        top,
                        (previous.0 - next.0).unsigned_abs() as usize + 206,
                        (previous.1 - next.1).unsigned_abs() as usize + 86,
                    ));
                    self.spatial_present();
                    self.spatial.damage = None;
                }
                crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
                return;
            }
            if released {
                self.spatial.drag = None;
                if self.spatial.tab==2 && !moved && self.spatial.state==old {
                    if self.spatial.galaxy_planet==Some(index) || old.items[index].is_some_and(|i|i.parent.is_some()) {
                        self.spatial_action(3);
                    } else {
                        self.galaxy_enter(index);
                    }
                    self.spatial_present();
                    return;
                }
                // Coalesced input may omit every intermediate held-motion frame.
                // The release coordinate still owns the final placement.
                if moved {
                    let original = old.items[index].unwrap();
                    let (a, b, _, _) = if self.spatial.tab == 2 {
                        self.galaxy_camera().body(&old,index).map(|b|((b.x-70).max(0) as usize,(b.y-35).max(0) as usize,140,90)).unwrap_or_else(||crate::ui::spatial::item_card(index,&original))
                    } else {
                        crate::ui::spatial::item_card(index, &original)
                    };
                    let next = crate::ui::spatial::drag_position(
                        (a, b),
                        (x, y),
                        (self.pointer_x, self.pointer_y),
                    );
                    if let Some(item) = self.spatial.state.items[index].as_mut() {
                        (item.x, item.y) = next;
                    }
                }
                if self.spatial.state != old {
                    if self.spatial.tab == 2 {
                        if let Some(group) =
                            crate::ui::spatial::collection_hit(self.pointer_x, self.pointer_y)
                        {
                            self.spatial.state = old;
                            self.spatial.pending_drop =
                                DropRequest::new(&old, index, DropTarget::Collection(group));
                            self.spatial_present();
                            return;
                        }
                    }
                    self.spatial_commit(old);
                    self.spatial_present();
                }
            } else if moved && self.pointer_pressed {
                let original = old.items[index].unwrap();
                let (a, b, _, _) = if self.spatial.tab == 2 {
                    self.galaxy_camera().body(&old,index).map(|b|((b.x-70).max(0) as usize,(b.y-35).max(0) as usize,140,90)).unwrap_or_else(||crate::ui::spatial::item_card(index,&original))
                } else {
                    crate::ui::spatial::item_card(index, &original)
                };
                let previous =
                    crate::ui::spatial::item_card(index, &self.spatial.state.items[index].unwrap());
                if let Some(item) = self.spatial.state.items[index].as_mut() {
                    (item.x, item.y) = crate::ui::spatial::drag_position(
                        (a, b),
                        (x, y),
                        (self.pointer_x, self.pointer_y),
                    );
                }
                let next =
                    crate::ui::spatial::item_card(index, &self.spatial.state.items[index].unwrap());
                let left = previous.0.min(next.0).saturating_sub(8);
                let top = previous.1.min(next.1).saturating_sub(8);
                self.spatial.damage = Some(
                    if self.spatial.tab == 2 || (self.spatial.tab == 4 && original.links != 0) {
                        (70, 220, 850, 530)
                    } else {
                        (
                            left,
                            top,
                            previous.0.max(next.0) + 198 - left,
                            previous.1.max(next.1) + 118 - top,
                        )
                    },
                );
                self.spatial_present();
                self.spatial.damage = None;
                return;
            }
        }
        if self.spatial.tab == 2 && !clicked && !released && self.spatial.editing == 0 {
            let hover = crate::ui::spatial::gravity_footer_hover(self.pointer_x,self.pointer_y);
            if hover != self.spatial.footer_hover {
                self.spatial.footer_hover = hover;
                crate::bootstrap::spatial_invalidate_transition();
                self.spatial.damage = Some((0,745,1000,150));
                self.spatial_present();
                self.spatial.damage = None;
                return;
            }
        }
        if !clicked {
            crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
            return;
        }
        let (x, y) = (
            self.pointer_x,
            self.pointer_y - (255 - self.spatial.motion.value(now()).clamp(0, 255)) * 35 / 255,
        );
        let shelf = self.spatial.tab == 3;
        let close_top = if shelf { 585 } else if self.spatial.tab >= 2 { 72 } else { 95 };
        if (897..941).contains(&x) && (close_top..close_top + 38).contains(&y) {
            self.spatial_input(ConsoleKey::Escape);
            return;
        }
        if self.spatial.editing != 0 {
            match crate::ui::spatial::editor_action(self.spatial.editing,self.spatial.tab,x,y) {
                Some(crate::ui::spatial::EditorAction::Cancel)=>self.spatial_input(ConsoleKey::Escape),
                Some(action)=>{
                    self.spatial_accept_text();
                    if self.spatial.editing==0 && action==crate::ui::spatial::EditorAction::SaveAndAdd {self.spatial_action(0);}
                    self.spatial_present();
                }
                None=>{},
            }
            return;
        }
        if self.spatial.tab == 2 && self.spatial.overflow_open {
            for i in 0..4 {
                if crate::ui::spatial::contains(crate::ui::spatial::gravity_overflow_action(i), x, y) {
                    self.spatial.overflow_open = false;
                    self.spatial_action(i + 2);
                    return;
                }
            }
            if crate::ui::spatial::contains(crate::ui::spatial::gravity_overflow_button(), x, y) {
                self.spatial.overflow_open = false;
                self.spatial_present();
                return;
            }
            self.spatial.overflow_open = false;
        }
        let tabs_top = if shelf { 635 } else { 72 };
        if self.spatial.tab==2 {
            if let Some(page)=self.spatial.collection_detail {
                for i in 0..4 {
                    if crate::ui::spatial::contains(crate::ui::spatial::collection_detail_action(i),x,y) {
                        let count=self.spatial.state.items.iter().flatten().filter(|item|item.collection==self.spatial.state.selected_ring).count();
                        match i {0=>self.spatial_action(0),1=>self.spatial.collection_detail=Some(page.saturating_sub(1)),2=>self.spatial.collection_detail=Some((page+1).min(count.saturating_sub(1)/4)),_=>self.spatial.collection_detail=None}
                        self.spatial_present();return;
                    }
                }
                for i in 0..4 {
                    if crate::ui::spatial::contains(crate::ui::spatial::collection_detail_row(i),x,y) {
                        if let Some(at)=self.spatial.state.items.iter().enumerate().filter(|(_,v)|v.is_some_and(|item|item.collection==self.spatial.state.selected_ring)).nth(page*4+i).map(|(at,_)|at) {
                            self.spatial.focus=at;self.spatial_action(3);
                        }
                        self.spatial_present();return;
                    }
                }
                if crate::ui::spatial::contains((180,215,660,350),x,y) {return;}
            }
        }
        if self.spatial.tab == 2 {
            if crate::ui::spatial::contains(crate::ui::spatial::gravity_reset_button(),x,y) {
                if !self.spatial.galaxy_overview {
                    if self.spatial.galaxy_planet.take().is_some() {
                        self.spatial.galaxy_approach = Motion::settled(255);
                    }
                    self.galaxy_back();
                    self.spatial_present();
                }
                return;
            }
            for inward in [false,true] {
                if crate::ui::spatial::contains(crate::ui::spatial::gravity_zoom_button(inward),x,y) {
                    self.spatial_scroll(if inward {1} else {-1});
                    return;
                }
            }
            if let Some(group) = crate::ui::spatial::collection_hit(x, y) {
                self.spatial_choose_collection(group);
                self.spatial_present();
                return;
            }
        }
        if !self.spatial.switcher && self.spatial.tab >= 2 && (tabs_top..tabs_top + 45).contains(&y) {
            for i in 0..3 {
                if crate::ui::spatial::contains(crate::ui::spatial::spatial_tab(i,shelf),x,y) {
                    self.spatial.tab = i as usize + 2;
                    self.spatial.focus = 0;
                    self.spatial.link = None;
                    self.spatial_reveal();
                }
            }
        }
        if self.spatial.tab==2 && self.spatial.galaxy_overview {
            let camera=self.galaxy_camera();
            for group in 0..4 {
                if let Some(body)=camera.sun(&self.spatial.state,group) {
                    let half=body.diameter/2;
                    let hx=half*self.system.framebuffer_height as i32/self.system.framebuffer_width.max(1) as i32;
                    if (x-body.x).abs()<=hx.max(12) && (y-body.y).abs()<=half+5 {
                        self.spatial_choose_collection(group as u8);self.spatial_present();return;
                    }
                }
            }
        }
        let hit = if self.spatial.tab == 0 && !self.spatial.switcher {
            None
        } else if self.spatial.tab == 3 {
            (0..16).find(|i| {
                self.spatial.state.items[*i].is_some()
                    && crate::ui::spatial::shelf_card(*i, self.spatial.focus)
                        .map(|r| crate::ui::spatial::contains(r, x, y))
                        .unwrap_or(false)
            })
        } else if self.spatial.tab == 2 {
            let camera=self.galaxy_camera();
            let (order,count)=camera.order(&self.spatial.state);
            order[..count].iter().rev().copied().find(|&i| {
                let body=camera.body(&self.spatial.state,i).unwrap();
                let half=(body.diameter/2+8)*self.system.framebuffer_height as i32/self.system.framebuffer_width.max(1) as i32;
                (x-body.x).abs()<=half.max(16) && (y-body.y).abs()<=body.diameter/2+8
            })
        } else if self.spatial.tab >= 2 {
            crate::ui::spatial::hit_item(&self.spatial.state, x, y)
        } else if self.spatial.tab == 1 {
            (0..4).find(|i| crate::ui::spatial::contains(crate::ui::spatial::world_card(*i), x, y))
        } else {
            self.spatial_overview_frame(self.spatial.focus).hit(x, y)
        };
        if let Some(i) = hit {
            if self.spatial.tab == 1 {
                self.spatial.focus = i;
                self.spatial_action(0);
                return;
            }
            if self.spatial.tab == 0
                && crate::ui::spatial::overview_activates(
                    i,
                    self.spatial.focus,
                    self.spatial.carousel.active(now()) || self.spatial.motion.active(now()),
                )
            {
                self.spatial_action(0);
                return;
            }
            let previous_focus = self.spatial.focus;
            self.spatial.focus = i;
            if self.spatial.tab == 0 && i != previous_focus {
                self.spatial_start_carousel(previous_focus);
            }
            if self.spatial.tab >= 2 {
                self.spatial.drag = Some((i, x, y, self.spatial.state));
            }
        }
        if self.spatial.tab == 2 {
            for i in 0..2 {
                if crate::ui::spatial::contains(crate::ui::spatial::gravity_primary_action(i), x, y) {
                    self.spatial_action(i);
                    return;
                }
            }
            if crate::ui::spatial::contains(crate::ui::spatial::gravity_overflow_button(), x, y) {
                self.spatial.overflow_open = true;
                self.spatial_present();
                return;
            }
        } else if (805..853).contains(&y) {
            let (count, pitch, width) = if self.spatial.tab == 2 {
                (6, 140, 130)
            } else {
                (4, 210, 190)
            };
            for i in 0..count {
                if (80 + i * pitch..80 + i * pitch + width).contains(&x) {
                    self.spatial_action(i as usize);
                    break;
                }
            }
        }
        if self.spatial.open {
            self.spatial_present();
        }
    }
    // ------------------------=
    // FUNC: spatial_overview_frame
    // DESC: Shares the current carousel geometry between pointer targeting and interruption-safe retargeting.
    // ------------------=
    fn spatial_overview_frame(&self, focus: usize) -> crate::ui::spatial::OverviewFrame {
        crate::ui::spatial::OverviewFrame::new(
            self.spatial.carousel_from,
            focus,
            self.spatial.zoom.value(now()).clamp(0, 255) as u8,
            self.spatial.preview_count,
            self.spatial.carousel.value(now()).clamp(0, 255) as u8,
        )
    }
    // ------------------------=
    // FUNC: spatial_start_carousel
    // DESC: Retargets from visible card positions and starts the clock after one-time sprite preparation.
    // ------------------=
    fn spatial_start_carousel(&mut self, previous_focus: usize) {
        let from = self.spatial_overview_frame(previous_focus).phase;
        let reduced =
            self.spatial.state.reduced_motion || crate::ui::performance::monotonic_ns().is_none();
        self.spatial.carousel_from = if reduced { None } else { Some(from) };
        self.spatial.carousel = Motion::settled(0);
        self.spatial.carousel.retarget(255, now(), 320, reduced);
        self.spatial.last_carousel = -1;
        crate::bootstrap::spatial_invalidate_transition();
        if !reduced {
            self.spatial_present();
            self.spatial.carousel = Motion::settled(0);
            self.spatial.carousel.retarget(255, now(), 320, false);
        }
    }
    // ------------------------=
    // FUNC: spatial_reveal
    // DESC: Starts one bounded scene reveal, clears stale notices, and honors reduced motion.
    // ------------------=
    fn spatial_reveal(&mut self) {
        self.spatial.carousel_from = None;
        self.spatial.carousel = Motion::settled(255);
        if self.spatial.tab >= 2 && self.spatial.state.items[self.spatial.focus].is_none() {
            self.spatial.focus = crate::ui::spatial::next_reference(&self.spatial.state, 15, false);
        }
        self.spatial.notice = [
            b"Choose a window. Inspect its live surface, then return to work.".as_slice(),
            b"Your environments. Save this scene, or travel to another.",
            b"Select a star. Enter explores its planets. Escape returns to the galaxy.",
            b"Lift a clipping into your work. T adds text; Enter inserts it in the editor.",
            b"Connect your work. Select a node, press L, then select its partner.",
        ][self.spatial.tab];
        self.spatial.motion = Motion::settled(0);
        self.spatial.motion.retarget(
            255,
            now(),
            240,
            self.spatial.state.reduced_motion || crate::ui::performance::monotonic_ns().is_none(),
        );
        self.spatial.last_progress = -1;
    }
    // ------------------------=
    // FUNC: spatial_collect
    // DESC: Captures a real navigator selection as a reference; never moves or modifies the source.
    // ------------------=
    fn spatial_collect(&mut self) {
        if self.desktop_app == DesktopAppKind::TextEditor {
            if let Some((start, end)) = self.editor_document.selection() {
                let text = &self.editor_document.bytes()[start..end];
                let mut item = Item {
                    object: [0; 16],
                    path: Label::empty(),
                    name: Label::empty(),
                    text: Label::empty(),
                    collection: self.spatial.state.active_world,
                    x: 0,
                    y: 0,
                    links: 0,
                    parent: None,
                    expanded: false,
                };
                if !item.text.set(text) || !item.name.set(&text[..text.len().min(32)]) {
                    self.spatial.notice =
                        b"Select up to 192 printable characters for a text clipping.";
                    return;
                }
                let old = self.spatial.state;
                match self.spatial.state.gather(self.current_user.0, item) {
                    Ok(i) => {
                        self.spatial.focus = i;
                        self.spatial_commit(old);
                    }
                    Err(_) => self.spatial.notice = b"Shelf is full.",
                }
                return;
            }
        }
        let navigator = crate::runtime::with_runtime(|r| r.file_navigator).flatten();
        let Some(n) = navigator else {
            self.spatial.notice = b"Select a file in File Navigator first.";
            return;
        };
        let Some(entry) =
            navigator_child_nth(n.active_namespace_ref.as_bytes(), n.selected_index as usize)
        else {
            self.spatial.notice = b"Select a file or folder, not . or .. .";
            return;
        };
        let path = &entry.path[..entry.path_len as usize];
        let name = path.rsplit(|b| *b == b'/').next().unwrap_or(path);
        let mut item = Item {
            object: entry.object.id.0,
            path: Label::empty(),
            name: Label::empty(),
            text: Label::empty(),
            collection: self.spatial.state.active_world,
            x: 0,
            y: 0,
            links: 0,
            parent: None,
            expanded: false,
        };
        if !item.path.set(path) || !item.name.set(name) {
            self.spatial.notice = b"This reference exceeds the supported name or path length.";
            return;
        }
        let old = self.spatial.state;
        match self.spatial.state.gather(self.current_user.0, item) {
            Ok(i) => {
                self.spatial.focus = i;
                self.spatial_commit(old);
            }
            Err(_) => self.spatial.notice = b"Shelf is full. Remove a reference to make room.",
        }
    }
    // ------------------------=
    // FUNC: spatial_accept_text
    // DESC: Commits a renamed environment or text clipping without touching source documents.
    // ------------------=
    fn spatial_accept_text(&mut self) {
        let old = self.spatial.state;
        let old_focus=self.spatial.focus;
        let s = &mut self.spatial;
        if s.editing == 6 {
            let _ = s.state.remove(self.current_user.0, s.focus);
            if self.spatial_commit(old) {self.spatial.editing=0;self.spatial.length=0; if self.spatial.galaxy_planet.is_some_and(|i|self.spatial.state.items[i].is_none()){self.spatial.galaxy_planet=None;} }
            return;
        }
        if s.length == 0 {
            s.notice = b"Enter a name or text before saving.";
            return;
        }
        if s.editing == 1 {
            if !s.state.worlds[s.focus].name.set(&s.text[..s.length]) {
                s.notice = b"World names may contain up to 24 characters.";
                return;
            }
        } else if s.editing == 4 {
            if let Some(item) = s.state.items[s.focus].as_mut() {
                item.text.set(&s.text[..s.length]);
                item.name.set(&s.text[..s.length.min(32)]);
            }
        } else if s.editing == 3 {
            match s
                .state
                .add_category(self.current_user.0, &s.text[..s.length])
            {
                Ok(_) => {s.galaxy_overview=false;s.galaxy_planet=None;s.galaxy_approach=Motion::settled(255);}
                Err(_) => {
                    s.notice = b"Use a unique system name (24 characters). Maximum four rings.";
                    return;
                }
            }
        } else {
            if s.tab == 2
                && s.state.categories[s.state.selected_ring as usize]
                    .get()
                    .is_empty()
            {
                s.state.categories[s.state.selected_ring as usize].set(b"Ideas");
            }
            let mut item = Item {
                object: [0; 16],
                path: Label::empty(),
                name: Label::empty(),
                text: Label::empty(),
                collection: if s.tab == 2 {
                    s.state.selected_ring
                } else {
                    s.state.active_world
                },
                x: 0,
                y: 0,
                links: 0,
                parent: if s.editing == 5 {
                    Some(s.focus as u8)
                } else {
                    None
                },
                expanded: false,
            };
            item.text.set(&s.text[..s.length]);
            item.name.set(&s.text[..s.length.min(32)]);
            match s.state.gather(self.current_user.0, item) {
                Ok(i) => {
                    if let Some(parent) = item.parent {
                        s.state.items[parent as usize].as_mut().unwrap().expanded = true;
                    }
                    s.focus = i;
                    if s.tab==2 {s.galaxy_overview=false;s.galaxy_planet=item.parent.map(usize::from);s.galaxy_approach=Motion::settled(255);}
                }
                Err(_) => {
                    s.notice = b"Shelf is full.";
                    return;
                }
            }
        }
        if self.spatial_commit(old) {
            if self.spatial.tab==2 && old.items[self.spatial.focus].is_none() && self.spatial.state.items[self.spatial.focus].is_some() {
                self.spatial.galaxy_birth_ms[self.spatial.focus]=now().max(1);
            }
            self.spatial.editing=0;self.spatial.text.fill(0);self.spatial.length=0;self.spatial.caret=0;
        } else { self.spatial.focus=old_focus; }
    }
    // ------------------------=
    // FUNC: spatial_action
    // DESC: Executes user-selected workspace actions through existing shell services.
    // ------------------=
    fn spatial_action(&mut self, action: usize) {
        if self.spatial.tab == 0
            && action != if self.spatial.switcher { 0 } else { 3 } { return; }
        if self.spatial.tab < 2 && action == 0 {
            self.spatial.carousel_from = None;
            self.spatial
                .selection
                .request(self.spatial.tab, self.spatial.focus);
            self.spatial.closing = true;
            self.spatial.notice = b"Switching workspace. Press any key to cancel.";
            self.spatial.motion.retarget(
                0,
                now(),
                280,
                self.spatial.state.reduced_motion
                    || crate::ui::performance::monotonic_ns().is_none(),
            );
            return;
        }
        self.spatial_execute_action(action);
    }
    // ------------------------=
    // FUNC: spatial_execute_action
    // DESC: Applies a selected action after its cancellable transition reaches the endpoint.
    // ------------------=
    fn spatial_execute_action(&mut self, action: usize) {
        let tab = self.spatial.tab;
        let index = self.spatial.focus;
        if tab < 2 && action == 3 {
            let old = self.spatial.state;
            self.spatial.state.reduced_motion = !old.reduced_motion;
            self.spatial_commit(old);
            return;
        }
        if tab == 0 && action == 0 {
            let Some(preview) = self.spatial.previews.get(index).copied() else {
                return;
            };
            self.spatial_close();
            self.mode = ConsoleMode::Desktop;
            match preview.app {
                0 => {
                    if let Some(navigator) = preview.navigator {
                        self.load_file_navigator_window(navigator);
                    } else if !self.home_window_visible {
                        self.open_file_navigator_window(b"/home/default");
                    } else {
                        self.focus_desktop_app(DesktopAppKind::None);
                    }
                }
                1 if preview.visible => self.focus_desktop_app(DesktopAppKind::CommandWindow),
                2 if preview.visible => self.focus_desktop_app(DesktopAppKind::TextEditor),
                3 if preview.visible => self.focus_desktop_app(DesktopAppKind::TaskManager),
                1 => self.open_command_window(),
                2 => self.open_text_editor(),
                3 => self.open_task_manager(),
                _ if preview.visible => {
                    self.store_active_app_window();
                    self.mode = ConsoleMode::Settings;
                }
                _ => self.open_settings(0),
            }
            self.redraw();
            return;
        }
        if tab == 1 {
            if action == 2 {
                self.spatial.editing = 1;
                self.spatial.length = 0;
                self.spatial.caret = 0;
                self.spatial.notice = b"World name (24 characters). Enter saves; Esc cancels.";
                return;
            }
            self.checkpoint_active_file_navigator();
            let old = self.spatial.state;
            let layout = self.capture_desktop_layout();
            let location =
                crate::runtime::with_runtime(|r| r.file_navigator.map(|n| n.active_namespace_ref))
                    .flatten();
            if action == 1 {
                self.spatial_capture_appearance(index);
                self.spatial.state.worlds[index].layout = Some(layout);
                self.spatial.state.worlds[index]
                    .editor
                    .set(&self.editor_document_path[..self.editor_document_path_length]);
                if let Some(location) = location {
                    self.spatial.state.worlds[index]
                        .location
                        .set(location.as_bytes());
                }
                self.spatial_commit(old);
            }
            if action == 0 {
                let active = self.spatial.state.active_world as usize;
                self.spatial_capture_appearance(active);
                self.spatial.state.world_enabled = true;
                self.spatial.state.worlds[active].layout = Some(layout);
                self.spatial.state.worlds[active]
                    .editor
                    .set(&self.editor_document_path[..self.editor_document_path_length]);
                if let Some(location) = location {
                    self.spatial.state.worlds[active]
                        .location
                        .set(location.as_bytes());
                }
                self.spatial.state.active_world = index as u8;
                if self.spatial_commit(old) {
                    if active != index {
                        let previous =
                            crate::runtime::with_runtime(|r| (r.file_navigators, r.file_navigator));
                        unsafe {
                            (*(&raw mut WORLD_NAVIGATORS))[active] = previous;
                            let snapshot = &mut (*(&raw mut WORLD_EDITORS))[active];
                            snapshot.document = self.editor_document;
                            snapshot.path = self.editor_document_path;
                            snapshot.path_length = self.editor_document_path_length;
                            snapshot.name = self.editor_document_name;
                            snapshot.name_length = self.editor_document_name_length;
                            snapshot.scroll = self.editor_scroll_row;
                            snapshot.valid = true;
                        }
                    }
                    let target = self.spatial.state.worlds[index].layout;
                    let location = self.spatial.state.worlds[index].location;
                    self.spatial_close();
                    self.mode = ConsoleMode::Desktop;
                    if active != index {
                        let destination = unsafe { (*(&raw const WORLD_NAVIGATORS))[index] };
                        crate::runtime::with_runtime(|r| {
                            let (windows, current) = destination.unwrap_or((
                                crate::runtime::object_navigation::FileNavigatorWorkspace::new(),
                                None,
                            ));
                            r.file_navigators = windows;
                            r.file_navigator = current;
                        });
                    }
                    let destination_layout = if let Some(layout) = target {
                        layout
                    } else {
                        let mut empty = layout;
                        empty.home.visible = false;
                        empty.editor.visible = false;
                        empty.command.visible = false;
                        empty.task_manager.visible = false;
                        empty.settings.visible = false;
                        empty.focused_surface = DesktopResumeSurface::Workspace;
                        empty
                    };
                    self.restore_desktop_layout(destination_layout);
                    if active != index {
                        let restored = unsafe {
                            let snapshot = &(*(&raw const WORLD_EDITORS))[index];
                            if snapshot.valid {
                                self.editor_document = snapshot.document;
                                self.editor_document_path = snapshot.path;
                                self.editor_document_path_length = snapshot.path_length;
                                self.editor_document_name = snapshot.name;
                                self.editor_document_name_length = snapshot.name_length;
                                self.editor_scroll_row = snapshot.scroll;
                                true
                            } else {
                                false
                            }
                        };
                        if !restored {
                            self.editor_document = TextDocument::new();
                            self.editor_document_path_length = 0;
                            self.editor_document_name_length = 0;
                            self.editor_scroll_row = 0;
                            let path = self.spatial.state.worlds[index].editor;
                            if !path.get().is_empty() {
                                self.open_text_editor_path(path.get());
                            }
                        }
                    }
                    if !location.get().is_empty() {
                        let _ = crate::runtime::with_runtime(|r| {
                            if r.file_navigator.is_none() {
                                r.file_navigator =
                                    crate::runtime::object_navigation::FileNavigatorState::new(
                                        location.get(),
                                    )
                                    .ok();
                            }
                            r.file_navigator
                                .as_mut()
                                .map(|n| n.navigate(location.get()))
                        });
                        self.checkpoint_active_file_navigator();
                    }
                    // Loading a saved document may focus Editor; the world's
                    // saved foreground surface remains authoritative.
                    self.restore_desktop_layout(destination_layout);
                    self.spatial_apply_world_appearance();
                    self.redraw();
                }
            }
            return;
        }
        if tab < 2 {
            return;
        }
        if tab == 2 && action <= 1 {
            self.spatial.editing = if action == 0 { 2 } else { 3 };
            self.spatial.length = 0;
            self.spatial.caret = 0;
            self.spatial.notice = if action == 0 {
                b"Write an idea (192 characters). Enter adds a planet to this system."
            } else {
                b"Name a new solar system (24 characters). Enter creates its sun."
            };
            return;
        }
        if action == 0 {
            self.spatial_collect();
            return;
        }
        if (tab == 2 || tab == 3) && action == 1 {
            self.spatial.editing = 2;
            self.spatial.length = 0;
            self.spatial.caret = 0;
            self.spatial.notice = b"Text clipping (192 characters). Enter saves; Esc cancels.";
            return;
        }
        let Some(item) = self.spatial.state.items[index] else {
            self.spatial.notice = b"Select a collected reference first.";
            return;
        };
        if tab == 2
            && (item.collection != self.spatial.state.selected_ring
                || self.galaxy_camera().body(&self.spatial.state,index).is_none())
        {
            self.spatial.notice = b"Select an idea on this ring first.";
            return;
        }
        if tab == 2 && action == 3 && item.object == [0; 16] {
            self.spatial.editing = 4;
            self.spatial.length = item.text.get().len();
            self.spatial.text[..self.spatial.length].copy_from_slice(item.text.get());
            self.spatial.caret = self.spatial.length;
            self.spatial.notice = b"Edit idea. Enter saves; Escape leaves it unchanged.";
            return;
        }
        if tab == 2 && action == 4 {
            if item.parent.is_some() {self.spatial.notice=b"Choose a planet to add a moon.";return;}
            self.spatial.editing = 5;
            self.spatial.length = 0;
            self.spatial.caret = 0;
            self.spatial.notice =
                b"New moon. Enter saves this sub-idea under its planet.";
            return;
        }
        if tab == 2 && action == 5 {
            let old = self.spatial.state;
            let entering = self.spatial.galaxy_planet != Some(index);
            self.spatial.state.items[index].as_mut().unwrap().expanded = entering;
            if self.spatial_commit(old) {
                if entering { self.galaxy_enter(index); } else { self.galaxy_back(); }
            }
            return;
        }
        if tab == 2 && action == 2 {
            self.spatial.editing = 6;
            let message = b"Remove this idea AND all sub-ideas? ENTER confirms; ESC cancels.";
            self.spatial.text[..message.len()].copy_from_slice(message);
            self.spatial.length = message.len();
            self.spatial.caret = 0;
            self.spatial.notice = b"Removal affects Gravity Wall only, never source files.";
            return;
        }
        let old = self.spatial.state;
        match action {
            1 if tab == 4 => {
                if let Some(source) = self.spatial.link.take() {
                    if self
                        .spatial
                        .state
                        .connect(self.current_user.0, source, index)
                        .is_ok()
                    {
                        self.spatial_commit(old);
                    } else {
                        self.spatial.notice = b"Select a different reference to connect.";
                    }
                } else {
                    self.spatial.link = Some(index);
                    self.spatial.notice = b"Select another reference, then Link / unlink.";
                }
            }
            2 => {
                let _ = self.spatial.state.remove(self.current_user.0, index);
                self.spatial.link = None;
                self.spatial_commit(old);
            }
            3 if tab == 3 => {
                if item.text.get().is_empty() {
                    self.spatial.pending_drop =
                        DropRequest::new(&self.spatial.state, index, DropTarget::Editor);
                    return;
                }
                if !self.editor_document.replace_selection(item.text.get()) {
                    self.spatial.notice =
                        b"The editor has no space for this clipping. Nothing was replaced.";
                    return;
                }
                self.spatial_close();
                self.open_text_editor();
                self.redraw();
            }
            3 => {
                if item.object == [0; 16] {
                    self.spatial.notice = b"Text clippings can be inserted from Matter Shelf.";
                    return;
                }
                if crate::storage::namespace_resolve(item.path.get())
                    .ok()
                    .map(|id| id.0)
                    != Some(item.object)
                {
                    self.spatial.notice =
                        b"Source moved or unavailable. Recollect it from File Navigator.";
                    return;
                }
                let metadata = crate::storage::object_inspect_path(item.path.get());
                if let Ok((m, _)) = metadata {
                    self.spatial_close();
                    if m.kind == crate::storage::object::ObjectType::NamespaceNode {
                        self.open_file_navigator_window(item.path.get());
                    } else {
                        self.open_text_editor_path(item.path.get());
                    }
                    self.redraw();
                } else {
                    self.spatial.notice =
                        b"Source unavailable; the reference grants no additional access.";
                }
            }
            _ => {}
        }
    }
    // ------------------------=
    // FUNC: gravity_request
    // DESC: Resolves unique ideas in the authenticated workspace and reuses the native edit, confirmation and persistence paths.
    // ------------------=
    pub(super) fn gravity_request(&mut self,request:crate::runtime::ai::control::gravity_command::Request)->bool {
        use crate::runtime::ai::control::gravity_command::Operation::*;
        if self.current_session.is_zero(){return false;}
        if !self.spatial.open {self.spatial_open();}
        if !self.spatial.open || self.spatial.owner!=self.current_user.0 || !self.spatial.writable || self.spatial.pending_drop.is_some(){return false;}
        if request.op==Confirm {
            if self.spatial.tab!=2 || self.spatial.editing!=6{return false;}
            self.spatial_input(ConsoleKey::Enter);
            return self.spatial.editing==0;
        }
        if self.spatial.editing!=0 || self.spatial.drag.is_some(){return false;}
        self.spatial.switcher=false;
        self.spatial.tab=2;
        self.spatial.collection_detail=None;
        self.spatial.overflow_open=false;
        let (name,value)=request.arguments();
        if request.op==Galaxy {
            self.spatial.galaxy_planet=None; self.galaxy_back();
        } else if request.op==CreateSystem {
            let previous=self.spatial.state;
            let Ok(group)=self.spatial.state.add_category(self.current_user.0,name) else {return false;};
            if !self.spatial_commit(previous){return false;}
            self.spatial_choose_collection(group as u8);
        } else if request.op==Planet || request.op==ExploreSystem || (request.op==Explore && self.spatial.state.categories.iter().any(|c|c.get().eq_ignore_ascii_case(name))) {
            let Some(group)=self.spatial.state.categories.iter().position(|c|!c.get().is_empty() && c.get().eq_ignore_ascii_case(name)) else{return false;};
            self.spatial_choose_collection(group as u8);
            if request.op==Planet {
                self.spatial_action(0);
                if self.spatial.editing!=2{return false;}
                self.spatial.text[..value.len()].copy_from_slice(value);
                self.spatial.length=value.len();self.spatial.caret=value.len();self.spatial_accept_text();
            }
        } else {
            if request.op!=Add {
                let mut matches=self.spatial.state.items.iter().enumerate().filter_map(|(i,item)| {
                    item.filter(|v|v.name.get().eq_ignore_ascii_case(name)||v.text.get().eq_ignore_ascii_case(name)).map(|v|(i,v))
                });
                let Some((index,item))=matches.next() else{return false;};
                if matches.next().is_some(){return false;}
                self.spatial.focus=index;
                self.spatial.state.selected_ring=item.collection;
                self.spatial.galaxy_planet=item.parent.map(usize::from);
                self.spatial.galaxy_overview=false;
                if request.op==Explore && !self.galaxy_enter(index){return false;}
            }
            if request.op!=Explore {
                self.spatial_action(match request.op {Add=>0,Satellite=>4,Update=>3,Remove=>2,_=>return false});
                if self.spatial.editing==0{return false;}
                if request.op!=Remove {
                    let content=if request.op==Add{name}else{value};
                    self.spatial.text[..content.len()].copy_from_slice(content);
                    self.spatial.length=content.len();self.spatial.caret=content.len();
                    self.spatial_accept_text();
                }
            }
        }
        crate::bootstrap::spatial_invalidate_transition();
        self.spatial_present();
        self.spatial.editing==0 || (request.op==Remove && self.spatial.editing==6)
    }
    // ------------------------=
    // FUNC: galaxy_camera
    // DESC: Uses the last displayed orbit phase for both geometry and picking.
    // ------------------=
    fn galaxy_camera(&self)->crate::ui::spatial::galaxy::Camera {
        crate::ui::spatial::galaxy::Camera {planet:self.spatial.galaxy_planet,overview:self.spatial.galaxy_overview,
            aspect:(self.system.framebuffer_height as i32*1000/self.system.framebuffer_width.max(1) as i32).min(2000),
            formation:self.spatial.galaxy_birth_ms.map(|born| if born==0 || self.spatial.state.reduced_motion {255} else {(now().saturating_sub(born).min(720)*255/720) as u8}),origin:self.spatial.galaxy_origin,
            phase:if self.spatial.state.reduced_motion {0} else {(self.spatial.last_orb_phase%8192) as i32},
            approach:self.spatial.galaxy_approach.value(now()).clamp(0,255)}
    }
    // ------------------------=
    // FUNC: galaxy_enter
    // DESC: Reveals satellites without modifying saved ideas or their category.
    // ------------------=
    fn galaxy_enter(&mut self,index:usize)->bool {
        let Some(item)=self.spatial.state.items.get(index).copied().flatten() else{return false;};
        if item.parent.is_some() {return false;}
        if self.spatial.galaxy_planet!=Some(index) {
            self.spatial.galaxy_origin=self.galaxy_camera().body(&self.spatial.state,index).map_or((500,480),|b|(b.x,b.y));
            self.spatial.galaxy_planet=Some(index);
            self.spatial.galaxy_overview=false;
            self.spatial.focus=index;
            self.spatial.state.selected_ring=item.collection;
            self.spatial.galaxy_approach=Motion::settled(0);
            self.spatial.galaxy_approach.retarget(255,now(),1040,self.spatial.state.reduced_motion);
        }
        crate::bootstrap::spatial_invalidate_transition();
        true
    }
    // ------------------------=
    // FUNC: galaxy_back
    // DESC: Ascends one level and retains the departing body's selection.
    // ------------------=
    fn galaxy_back(&mut self) {
        if let Some(i)=self.spatial.galaxy_planet.take() {
            self.spatial.focus=i;
            self.spatial.galaxy_planet=self.spatial.state.items[i].and_then(|v|v.parent).map(usize::from);
        } else if !self.spatial.galaxy_overview {
            let start=255-self.spatial.galaxy_approach.value(now());
            self.spatial.galaxy_overview=true;
            self.spatial.galaxy_approach=Motion::settled(start);
            self.spatial.galaxy_approach.retarget(255,now(),1040,self.spatial.state.reduced_motion);
        }
        crate::bootstrap::spatial_invalidate_transition();
    }
    // ------------------------=
    // FUNC: spatial_scroll
    // DESC: Keeps wheel input inside the modal surface instead of scrolling hidden applications.
    // ------------------=
    pub(super) fn spatial_scroll(&mut self, vertical: i8) -> bool {
        if vertical == 0 {
            return false;
        }
        if self.spatial.tab == 2 {
            if vertical>0 {
                let camera=self.galaxy_camera();
                if let Some(i)=camera.zoom_target(&self.spatial.state,self.spatial.focus) {
                    if camera.overview {self.spatial_choose_collection(i as u8);} else {self.galaxy_enter(i);}
                }
            } else {self.galaxy_back();}
            crate::bootstrap::spatial_invalidate_transition();
            self.spatial_present();
            return true;
        }
        if self.spatial.tab == 0 {
            self.spatial.zoom_target =
                (self.spatial.zoom_target + i32::from(vertical) * 48).clamp(0, 255);
            self.spatial.zoom.retarget(
                self.spatial.zoom_target,
                now(),
                240,
                self.spatial.state.reduced_motion
                    || crate::ui::performance::monotonic_ns().is_none(),
            );
            self.spatial_present();
            return true;
        }
        self.spatial_input(if vertical > 0 {
            ConsoleKey::Up
        } else {
            ConsoleKey::Down
        });
        true
    }
}
