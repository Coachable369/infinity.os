//! Routes shelf actions to existing native lifecycle operations, including dirty-document guards.
use super::*;
use crate::ui::app_launcher::minimized_shelf::{self as shelf, Action, Geometry};
use crate::ui::geometry::Point;
const _: () =
    assert!(shelf::NAVIGATORS == crate::runtime::object_navigation::MAX_FILE_NAVIGATOR_INSTANCES);

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: shelf_app_id
    // DESC: Maps the active singleton window to its stable minimized identity.
    // ------------------=
    pub(super) fn shelf_app_id(&self) -> Option<usize> {
        match self.desktop_app {
            DesktopAppKind::CommandWindow => Some(shelf::COMMAND),
            DesktopAppKind::TextEditor => Some(shelf::EDITOR),
            DesktopAppKind::TaskManager => Some(shelf::TASKS),
            DesktopAppKind::Browser => Some(shelf::BROWSER),
            _ => None,
        }
    }
    // ------------------------=
    // FUNC: publish_minimized_shelf
    // DESC: Publishes hidden navigator identities and removes visible singleton windows from the shelf.
    // ------------------=
    pub(super) fn publish_minimized_shelf(&self) {
        let mut state = shelf::current();
        let _ = crate::runtime::with_runtime(|runtime| {
            state.sync_native(core::array::from_fn(|slot|runtime.ui.windows.ordered_window(slot)
                .filter(|w|w.state==crate::ui::window::WindowState::Minimized).map(|w|w.id)));
            for slot in 0..state.native.len() {
                state.native_icons[slot] = 49;
                #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
                if let Some(id) = state.native[slot] {
                    for index in 0..runtime.ui.windows.count() {
                        if let Some(window) = runtime.ui.windows.ordered_window(index).filter(|w| w.id == id) {
                            state.native_icons[slot] = python_commands::gui_icon(window.owner).unwrap_or(49);
                        }
                    }
                }
            }
            for id in 0..shelf::NAVIGATORS {
                state.set(
                    id,
                    runtime
                        .file_navigators
                        .window(id)
                        .map(|w| !w.visible)
                        .unwrap_or(false),
                );
            }
        });
        let (e, c, t) = self.desktop_app_windows();
        for (id, visible) in [
            (shelf::EDITOR, e.visible),
            (shelf::COMMAND, c.visible),
            (shelf::TASKS, t.visible),
            (shelf::SETTINGS, self.settings_open),
            (shelf::BROWSER, self.browser_window_state().visible),
        ] {
            if visible {
                state.set(id, false);
            }
        }
        if !matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings) {
            state.menu = None;
            state.row = None;
            state.hover = None;
        }
        let geometry = Geometry::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
            state,
        );
        state.offset = state
            .offset
            .min(state.count().saturating_sub(geometry.capacity));
        shelf::publish(state);
    }
    // ------------------------=
    // FUNC: shelf_available
    // DESC: Keeps modal documents, spatial overlays, and ongoing drag capture above the shelf.
    // ------------------=
    fn shelf_available(&self) -> bool {
        shelf::current().visible()
            && matches!(self.mode, ConsoleMode::Desktop | ConsoleMode::Settings)
            && self.editor_dialog == EditorDialog::None
            && !self.spatial.open
            && !self.home_window_dragging
            && self.home_window_resizing.is_none()
            && !self.app_window_dragging
            && self.app_window_resizing.is_none()
            && !self.settings_window_dragging
            && self.settings_window_resizing.is_none()
    }
    // ------------------------=
    // FUNC: minimized_shelf_pointer
    // DESC: Consumes shelf clicks without leaking them into covered windows; unchanged motion is cursor-only.
    // ------------------=
    pub(super) fn minimized_shelf_pointer(&mut self, clicked: bool, secondary: bool) -> bool {
        if !self.shelf_available() {
            return false;
        }
        let old = shelf::current();
        let mut state = old;
        let g = Geometry::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
            state,
        );
        let point = Point {
            x: (self.pointer_x as i64 * self.system.framebuffer_width as i64 / 1000) as i32,
            y: (self.pointer_y as i64 * self.system.framebuffer_height as i64 / 1000) as i32,
        };
        let mut consumed = g.rail.contains(point);
        state.expanded = consumed || state.menu.is_some();
        if state.drag.is_some() {
            let rail_width =
                g.rail.width as i32 * 1000 / self.system.framebuffer_width.max(1) as i32;
            state.move_drag(
                self.pointer_x,
                self.pointer_y,
                self.pointer_pressed,
                rail_width,
            );
            shelf::publish(state);
            if state.drag.is_none() {
                let _ = self.checkpoint_desktop_layout();
            }
            if state != old {
                self.redraw();
            }
            return true;
        }
        if clicked
            && state.menu.is_none()
            && consumed
            && g.action_hit(point).is_none()
            && point.y < g.rail.y + (g.base / 2) as i32
        {
            let x = g.rail.x * 1000 / self.system.framebuffer_width.max(1) as i32;
            let y = g.rail.y * 1000 / self.system.framebuffer_height.max(1) as i32;
            state.drag = Some((x, y, self.pointer_x - x, self.pointer_y - y));
            state.hover = None;
            shelf::publish(state);
            self.redraw();
            return true;
        }
        if let Some(id) = state.menu {
            consumed = true;
            state.row = g.menu_row(point);
            if clicked {
                state.menu = None;
                shelf::publish(state);
                if let Some(row) = state.row {
                    self.shelf_action(id, shelf::ACTIONS[row]);
                }
                self.redraw();
                return true;
            }
            if secondary {
                state.menu = None;
                state.row = None;
            }
        }
        if state.menu.is_none() {
            if let Some(action)=g.action_hit(point) {
                if let Some(id)=state.hover {
                    state.row=Some(action);
                    if clicked {state.selected_row=action;}
                    shelf::publish(state);
                    // Start the hover clock on pointer delivery, not a later decoration tick.
                    shelf::animate(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,
                        self.spatial.state.reduced_motion);
                    if clicked {self.shelf_action(id,shelf::ACTIONS[action]);}
                    if clicked || state!=old {self.redraw();}
                    return true;
                }
            }
        }
        if state.menu.is_none() {state.row=None;}
        let icon_hit = g.hit(state, point);
        state.hover = if consumed && old.expanded && old.hover.is_some() {old.hover} else {icon_hit};
        if let Some(id) = state.hover {
            if secondary {
                state.menu = Some(id);
                state.row = Some(0);
            } else if clicked && icon_hit == Some(id) {
                shelf::publish(state);
                self.shelf_action(id, Action::Restore);
                self.redraw();
                return true;
            }
        } else if clicked && consumed && state.count() > g.capacity {
            state.scroll(
                if point.y < g.rail.y + (g.base / 2) as i32 {
                    -1
                } else {
                    1
                },
                g.capacity,
            );
        }
        shelf::publish(state);
        if state != old {
            // Begin expansion, exit and gap transitions on this pointer event too.
            shelf::animate(crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000,
                self.spatial.state.reduced_motion);
            self.redraw();
        } else if consumed {
            crate::bootstrap::system_ui_cursor(self.pointer_x, self.pointer_y);
        }
        consumed
    }
    // ------------------------=
    // FUNC: minimized_shelf_scroll
    // DESC: Makes overflowing minimized windows reachable with the wheel and bounded repainting.
    // ------------------=
    pub(super) fn minimized_shelf_scroll(&mut self, vertical: i8) -> bool {
        if !self.shelf_available() || vertical == 0 {
            return false;
        }
        let mut state = shelf::current();
        let g = Geometry::new(
            self.system.framebuffer_width,
            self.system.framebuffer_height,
            state,
        );
        let point = Point {
            x: (self.pointer_x as i64 * self.system.framebuffer_width as i64 / 1000) as i32,
            y: (self.pointer_y as i64 * self.system.framebuffer_height as i64 / 1000) as i32,
        };
        if !g.rail.contains(point) {
            return false;
        }
        state.scroll(
            crate::ui::input_preferences::current()
                .wheel(vertical)
                .signum(),
            g.capacity,
        );
        shelf::publish(state);
        self.redraw();
        true
    }
    // ------------------------=
    // FUNC: minimized_shelf_key
    // DESC: Supports Escape, arrows, and Enter for an open native context menu.
    // ------------------=
    pub(super) fn minimized_shelf_key(&mut self, key: ConsoleKey) -> bool {
        if !self.shelf_available() {
            return false;
        }
        let mut state = shelf::current();
        let Some(id) = state.menu else {
            return false;
        };
        match key {
            ConsoleKey::Escape => {
                state.menu = None;
                state.row = None;
            }
            ConsoleKey::Up => state.row = Some((state.row.unwrap_or(0) + shelf::ACTIONS.len()-1) % shelf::ACTIONS.len()),
            ConsoleKey::Down => state.row = Some((state.row.unwrap_or(0) + 1) % shelf::ACTIONS.len()),
            ConsoleKey::Enter => {
                let action =
                    shelf::ACTIONS[state.row.unwrap_or(0)];
                state.menu = None;
                shelf::publish(state);
                self.shelf_action(id, action);
                self.redraw();
                return true;
            }
            _ => return true,
        }
        shelf::publish(state);
        self.redraw();
        true
    }
    // ------------------------=
    // FUNC: shelf_action
    // DESC: Restores the exact window before applying existing maximize or guarded close behavior.
    // ------------------=
    fn shelf_action(&mut self, id: usize, action: Action) {
        if shelf::current().mask & (1 << id) == 0 {
            return;
        }
        if matches!(action,Action::ForceKill|Action::Inspect) {
            let selected=crate::runtime::with_runtime(|runtime| {
                let handle=if id<shelf::NAVIGATORS {runtime.file_navigators.window(id).map(|w|crate::runtime::execution::ContextHandle(w.task_handle))}
                else if id>=shelf::NATIVE {shelf::current().native[id-shelf::NATIVE].and_then(|wid|runtime.ui.windows.inspect(wid)).and_then(|w|python_commands::gui_task_handle(w.owner))}
                else {None};
                let image=match id {shelf::COMMAND=>crate::runtime::task_manager::IMAGE_COMMAND_WINDOW,shelf::EDITOR=>crate::runtime::task_manager::IMAGE_TEXT_EDITOR,shelf::TASKS=>crate::runtime::task_manager::IMAGE_TASK_MANAGER,shelf::SETTINGS=>crate::runtime::task_manager::IMAGE_SETTINGS,shelf::BROWSER=>crate::runtime::task_manager::IMAGE_BROWSER,_=>0};
                (0..runtime.task_manager.task_count(&runtime.execution)).find(|index|runtime.task_manager.task_nth(&runtime.execution,*index).is_some_and(|task|handle.map(|h|h==task.handle).unwrap_or(image!=0&&image==task.image_identity)))
            }).flatten();
            if let Some(selected)=selected {
                self.task_manager_selected=selected;
                if action==Action::Inspect {self.open_task_manager();}
                else {self.task_manager_action(5);self.publish_minimized_shelf();}
            }
            return;
        }
        self.window_action(id, action);
    }

    // ------------------------=
    // FUNC: window_action
    // DESC: Applies the shared restore and guarded-close lifecycle to a caller-validated existing window.
    // ------------------=
    pub(super) fn window_action(&mut self, id: usize, action: Action) {
        if id>=shelf::NATIVE && id<shelf::COUNT {
            if let Some(window_id)=shelf::current().native[id-shelf::NATIVE] {
                let display=crate::ui::geometry::Rect{x:0,y:0,width:self.system.framebuffer_width as u32,height:self.system.framebuffer_height as u32};
                let work=crate::runtime::native_gui::client_work_area(display,SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale());
                crate::runtime::with_runtime(|runtime| {
                    if let Some(window)=runtime.ui.windows.inspect(window_id).copied() {
                        let state=if action==Action::Maximize {crate::ui::window::WindowState::Maximized}else{crate::ui::window::WindowState::Normal};
                        let _=runtime.ui.windows.set_state(window.owner,window_id,state,work,display);
                        if action==Action::Close {let _=runtime.ui.windows.request_close(window.owner,window_id);}
                        let now=crate::ui::performance::monotonic_ns().unwrap_or(0);
                        runtime.flush_window_events(now,window_id.0 as u64,window_id.0 as u64);
                    }
                });
                self.mode=ConsoleMode::Desktop;
                self.redraw();
            }
            return;
        }
        self.ai_chat_focus = 0;
        self.shell_menu = 0;
        self.store_active_app_window();
        if id < shelf::NAVIGATORS {
            self.checkpoint_active_file_navigator();
            let restored = crate::runtime::with_runtime(|r| r.file_navigators.restore(id))
                .flatten()
                .is_some();
            if !restored {
                return;
            }
            self.mode = ConsoleMode::Desktop;
            if !self.load_file_navigator_window(id) {
                return;
            }
            if action == Action::Close {
                let next = crate::runtime::with_runtime(|r| {
                    r.file_navigators.close_active();
                    r.file_navigators.active_index()
                })
                .flatten();
                if let Some(next) = next {
                    self.load_file_navigator_window(next);
                } else {
                    self.home_window_visible = false;
                }
            } else if action == Action::Maximize && !self.home_window_maximized {
                self.toggle_window_maximized(0);
            }
        } else if id == shelf::SETTINGS {
            self.mode = ConsoleMode::Settings;
            self.settings_open = true;
            self.system_focus = crate::ui::desktop_stack::current().settings_section;
            if action == Action::Maximize {
                self.settings_window.maximized = true;
            }
            if action == Action::Close {
                self.end_surface_task(crate::runtime::task_manager::IMAGE_SETTINGS);self.settings_open = false;
                self.enter_desktop();
            }
        } else {
            self.mode = ConsoleMode::Desktop;
            let app = match id {
                shelf::COMMAND => {
                    self.command_window.visible = true;
                    self.command_window_suspended = false;
                    DesktopAppKind::CommandWindow
                }
                shelf::EDITOR => {
                    self.editor_window.visible = true;
                    DesktopAppKind::TextEditor
                }
                shelf::BROWSER => {
                    self.browser_window.visible = true;
                    DesktopAppKind::Browser
                }
                _ => {
                    self.task_manager_window.visible = true;
                    DesktopAppKind::TaskManager
                }
            };
            self.focus_desktop_app(app);
            if action == Action::Maximize && !self.app_window_maximized {
                self.toggle_window_maximized(if app==DesktopAppKind::Browser {5}else{1});
            }
            if action == Action::Close {
                self.close_desktop_app();
            }
        }
        shelf::set(id, false);
        let mut state = shelf::current();
        state.menu = None;
        state.hover = None;
        state.row = None;
        shelf::publish(state);
        let _ = self.checkpoint_desktop_layout();
    }
}
