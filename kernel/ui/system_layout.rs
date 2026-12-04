//! Shared pixel-exact hit geometry for the installed InfinityOS experience.
//!
//! The framebuffer renderer and input runtime both use physical pixels. This
//! module converts normalized device coordinates once, then derives hit regions
//! from the same formulas used by the polished onboarding, authentication,
//! desktop, menu, and Settings surfaces.

use super::geometry::{Point, Rect};

// ------------------------=
// FUNC: scrollbar_thumb_contains
// DESC: Gives thin visual thumbs the same horizontal grab area as their tracks without stealing page clicks.
// ------------------=
pub fn scrollbar_thumb_contains(thumb: Rect, point: Point, scale: usize) -> bool {
    let padding = (5 * scale.max(1)) as i32;
    Rect {
        x: thumb.x.saturating_sub(padding),
        y: thumb.y,
        width: thumb.width.saturating_add((padding * 2) as u32),
        height: thumb.height,
    }
    .contains(point)
}
use super::installer_template::InstallerTemplateRole;

pub const SETTINGS_SECTION_ICON_SIZE: usize = 25;
pub const SETTINGS_NETWORK_SECTION: usize = 6;
pub const SETTINGS_NODE_SECTION: usize = 7;
pub const SETTINGS_DASHBOARD_CONTENT_HEIGHT: usize = 670;
pub const SETTINGS_NODE_CONTENT_HEIGHT: usize = 1110;
pub const SETTINGS_WORLD_SHIFT_HERO_HEIGHT: usize = 188;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnboardingTarget {
    Back,
    Primary,
    Input,
    Confirmation,
    NetworkChoice(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopTarget {
    InfinityMenu,
    TopMenu(usize),
    Status(usize),
    HomeTitle,
    HomeControl(usize),
    HomeResize(usize),
    HomeMenu(usize),
    HomeMenuItem(usize),
    HomeDialogAction(usize),
    HomeToolbar(usize),
    HomeLocation,
    HomeSidebar(usize),
    HomeItem(usize),
    HomeContent,
    Dock(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AiChatTarget {
    Status,
    Model,
    Timeline,
    Composer,
    Send,
    Minimize,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiChatGeometry {
    pub panel: Rect,
    pub header: Rect,
    pub status: Rect,
    pub model: Rect,
    pub timeline: Rect,
    pub composer: Rect,
    pub send: Rect,
    pub minimize: Rect,
    pub close: Rect,
}

impl AiChatGeometry {
    // ------------------------=
    // FUNC: transcript_viewport
    // DESC: Keeps scrolling content inside the authored field's border and inner glass gutter at every density.
    // ------------------=
    pub fn transcript_viewport(self, scale:usize)->Rect {
        let inset=(7*scale.max(1)) as u32;
        Rect{x:self.timeline.x+inset as i32,y:self.timeline.y+inset as i32,
            width:self.timeline.width.saturating_sub(inset*2),
            height:self.timeline.height.saturating_sub(inset*2)}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AiChatScrollGeometry {
    pub track: Rect,
    pub thumb: Rect,
    pub maximum_scroll: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppLauncherTarget {
    Search,
    App(usize),
    ScrollbarThumb,
    ScrollbarTrack,
    Close,
    DockToggle,
    Panel,
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopAppWindowTarget {
    Title,
    Resize(usize),
    Minimize,
    Maximize,
    Close,
    NewDocument,
    OpenDocument,
    SaveDocument,
    SaveAsDocument,
    DeleteDocument,
    Content,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorScrollTarget {
    Page(bool),
    Thumb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorDialogTarget {
    Search,
    Place(usize),
    Scroll(usize),
    NameField,
    LocationField,
    Parent,
    Previous,
    Next,
    Row(usize),
    Cancel,
    Accept,
    Discard,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopAppWindowGeometry {
    pub window: Rect,
    pub title: Rect,
    pub minimize: Rect,
    pub maximize: Rect,
    pub close: Rect,
    pub toolbar: Rect,
    pub content: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopToolbarGeometry {
    pub actions: [Rect; 5],
    pub status: Rect,
}

pub const UI_GUTTER: usize = 16;
pub const UI_CONTROL_GAP: usize = 12;
pub const UI_TOOLBAR_ACTION_HEIGHT: usize = 34;
pub const UI_COMPACT_ACTION_HEIGHT: usize = 40;
pub const UI_STANDARD_ACTION_HEIGHT: usize = 48;
pub const UI_HERO_ACTION_HEIGHT: usize = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorScrollGeometry {
    pub track: Rect,
    pub thumb: Rect,
    pub maximum_scroll: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesktopAppWindowState {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    pub visible: bool,
}

impl DesktopAppWindowState {
    // ------------------------=
    // FUNC: new
    // DESC: Creates one independently manipulable restored desktop application window.
    // ------------------=
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            maximized: false,
            visible: false,
        }
    }
}

// ------------------------=
// FUNC: default_browser_window
// DESC: Sizes the first browser window from the active framebuffer while preserving the design-kit landscape proportions and desktop margins.
// ------------------=
pub fn default_browser_window(width: usize, height: usize) -> DesktopAppWindowState {
    let target_width = (width.saturating_mul(4) / 5).clamp(760, 1600);
    let target_height = (height.saturating_mul(4) / 5).clamp(560, 960);
    let normalized_width = target_width.saturating_mul(1000) / width.max(1);
    let normalized_height = target_height.saturating_mul(1000) / height.max(1);
    DesktopAppWindowState::new(
        ((1000usize.saturating_sub(normalized_width)) / 2) as i32,
        ((1000usize.saturating_sub(normalized_height)) / 2) as i32,
        normalized_width.min(1000) as i32,
        normalized_height.min(1000) as i32,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppLauncherGeometry {
    pub panel: Rect,
    pub search: Rect,
    pub close: Rect,
    pub grid_left: usize,
    pub grid_top: usize,
    pub grid_cell_width: usize,
    pub grid_row_height: usize,
    pub grid_viewport: Rect,
    pub scrollbar_track: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppLauncherScrollGeometry {
    pub maximum_scroll: usize,
    pub thumb: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DesktopForegroundGeometry {
    pub widgets: Rect,
    pub dock: Rect,
}

pub(crate) const DESKTOP_FOREGROUND_WIDGETS: u8 = 1;
pub(crate) const DESKTOP_FOREGROUND_DOCK: u8 = 2;

// ------------------------=
// FUNC: window_transition_damage
// DESC: Returns padded and clipped old-plus-new bounds for bounded scene reconstruction during movement or resize.
// ------------------=
pub fn window_transition_damage(old: Rect, new: Rect, display: Rect, padding: u32) -> Rect {
    let union = old.union(new);
    Rect {
        x: union.x.saturating_sub(padding as i32),
        y: union.y.saturating_sub(padding as i32),
        width: union.width.saturating_add(padding.saturating_mul(2)),
        height: union.height.saturating_add(padding.saturating_mul(2)),
    }
    .intersection(display)
}

// ------------------------=
// FUNC: window_motion_damage_regions
// DESC: Returns separate padded old and new regions so distant window movement never repaints the space between them.
// ------------------=
pub fn window_motion_damage_regions(
    old: Rect,
    new: Rect,
    display: Rect,
    padding: u32,
) -> [Rect; 2] {
    [
        window_transition_damage(old, old, display, padding),
        window_transition_damage(new, new, display, padding),
    ]
}

// ------------------------=
// FUNC: eased_scroll_offset
// DESC: Advances a logical scroll position toward a bounded target with a short decelerating step.
// ------------------=
pub fn eased_scroll_offset(current: usize, target: usize, maximum: usize) -> usize {
    let current = current.min(maximum);
    let target = target.min(maximum);
    if current == target {
        return current;
    }
    let distance = current.abs_diff(target);
    let step = (distance / 4).clamp(1, 24);
    if current < target {
        current.saturating_add(step).min(target)
    } else {
        current.saturating_sub(step).max(target)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMenuTarget {
    Item(usize),
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTarget {
    Section(usize),
    WorldShiftHero,
    ContentRow(usize),
    SaveMachineName,
    ExpandedAction,
    ScrollPage(bool),
    ScrollThumb,
    Title,
    Resize(usize),
    WindowControl(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsActionGeometry {
    pub action: crate::ui::installer_template::SettingsAction,
    pub element: Option<crate::ui::installer_template::InstallerTemplateElement<'static>>,
    pub parent_row_index: usize,
    pub parent: Rect,
    pub bounds: Rect,
    pub clip: Rect,
    pub visible: bool,
}

impl SettingsActionGeometry {
    // ------------------------=
    // FUNC: hit
    // DESC: Admits only the visible portion of an expanded native action control.
    // ------------------=
    pub fn hit(self, point: Point) -> bool {
        self.visible && self.bounds.contains(point) && self.clip.contains(point)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsChildGeometry {
    pub element: crate::ui::installer_template::InstallerTemplateElement<'static>,
    pub parent_row_index: usize,
    pub parent: Rect,
    pub bounds: Rect,
    pub clip: Rect,
    pub visible: bool,
}

impl SettingsChildGeometry {
    // ------------------------=
    // FUNC: hit
    // DESC: Restricts semantic child input to its visible clipped native bounds.
    // ------------------=
    pub fn hit(self, point: Point) -> bool {
        self.visible && self.bounds.contains(point) && self.clip.contains(point)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkSettingsGeometry {
    pub tabs: [Rect; 7],
    pub summary: Rect,
    pub main: Rect,
    pub sidebar: Rect,
    pub controls: [Rect; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkSettingsTarget {
    Page(usize),
    Control(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsWindowState {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    pub expanded_row: Option<usize>,
    pub scroll_offset: usize,
    pub control_focus: usize,
    pub row_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsWindowGeometry {
    pub window: Rect,
    pub title: Rect,
    pub navigation: Rect,
    pub content: Rect,
    pub viewport: Rect,
    pub scrollbar_track: Rect,
    pub scrollbar_thumb: Rect,
    pub total_content_height: usize,
    pub maximum_scroll: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsRowGeometry {
    pub summary: Rect,
    pub detail: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsSliderGeometry {
    pub track: Rect,
    pub thumb: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsAccentTarget {
    Spectrum { saturation: u8, value: u8 },
    Hue(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsAccentGeometry {
    pub spectrum: Rect,
    pub hue: Rect,
}

/// Logical heights shared by File Navigator's compositor, controls and input routing.
pub const NAVIGATOR_CONTENT_INSET: usize = 32;
pub const NAVIGATOR_TITLE: usize = 48;
pub const NAVIGATOR_MENU: usize = 32;
pub const NAVIGATOR_TOOL_Y: usize = NAVIGATOR_TITLE + NAVIGATOR_MENU;
pub const NAVIGATOR_MENUS: [(&[u8], usize, usize); 5] = [
    (b"File", 12, 46), (b"Performance", 63, 106), (b"View", 174, 46),
    (b"Navigate", 225, 80), (b"Help", 310, 46),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemLayout {
    width: usize,
    height: usize,
    scale: usize,
}

impl SystemLayout {
    // ------------------------=
    // FUNC: navigator_menu_anchor
    // DESC: Shares the authored menu anchor between headings, pointer targets and dropdowns.
    // ------------------=
    pub fn navigator_menu_anchor(self,window:Rect,index:usize)->Rect {
        let (_,x,w)=NAVIGATOR_MENUS[index];
        let key=[b"files.main.file".as_slice(),b"files.main.performance",b"files.main.view",b"files.main.navigate",b"files.main.help"][index];
        super::app_scene::geometry(key,window,self.scale,Rect{x:window.x+(x*self.scale) as i32,y:window.y+(NAVIGATOR_TITLE*self.scale) as i32,width:(w*self.scale) as u32,height:(NAVIGATOR_MENU*self.scale) as u32})
    }

    // ------------------------=
    // FUNC: file_navigator_menu_geometry
    // DESC: Returns the shared app-local drop-down bounds for one File Navigator menu.
    // ------------------=
    pub fn file_navigator_menu_geometry(
        self,
        window: Rect,
        menu: usize,
        item_count: usize,
    ) -> Rect {
        let index = menu.saturating_sub(1).min(NAVIGATOR_MENUS.len()-1);
        let anchor = self.navigator_menu_anchor(window,index);
        let width = [190, 232, 190, 224, 196][index];
        rect(
            anchor.x.max(0) as usize,
            anchor.bottom().max(0) as usize,
            width * self.scale,
            (super::app_menu::PANEL_PADDING * 2 + item_count * super::app_menu::ROW_HEIGHT)
                * self.scale,
        )
    }

    // ------------------------=
    // FUNC: file_navigator_dialog_geometry
    // DESC: Centers a bounded modal surface within the active File Navigator window.
    // ------------------=
    pub fn file_navigator_dialog_geometry(
        self,
        browser_left: usize,
        browser_top: usize,
        browser_width: usize,
        browser_height: usize,
    ) -> Rect {
        let width = (460 * self.scale).min(browser_width.saturating_sub(32 * self.scale));
        let height = (218 * self.scale).min(browser_height.saturating_sub(32 * self.scale));
        rect(
            browser_left + browser_width.saturating_sub(width) / 2,
            browser_top + browser_height.saturating_sub(height) / 2,
            width,
            height,
        )
    }

    // ------------------------=
    // FUNC: file_navigator_overlay_target
    // DESC: Resolves app menu labels, open menu rows, and modal actions before underlying window controls.
    // ------------------=
    pub fn file_navigator_overlay_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        window_maximized: bool,
        menu_open: usize,
        menu_items: usize,
        dialog_open: usize,
    ) -> Option<DesktopTarget> {
        let point = self.point(normalized_x, normalized_y);
        let (left, top, width, height) = self.home_window_geometry_sized(
            window_x,
            window_y,
            window_width,
            window_height,
            window_maximized,
        );
        if dialog_open != 0 {
            let dialog = self.file_navigator_dialog_geometry(left, top, width, height);
            if dialog_open == 4 {
                let field = rect(
                    dialog.x.max(0) as usize + 24 * self.scale,
                    dialog.y.max(0) as usize + 82 * self.scale,
                    dialog.width as usize - 48 * self.scale,
                    38 * self.scale,
                );
                if field.contains(point) {
                    return Some(DesktopTarget::HomeDialogAction(2));
                }
            }
            let button_top = dialog.bottom().saturating_sub((54 * self.scale) as i32);
            if matches!(dialog_open, 1 | 4) {
                let half = dialog.width as usize / 2;
                let cancel = rect(
                    dialog.x.max(0) as usize + 20 * self.scale,
                    button_top.max(0) as usize,
                    half.saturating_sub(26 * self.scale),
                    38 * self.scale,
                );
                let primary = rect(
                    dialog.x.max(0) as usize + half + 6 * self.scale,
                    button_top.max(0) as usize,
                    half.saturating_sub(26 * self.scale),
                    38 * self.scale,
                );
                if cancel.contains(point) {
                    return Some(DesktopTarget::HomeDialogAction(1));
                }
                if primary.contains(point) {
                    return Some(DesktopTarget::HomeDialogAction(0));
                }
            } else {
                let close = rect(
                    dialog.x.max(0) as usize + dialog.width as usize / 2 - 74 * self.scale,
                    button_top.max(0) as usize,
                    148 * self.scale,
                    38 * self.scale,
                );
                if close.contains(point) {
                    return Some(DesktopTarget::HomeDialogAction(1));
                }
            }
            return dialog.contains(point).then_some(DesktopTarget::HomeContent);
        }
        if menu_open != 0 {
            let menu = self.file_navigator_menu_geometry(rect(left,top,width,height), menu_open, menu_items);
            if menu.contains(point) {
                let row_top = menu.y + (super::app_menu::PANEL_PADDING * self.scale) as i32;
                if point.y >= row_top {
                    let row = (point.y - row_top) as usize
                        / (super::app_menu::ROW_HEIGHT * self.scale).max(1);
                    if row < menu_items {
                        return Some(DesktopTarget::HomeMenuItem(row));
                    }
                }
                return Some(DesktopTarget::HomeContent);
            }
        }
        for index in 0..NAVIGATOR_MENUS.len() {
            if self.navigator_menu_anchor(rect(left,top,width,height),index).contains(point)
            {
                return Some(DesktopTarget::HomeMenu(index + 1));
            }
        }
        None
    }
    // ------------------------=
    // FUNC: new
    // DESC: Creates resolution-aware system UI hit geometry for one framebuffer.
    // ------------------=
    pub const fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            scale: if width >= 2560 && height >= 1440 {
                2
            } else {
                1
            },
        }
    }

    // ------------------------=
    // FUNC: scale
    // DESC: Exposes the integer UI scale used by shared framebuffer geometry.
    // ------------------=
    pub const fn scale(self) -> usize {
        self.scale
    }

    // ------------------------=
    // FUNC: point
    // DESC: Converts a normalized device position into a clipped framebuffer point.
    // ------------------=
    pub fn point(self, normalized_x: i32, normalized_y: i32) -> Point {
        Point {
            x: (self.width as i32 * normalized_x.clamp(0, 1000) / 1000),
            y: (self.height as i32 * normalized_y.clamp(0, 1000) / 1000),
        }
    }

    // ------------------------=
    // FUNC: top_bar_height
    // DESC: Returns the exact shared system top-bar height used by the renderer.
    // ------------------=
    pub fn top_bar_height(self) -> usize {
        crate::ui::desktop_template::bounds(1,2,self.width,self.height)
            .map(|r|r.bottom().max(0) as usize).unwrap_or(0)
    }

    // ------------------------=
    // FUNC: desktop_foreground_geometry
    // DESC: Returns the shared right-widget and dock bounds used to preserve desktop chrome during window motion.
    // ------------------=
    pub(crate) fn desktop_foreground_geometry(self) -> DesktopForegroundGeometry {
        let widget_left = self.width * 68 / 100;
        let widget_width = self.width * 22 / 100;
        let overview_top = self.height * 7 / 100;
        let overview_height = (330 * self.scale).min(self.height * 30 / 100);
        let ai_top = overview_top + overview_height + 20 * self.scale;
        let dock_width = self.width * 54 / 100;
        let dock_height = 72 * self.scale;
        let dock_top = self.height.saturating_sub(dock_height + 10 * self.scale);
        let ai_height = dock_top.saturating_sub(ai_top + 20 * self.scale);
        DesktopForegroundGeometry {
            widgets: rect(
                widget_left,
                overview_top,
                widget_width,
                ai_top + ai_height - overview_top,
            ),
            dock: crate::ui::desktop_template::dock_scene().map(|scene|
                crate::ui::desktop_template::scene_bounds(scene,self.width,self.height)).unwrap_or(rect(
                self.width.saturating_sub(dock_width) / 2,
                dock_top,
                dock_width,
                dock_height,
            )),
        }
    }

    // ------------------------=
    // FUNC: ai_chat_geometry
    // DESC: Returns the shared responsive geometry for the right-side desktop AI chat surface.
    // ------------------=
    pub fn ai_chat_geometry(self, minimized: bool) -> AiChatGeometry {
        let panel = crate::ui::desktop_widgets::current().rect(
            1,
            self.width,
            self.height,
            self.scale,
            minimized,
        );
        let (left, top, width, height) = (
            panel.x.max(0) as usize,
            panel.y.max(0) as usize,
            panel.width as usize,
            panel.height as usize,
        );
        if !minimized {
            if let Some(base)=crate::ui::desktop_template::bounds(3,2,self.width,self.height) {
                let child=|role| crate::ui::desktop_template::bounds(3,role,self.width,self.height)
                    .map(|r|Rect{x:r.x+panel.x-base.x,y:r.y+panel.y-base.y,..r})
                    .unwrap_or(Rect{x:panel.x,y:panel.y,width:0,height:0});
                let status=child(65);
                return AiChatGeometry{panel,header:Rect{height:(status.bottom()-panel.y).max(0) as u32,..panel},
                    status,model:child(66),timeline:child(67),composer:child(68),send:child(69),
                    minimize:child(70),close:child(71)};
            }
        }
        let compact = !minimized;
        let header_height = if compact { 82 } else { 46 } * self.scale;
        let model_top = top + header_height + 8 * self.scale;
        let model_height = 42 * self.scale;
        let composer_height = 46 * self.scale;
        let send_width = if compact { 48 } else { 86 } * self.scale;
        let composer_top = top + height.saturating_sub(composer_height + 12 * self.scale);
        AiChatGeometry {
            panel: rect(left, top, width, height),
            header: rect(left, top, width, header_height),
            status: if compact {
                rect(left + 12 * self.scale, top + 44 * self.scale,
                    width.saturating_sub(24 * self.scale), 30 * self.scale)
            } else {
                let status_width = width.saturating_sub(if minimized { 88 } else { 176 } * self.scale).min(154 * self.scale);
                rect(left + width.saturating_sub(status_width + 76 * self.scale), top + 8 * self.scale,
                    status_width, 30 * self.scale)
            },
            model: rect(
                left + 12 * self.scale,
                model_top,
                width.saturating_sub(24 * self.scale),
                model_height,
            ),
            timeline: rect(
                left + 12 * self.scale,
                model_top + model_height + 10 * self.scale,
                width.saturating_sub(24 * self.scale),
                composer_top.saturating_sub(model_top + model_height + 18 * self.scale),
            ),
            composer: rect(
                left + 12 * self.scale,
                composer_top,
                width.saturating_sub(send_width + 30 * self.scale),
                composer_height,
            ),
            send: rect(
                left + width.saturating_sub(send_width + 12 * self.scale),
                composer_top,
                send_width,
                composer_height,
            ),
            minimize: rect(
                left + width.saturating_sub(68 * self.scale),
                top + 8 * self.scale,
                28 * self.scale,
                28 * self.scale,
            ),
            close: rect(
                left + width.saturating_sub(36 * self.scale),
                top + 8 * self.scale,
                28 * self.scale,
                28 * self.scale,
            ),
        }
    }

    // ------------------------=
    // FUNC: ai_chat_scroll_geometry
    // DESC: Returns a proportional conversation scrollbar derived from the rendered content height.
    // ------------------=
    pub fn ai_chat_scroll_geometry(
        self,
        minimized: bool,
        content_height: usize,
        scroll_offset: usize,
    ) -> AiChatScrollGeometry {
        let timeline = self.ai_chat_geometry(minimized).timeline;
        let inset = 7 * self.scale;
        let track_height = (timeline.height as usize).saturating_sub(inset * 2);
        let track = rect(
            timeline.right().max(0) as usize - 9 * self.scale,
            timeline.y.max(0) as usize + inset,
            5 * self.scale,
            track_height,
        );
        let viewport_height = self.ai_chat_geometry(minimized).transcript_viewport(self.scale).height as usize;
        let maximum_scroll = content_height.saturating_sub(viewport_height);
        let thumb_height = if maximum_scroll == 0 || content_height == 0 {
            track_height
        } else {
            (track_height.saturating_mul(viewport_height) / content_height)
                .clamp(24 * self.scale, track_height)
        };
        let travel = track_height.saturating_sub(thumb_height);
        let thumb_top = if maximum_scroll == 0 {
            0
        } else {
            travel.saturating_mul(scroll_offset.min(maximum_scroll)) / maximum_scroll
        };
        AiChatScrollGeometry {
            track,
            thumb: rect(
                track.x.max(0) as usize,
                track.y.max(0) as usize + thumb_top,
                track.width as usize,
                thumb_height,
            ),
            maximum_scroll,
        }
    }

    // ------------------------=
    // FUNC: ai_chat_target
    // DESC: Resolves pointer input against the exact rendered AI chat controls.
    // ------------------=
    pub fn ai_chat_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        minimized: bool,
    ) -> Option<AiChatTarget> {
        let point = self.point(normalized_x, normalized_y);
        let geometry = self.ai_chat_geometry(minimized);
        if crate::ui::desktop_widgets::current().visible & 2 == 0 {
            return None;
        }
        if geometry.close.contains(point) {
            return Some(AiChatTarget::Close);
        }
        if geometry.minimize.contains(point) {
            return Some(AiChatTarget::Minimize);
        }
        if geometry.status.contains(point) && point.x >= geometry.status.right() - (30 * self.scale) as i32 {
            return Some(AiChatTarget::Status);
        }
        if minimized || !geometry.panel.contains(point) {
            return None;
        }
        if geometry.model.contains(point) {
            return Some(AiChatTarget::Model);
        }
        if geometry.composer.contains(point) {
            return Some(AiChatTarget::Composer);
        }
        if geometry.send.contains(point) {
            return Some(AiChatTarget::Send);
        }
        geometry
            .timeline
            .contains(point)
            .then_some(AiChatTarget::Timeline)
    }

    // ------------------------=
    // FUNC: file_navigator_context_geometry
    // DESC: Returns the exact clamped pixel bounds used by the native File Navigator context menu.
    // ------------------=
    pub fn file_navigator_context_geometry(
        self,
        normalized_x: i32,
        normalized_y: i32,
        rows: usize,
    ) -> Rect {
        let height = (12 + rows.min(12) * 28) * self.scale;
        let left = (self.width * normalized_x.max(0) as usize / 1000)
            .min(self.width.saturating_sub(320 * self.scale));
        let top = (self.height * normalized_y.max(0) as usize / 1000)
            .min(self.height.saturating_sub(height + 8 * self.scale));
        rect(left, top, 300 * self.scale, height)
    }

    // ------------------------=
    // FUNC: file_navigator_context_action
    // DESC: Resolves a context-menu click from the same scaled and clamped pixel geometry used for rendering.
    // ------------------=
    pub fn file_navigator_context_action(
        self,
        context_x: i32,
        context_y: i32,
        pointer_x: i32,
        pointer_y: i32,
        rows: usize,
    ) -> Option<usize> {
        let menu = self.file_navigator_context_geometry(context_x, context_y, rows);
        let point = self.point(pointer_x, pointer_y);
        if !menu.contains(point) {
            return None;
        }
        let row_top = menu.y + (6 * self.scale) as i32;
        if point.y < row_top {
            return None;
        }
        let row = (point.y - row_top) as usize / (28 * self.scale).max(1);
        (row < rows.min(12)).then_some(row)
    }

    // ------------------------=
    // FUNC: desktop_foreground_layers_for_rect
    // DESC: Reports which persistent desktop chrome layers intersect a damaged framebuffer region.
    // ------------------=
    pub(crate) fn desktop_foreground_layers_for_rect(self, damage: Rect) -> u8 {
        let geometry = self.desktop_foreground_geometry();
        let mut layers = 0;
        let widgets = crate::ui::desktop_widgets::current();
        if (0..2).any(|id| {
            widgets.visible & (1 << id) != 0
                && widgets
                    .rect(id, self.width, self.height, self.scale, false)
                    .intersects(damage)
        }) {
            layers |= DESKTOP_FOREGROUND_WIDGETS;
        }
        if geometry.dock.intersects(damage) {
            layers |= DESKTOP_FOREGROUND_DOCK;
        }
        layers
    }

    // ------------------------=
    // FUNC: onboarding_target
    // DESC: Resolves visible onboarding fields and actions at any supported resolution.
    // ------------------=
    pub fn onboarding_target(
        self,
        step: usize,
        normalized_x: i32,
        normalized_y: i32,
    ) -> Option<OnboardingTarget> {
        let point = self.point(normalized_x, normalized_y);
        if self.onboarding_confirmation_geometry(step).is_some_and(|r| r.contains(point)) {
            return Some(OnboardingTarget::Confirmation);
        }
        let authored_card = self.onboarding_template_rect(step, InstallerTemplateRole::Console);
        if step != 6 {
            if let Some(field) = self.onboarding_template_rect(step, InstallerTemplateRole::Input) {
                if field.contains(point) {
                    return Some(OnboardingTarget::Input);
                }
            }
        }
        if step == 6 && authored_card.is_some() {
            return (0..3)
                .find_map(|index| {
                    let row = crate::ui::installer_layout::configuration_network_row_rect(
                        index,
                        self.width,
                        self.height,
                    )?;
                    rect(row.left, row.top, row.width, row.height)
                        .contains(point)
                        .then_some(OnboardingTarget::NetworkChoice(index))
                })
                .or_else(|| {
                    [
                        (InstallerTemplateRole::BackButton, OnboardingTarget::Back),
                        (
                            InstallerTemplateRole::PrimaryButton,
                            OnboardingTarget::Primary,
                        ),
                    ]
                    .into_iter()
                    .find_map(|(role, target)| {
                        self.onboarding_template_rect(step, role)
                            .filter(|frame| frame.contains(point))
                            .map(|_| target)
                    })
                });
        }
        if step > 0 {
            if let Some(back) =
                self.onboarding_template_rect(step, InstallerTemplateRole::BackButton)
            {
                if back.contains(point) {
                    return Some(OnboardingTarget::Back);
                }
            }
        }
        if let Some(primary) =
            self.onboarding_template_rect(step, InstallerTemplateRole::PrimaryButton)
        {
            if primary.contains(point) {
                return Some(OnboardingTarget::Primary);
            }
        }
        let top_bar = self.top_bar_height();
        let fallback_card_width = (self.width * 34 / 100).clamp(500, 600 * self.scale);
        let fallback_card_height = (self.height * 68 / 100)
            .clamp(560, 680 * self.scale)
            .min(self.height.saturating_sub(top_bar + 24));
        let card_width = authored_card
            .map(|frame| frame.width.max(0) as usize)
            .unwrap_or(fallback_card_width);
        let card_height = authored_card
            .map(|frame| frame.height.max(0) as usize)
            .unwrap_or(fallback_card_height);
        let card_left = authored_card
            .map(|frame| frame.x.max(0) as usize)
            .unwrap_or(self.width * 4 / 100);
        let card_top = authored_card
            .map(|frame| frame.y.max(0) as usize)
            .unwrap_or(top_bar + self.height.saturating_sub(top_bar + card_height) / 2);
        let inner_left = card_left + 32 * self.scale;
        let inner_width = card_width.saturating_sub(64 * self.scale);

        if authored_card.is_none() && (1..=4).contains(&step) {
            let field_top = card_top + (94 + 132 + 28) * self.scale;
            if rect(inner_left, field_top, inner_width, 50 * self.scale).contains(point) {
                return Some(OnboardingTarget::Input);
            }
        }
        if step == 6 {
            let body_top = card_top + (94 + 132) * self.scale;
            for index in 0..3usize {
                if rect(
                    inner_left,
                    body_top + index * 58 * self.scale,
                    inner_width,
                    48 * self.scale,
                )
                .contains(point)
                {
                    return Some(OnboardingTarget::NetworkChoice(index));
                }
            }
        }

        if authored_card.is_some() {
            return None;
        }

        let button_top = card_top + card_height.saturating_sub(72 * self.scale);
        if step == 0 {
            return rect(
                inner_left,
                button_top,
                inner_width,
                UI_STANDARD_ACTION_HEIGHT * self.scale,
            )
            .contains(point)
            .then_some(OnboardingTarget::Primary);
        }
        let back_width = inner_width * 30 / 100;
        if rect(
            inner_left,
            button_top,
            back_width,
            UI_STANDARD_ACTION_HEIGHT * self.scale,
        )
        .contains(point)
        {
            return Some(OnboardingTarget::Back);
        }
        let primary_left = inner_left + back_width + UI_CONTROL_GAP * self.scale;
        rect(
            primary_left,
            button_top,
            inner_width.saturating_sub(back_width + UI_CONTROL_GAP * self.scale),
            UI_STANDARD_ACTION_HEIGHT * self.scale,
        )
        .contains(point)
        .then_some(OnboardingTarget::Primary)
    }

    // ------------------------=
    // FUNC: password_confirmation_offset
    // DESC: Places equal-height password inputs one third of a field height apart.
    // ------------------=
    pub fn password_confirmation_offset(height: usize) -> usize {
        height + (height / 3).max(1)
    }

    // ------------------------=
    // FUNC: onboarding_confirmation_geometry
    // DESC: Anchors the confirmation field below the original with identical UIKit dimensions.
    // ------------------=
    pub fn onboarding_confirmation_geometry(self, step: usize) -> Option<Rect> {
        if step != 4 { return None; }
        let field = self.onboarding_input_geometry(step)?;
        Some(Rect { y: field.y + Self::password_confirmation_offset(field.height as usize) as i32, ..field })
    }

    // ------------------------=
    // FUNC: onboarding_input_geometry
    // DESC: Returns the exact editable first-boot field rectangle for click-to-caret placement.
    // ------------------=
    pub fn onboarding_input_geometry(self, step: usize) -> Option<Rect> {
        if !(1..=4).contains(&step) {
            return None;
        }
        if let Some(input) = self.onboarding_template_rect(step, InstallerTemplateRole::Input) {
            return Some(input);
        }
        let top_bar = self.top_bar_height();
        let card_width = (self.width * 34 / 100).clamp(500, 600 * self.scale);
        let card_height = (self.height * 68 / 100)
            .clamp(560, 680 * self.scale)
            .min(self.height.saturating_sub(top_bar + 24));
        let card_left = self.width * 4 / 100;
        let card_top = top_bar + self.height.saturating_sub(top_bar + card_height) / 2;
        Some(rect(
            card_left + 32 * self.scale,
            card_top + (94 + 132 + 28) * self.scale,
            card_width.saturating_sub(64 * self.scale),
            50 * self.scale,
        ))
    }

    // ------------------------=
    // FUNC: onboarding_template_rect
    // DESC: Resolves one saved OS configuration element into shared framebuffer hit geometry.
    // ------------------=
    fn onboarding_template_rect(self, step: usize, role: InstallerTemplateRole) -> Option<Rect> {
        let authored = crate::ui::installer_layout::configuration_template_rect(
            step,
            role,
            self.width,
            self.height,
        )?;
        Some(rect(
            authored.left,
            authored.top,
            authored.width,
            authored.height,
        ))
    }

    // ------------------------=
    // FUNC: authentication_target
    // DESC: Resolves account, credential, recovery, and session utility controls exactly.
    // ------------------=
    pub fn authentication_target(self, normalized_x: i32, normalized_y: i32) -> Option<usize> {
        if let Ok(template) = super::installer_template::InstallerTemplate::parse_login(super::installer_layout::LOGIN_TEMPLATE_BYTES) {
            return super::installer_layout::login_target_in(&template, normalized_x, normalized_y);
        }
        let point = self.point(normalized_x, normalized_y);
        let fit = (self.width.saturating_mul(1000) / 1536)
            .min(self.height.saturating_mul(1000) / 1024)
            .max(1);
        let content_width = 1536usize.saturating_mul(fit) / 1000;
        let content_height = 1024usize.saturating_mul(fit) / 1000;
        let offset_x = self.width.saturating_sub(content_width) / 2;
        let offset_y = self.height.saturating_sub(content_height) / 2;
        let sx = |value: usize| offset_x + value.saturating_mul(fit) / 1000;
        let sy = |value: usize| offset_y + value.saturating_mul(fit) / 1000;
        let sw = |value: usize| value.saturating_mul(fit) / 1000;
        let card_x = sx(54);
        let card_y = sy(123);
        let card_w = sw(521);
        let inner_x = card_x + sw(49);
        let inner_w = card_w.saturating_sub(sw(98));

        for (focus, top, height) in [
            (0usize, card_y + sw(253), sw(86)),
            (1, card_y + sw(356), sw(57)),
            (2, card_y + sw(439), sw(UI_HERO_ACTION_HEIGHT)),
            (3, card_y + sw(557), sw(UI_HERO_ACTION_HEIGHT)),
        ] {
            if rect(inner_x, top, inner_w, height).contains(point) {
                return Some(focus);
            }
        }

        let actions_y = card_y + sw(628);
        let action_height = sw(92);
        let third = inner_w / 3;
        for index in 0..3usize {
            if rect(inner_x + third * index, actions_y, third, action_height).contains(point) {
                return Some(index + 4);
            }
        }

        let tray_x = sx(529);
        let tray_y = sy(914);
        let tray_w = sw(478);
        let cell = tray_w / 4;
        for index in 0..5usize {
            if rect(tray_x + cell * index, tray_y, cell, sw(90)).contains(point) {
                return Some(index + 7);
            }
        }
        None
    }

    // ------------------------=
    // FUNC: authentication_password_geometry
    // DESC: Returns the exact secure text field rectangle for click-to-caret placement.
    // ------------------=
    pub fn authentication_password_geometry(self) -> Rect {
        if let Ok(template) = super::installer_template::InstallerTemplate::parse_login(super::installer_layout::LOGIN_TEMPLATE_BYTES) {
            if let Some(element) = template.element(1, super::installer_template::InstallerTemplateRole::Input) {
                let frame = super::installer_layout::scale_template_rect(element.frame, self.width, self.height);
                return rect(frame.left, frame.top, frame.width, frame.height);
            }
        }
        let fit = (self.width.saturating_mul(1000) / 1536)
            .min(self.height.saturating_mul(1000) / 1024)
            .max(1);
        let content_width = 1536usize.saturating_mul(fit) / 1000;
        let content_height = 1024usize.saturating_mul(fit) / 1000;
        let offset_x = self.width.saturating_sub(content_width) / 2;
        let offset_y = self.height.saturating_sub(content_height) / 2;
        let card_x = offset_x + 54usize.saturating_mul(fit) / 1000;
        let card_y = offset_y + 123usize.saturating_mul(fit) / 1000;
        let card_w = 521usize.saturating_mul(fit) / 1000;
        rect(
            card_x + 49usize.saturating_mul(fit) / 1000,
            card_y + 356usize.saturating_mul(fit) / 1000,
            card_w.saturating_sub(98usize.saturating_mul(fit) / 1000),
            57usize.saturating_mul(fit) / 1000,
        )
    }

    // ------------------------=
    // FUNC: desktop_target
    // DESC: Resolves every functional top-bar control, draggable Home title, and application dock.
    // ------------------=
    pub fn desktop_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_visible: bool,
        window_maximized: bool,
    ) -> Option<DesktopTarget> {
        self.desktop_target_sized(
            normalized_x,
            normalized_y,
            window_x,
            window_y,
            430,
            380,
            window_visible,
            window_maximized,
        )
    }

    // ------------------------=
    // FUNC: desktop_target_sized
    // DESC: Resolves desktop controls against the live resizable Home window bounds.
    // ------------------=
    pub fn desktop_target_sized(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        window_visible: bool,
        window_maximized: bool,
    ) -> Option<DesktopTarget> {
        let point = self.point(normalized_x, normalized_y);
        if let Some(role)=crate::ui::desktop_template::navigation_hit(point,self.width,self.height) {
            return match role {
                49=>Some(DesktopTarget::InfinityMenu),
                50=>Some(DesktopTarget::TopMenu(5)),
                52=>Some(DesktopTarget::Status(7)),
                53..=59=>Some(DesktopTarget::Status(usize::from(role-53))),
                _=>None,
            };
        }

        if window_visible {
            let (browser_left, browser_top, browser_width, browser_height) = self
                .home_window_geometry_sized(
                    window_x,
                    window_y,
                    window_width,
                    window_height,
                    window_maximized,
                );
            let title_height = NAVIGATOR_TITLE * self.scale;
            let controls = crate::ui::app_launcher::window_controls::bounds(
                rect(browser_left, browser_top, browser_width, browser_height),
                title_height as u32,
                self.scale,
            );
            if let Some(index) = crate::ui::app_launcher::window_controls::hit(controls, point) {
                return Some(DesktopTarget::HomeControl(index));
            }
            if !window_maximized {
                if let Some(handle) = native_window_resize_target(
                    rect(browser_left, browser_top, browser_width, browser_height),
                    point,
                    self.scale,
                ) {
                    return Some(DesktopTarget::HomeResize(handle));
                }
            }
            if rect(browser_left, browser_top, browser_width, title_height).contains(point) {
                return Some(DesktopTarget::HomeTitle);
            }
            let window = rect(browser_left, browser_top, browser_width, browser_height);
            for index in 0..3 {
                if self.navigator_history_button(window, index).contains(point)
                {
                    return Some(DesktopTarget::HomeToolbar(index));
                }
            }
            for index in 0..3 {
                if self.navigator_field(window,index).contains(point) {
                    return Some(if index==0 {DesktopTarget::HomeLocation} else {DesktopTarget::HomeToolbar(index+2)});
                }
            }
            let contents = self.navigator_contents(window);
            for index in (0..9usize).chain(core::iter::once(11)) {
                if self
                    .navigator_sidebar_row(
                        rect(browser_left, browser_top, browser_width, browser_height),
                        index,
                    )
                    .contains(point)
                {
                    return Some(DesktopTarget::HomeSidebar(index));
                }
            }
            let grid_x = contents.x as usize + 28 * self.scale;
            let grid_y = contents.y as usize + NAVIGATOR_CONTENT_INSET * self.scale;
            let gap = (contents.width as usize).saturating_sub(55 * self.scale) / 4;
            let tile_step = (self.height / 23).max(34) + 40 * self.scale;
            if !contents.contains(point) {return None;}
            for index in 0..7usize {
                let column = index % 4;
                let row = index / 4;
                if rect(
                    grid_x + column * gap.saturating_sub(6 * self.scale),
                    grid_y + row * tile_step.saturating_sub(8 * self.scale),
                    gap.max(44 * self.scale),
                    tile_step.max(54 * self.scale),
                )
                .contains(point)
                {
                    return Some(DesktopTarget::HomeItem(index));
                }
            }
            return Some(DesktopTarget::HomeContent);
        }

        if crate::ui::desktop_template::dock_scene().is_some() {
            return crate::ui::desktop_template::dock_hit(point,self.width,self.height).map(DesktopTarget::Dock);
        }
        let dock_width = self.width * 54 / 100;
        let dock_height = 72 * self.scale;
        let dock_left = self.width.saturating_sub(dock_width) / 2;
        let dock_top = self.height.saturating_sub(dock_height + 10 * self.scale);
        if rect(dock_left, dock_top, dock_width, dock_height).contains(point) {
            let icon_gap = dock_width / super::app_launcher::DESKTOP_DOCK_ENTRIES.len();
            let relative = point.x.saturating_sub(dock_left as i32) as usize;
            return Some(DesktopTarget::Dock(
                (relative / icon_gap).min(super::app_launcher::DESKTOP_DOCK_ENTRIES.len() - 1),
            ));
        }
        None
    }

    // ------------------------=
    // FUNC: app_launcher_geometry
    // DESC: Derives the adaptive launcher panel, search, grid, and category geometry above the live dock.
    // ------------------=
    pub fn app_launcher_geometry(self) -> AppLauncherGeometry {
        let top_bar = self.top_bar_height();
        let dock_top = self.height.saturating_sub(82 * self.scale);
        let panel_width = (self.width * 688 / 1000)
            .min(self.width.saturating_sub(32 * self.scale))
            .max(1);
        let available_height = dock_top.saturating_sub(top_bar + 24 * self.scale).max(1);
        let height_percent = if self.height.saturating_mul(4) >= self.width.saturating_mul(3) {
            84
        } else {
            72
        };
        let panel_height = (self.height * height_percent / 100)
            .min(available_height)
            .max(1);
        let panel_left = self.width.saturating_sub(panel_width) / 2;
        let final_panel_top = dock_top
            .saturating_sub(14 * self.scale)
            .saturating_sub(panel_height);
        let panel_top = final_panel_top;
        let panel = rect(panel_left, panel_top, panel_width, panel_height);
        let search_width = panel_width * 62 / 100;
        let search_height = (50 * self.scale)
            .min(panel_height / 10)
            .max(30 * self.scale);
        let search = rect(
            panel_left + panel_width.saturating_sub(search_width) / 2,
            panel_top + panel_height * 6 / 100,
            search_width,
            search_height,
        );
        let inset = (42 * self.scale).min(panel_width / 16);
        let inner_width = panel_width.saturating_sub(inset * 2);
        let grid_top = panel_top + panel_height * 21 / 100;
        let grid_row_height = panel_height * 22 / 100;
        let grid_bottom = panel_top + panel_height * 95 / 100;
        let scrollbar_width = (7 * self.scale).max(5);
        let geometry = AppLauncherGeometry {
            panel,
            search,
            close: self.launcher_chrome_close(panel),
            grid_left: panel_left + inset,
            grid_top,
            grid_cell_width: inner_width.saturating_sub(20 * self.scale) / 6,
            grid_row_height,
            grid_viewport: rect(
                panel_left + inset,
                grid_top,
                inner_width.saturating_sub(20 * self.scale),
                grid_bottom.saturating_sub(grid_top),
            ),
            scrollbar_track: rect(
                panel_left + panel_width.saturating_sub(inset + scrollbar_width),
                grid_top,
                scrollbar_width,
                grid_bottom.saturating_sub(grid_top),
            ),
        };
        if let Some(scene) = crate::ui::desktop_template::bound_scene(81) {
            if let Some(template) = crate::ui::desktop_template::template() {
                return self.apply_launcher_template(geometry,template,scene);
            }
        }
        geometry
    }

    // ------------------------=
    // FUNC: launcher_chrome_close
    // DESC: Anchors the standard circular window control to the visible launcher's top-right chrome.
    // ------------------=
    fn launcher_chrome_close(self, panel:Rect)->Rect {
        let inset=(12*self.scale) as u32;
        let size=(26*self.scale) as u32;
        let size=size.min(panel.width.saturating_sub(2*inset)).min(panel.height.saturating_sub(2*inset));
        if size==0 {return Rect::default();}
        Rect{x:panel.right()-(inset+size) as i32,y:panel.y+inset as i32,width:size,height:size}
    }

    // ------------------------=
    // FUNC: apply_launcher_template
    // DESC: Maps validated Studio launcher regions into the same native layout consumed by rendering and pointer interaction.
    // ------------------=
    pub fn apply_launcher_template(self, mut geometry:AppLauncherGeometry,
        template:super::installer_template::InstallerTemplate<'_>, scene:u8)->AppLauncherGeometry {
            let authored = |role| template.elements(scene).into_iter().flatten()
                .find(|e|e.role==role && !e.hidden && e.opacity>0)
                .map(|e|crate::ui::desktop_template::mapped(e,self.width,self.height,None))
                .unwrap_or(rect(0,0,0,0));
            geometry.panel = authored(81);
            geometry.search = authored(82);
            geometry.close = if authored(83).width > 0 { self.launcher_chrome_close(geometry.panel) } else { Rect::default() };
            geometry.grid_viewport = authored(84);
            geometry.grid_left = geometry.grid_viewport.x.max(0) as usize;
            geometry.grid_top = geometry.grid_viewport.y.max(0) as usize;
            geometry.grid_cell_width = (geometry.grid_viewport.width as usize / 6).max(1);
            geometry.grid_row_height = (geometry.grid_viewport.height as usize / 2).max(1);
            let bottom = geometry.panel.bottom() - (geometry.panel.height / 20) as i32;
            geometry.grid_viewport.height = bottom.saturating_sub(geometry.grid_top as i32).max(1) as u32;
            geometry.scrollbar_track = authored(86);
            geometry.scrollbar_track.height = geometry.grid_viewport.height;
        geometry
    }

    // ------------------------=
    // FUNC: app_launcher_visible_region_for_progress
    // DESC: Returns the bottom-anchored portion of the fixed launcher surface revealed at one animation progress value.
    // ------------------=
    pub fn app_launcher_visible_region_for_progress(self, progress: u8) -> Rect {
        let panel = self.app_launcher_geometry().panel;
        let visible_height = (panel.height as usize).saturating_mul(usize::from(progress)) / 255;
        rect(
            panel.x.max(0) as usize,
            panel.bottom().max(panel.y) as usize - visible_height,
            panel.width as usize,
            visible_height,
        )
    }

    // ------------------------=
    // FUNC: app_launcher_visible_region
    // DESC: Returns the currently revealed fixed launcher surface for clipped composition and hit testing.
    // ------------------=
    pub fn app_launcher_visible_region(self) -> Rect {
        self.app_launcher_visible_region_for_progress(
            super::app_launcher::launcher_presentation().transition,
        )
    }

    // ------------------------=
    // FUNC: app_launcher_transition_damage
    // DESC: Bounds one launcher reveal step to only the changed horizontal strip plus shadow padding.
    // ------------------=
    pub fn app_launcher_transition_damage(
        self,
        previous_progress: u8,
        current_progress: u8,
        padding: u32,
    ) -> Rect {
        let previous = self.app_launcher_visible_region_for_progress(previous_progress);
        let current = self.app_launcher_visible_region_for_progress(current_progress);
        let upper = previous.y.min(current.y).max(0) as usize;
        let lower = previous.y.max(current.y).max(0) as usize;
        let panel = self.app_launcher_geometry().panel;
        let left = (panel.x - padding as i32).max(0) as usize;
        let top = upper.saturating_sub(padding as usize);
        let right = (panel.right() + padding as i32)
            .max(0)
            .min(self.width as i32) as usize;
        let bottom = lower.saturating_add(padding as usize).min(self.height);
        rect(
            left,
            top,
            right.saturating_sub(left),
            bottom.saturating_sub(top),
        )
    }

    // ------------------------=
    // FUNC: app_launcher_scroll_geometry
    // DESC: Computes bounded application content and proportional smooth-scroll thumb geometry.
    // ------------------=
    pub fn app_launcher_scroll_geometry(self, visible_apps: usize) -> AppLauncherScrollGeometry {
        let geometry = self.app_launcher_geometry();
        let rows = visible_apps.saturating_add(super::app_launcher::LAUNCHER_COLUMNS - 1)
            / super::app_launcher::LAUNCHER_COLUMNS;
        let content_height = rows.saturating_mul(geometry.grid_row_height);
        let viewport_height = geometry.grid_viewport.height as usize;
        let maximum_scroll = content_height.saturating_sub(viewport_height);
        let presentation = super::app_launcher::launcher_presentation();
        let thumb_height = if maximum_scroll == 0 {
            geometry.scrollbar_track.height as usize
        } else {
            viewport_height
                .saturating_mul(viewport_height)
                .checked_div(content_height.max(1))
                .unwrap_or(viewport_height)
                .max(32 * self.scale)
                .min(viewport_height)
        };
        let travel = viewport_height.saturating_sub(thumb_height);
        let thumb_offset = if maximum_scroll == 0 {
            0
        } else {
            presentation.scroll.min(maximum_scroll) * travel / maximum_scroll
        };
        AppLauncherScrollGeometry {
            maximum_scroll,
            thumb: rect(
                geometry.scrollbar_track.x.max(0) as usize,
                geometry.scrollbar_track.y.max(0) as usize + thumb_offset,
                geometry.scrollbar_track.width as usize,
                thumb_height,
            ),
        }
    }

    // ------------------------=
    // FUNC: app_launcher_target
    // DESC: Hit-tests the live launcher surface and dedicated dock toggle against shared rendered geometry.
    // ------------------=
    pub fn app_launcher_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        visible_apps: usize,
    ) -> AppLauncherTarget {
        let point = self.point(normalized_x, normalized_y);
        let dock_width = self.width * 54 / 100;
        let dock_height = 72 * self.scale;
        let dock_left = self.width.saturating_sub(dock_width) / 2;
        let dock_top = self.height.saturating_sub(dock_height + 10 * self.scale);
        let icon_gap = dock_width / super::app_launcher::DESKTOP_DOCK_ENTRIES.len();
        let dock_toggle = if crate::ui::desktop_template::dock_scene().is_some() {
            crate::ui::desktop_template::dock_hit(point,self.width,self.height)==Some(0)
        } else { rect(dock_left, dock_top, icon_gap, dock_height).contains(point) };
        if dock_toggle {
            return AppLauncherTarget::DockToggle;
        }
        let geometry = self.app_launcher_geometry();
        if !geometry.panel.contains(point) {
            return AppLauncherTarget::Dismiss;
        }
        let close_padding = 8 * self.scale;
        let close_target = rect(
            (geometry.close.x.max(0) as usize).saturating_sub(close_padding),
            (geometry.close.y.max(0) as usize).saturating_sub(close_padding),
            geometry.close.width as usize + close_padding * 2,
            geometry.close.height as usize + close_padding * 2,
        );
        if geometry.close.width > 0 && geometry.close.height > 0 && close_target.contains(point) {
            return AppLauncherTarget::Close;
        }
        if geometry.search.contains(point) {
            return AppLauncherTarget::Search;
        }
        let scroll = self.app_launcher_scroll_geometry(visible_apps);
        if scroll.maximum_scroll != 0 && scrollbar_thumb_contains(scroll.thumb, point, self.scale) {
            return AppLauncherTarget::ScrollbarThumb;
        }
        if scroll.maximum_scroll != 0 && geometry.scrollbar_track.contains(point) {
            return AppLauncherTarget::ScrollbarTrack;
        }
        let scroll_offset = super::app_launcher::launcher_presentation()
            .scroll
            .min(scroll.maximum_scroll) as i32;
        for index in 0..visible_apps {
            let column = index % super::app_launcher::LAUNCHER_COLUMNS;
            let row = index / super::app_launcher::LAUNCHER_COLUMNS;
            let cell = Rect {
                x: (geometry.grid_left + column * geometry.grid_cell_width) as i32,
                y: geometry.grid_top as i32 + (row * geometry.grid_row_height) as i32
                    - scroll_offset,
                width: geometry.grid_cell_width as u32,
                height: geometry.grid_row_height as u32,
            };
            if geometry.grid_viewport.contains(point) && cell.contains(point) {
                return AppLauncherTarget::App(index);
            }
        }
        AppLauncherTarget::Panel
    }

    // ------------------------=
    // FUNC: desktop_app_window_geometry
    // DESC: Derives shared native Text Editor and Command Window bounds from normalized window state.
    // ------------------=
    pub fn desktop_app_window_geometry(
        self,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
    ) -> DesktopAppWindowGeometry {
        let (left, top, width, height) = if maximized {
            let inset = 10 * self.scale;
            let top = self.top_bar_height() + inset;
            (
                inset as i32,
                top as i32,
                self.width.saturating_sub(inset * 2),
                self.height.saturating_sub(top + 92 * self.scale),
            )
        } else {
            (
                (self.width as i64 * window_x as i64 / 1000) as i32,
                (self.height as i64 * window_y.clamp(50, 850) as i64 / 1000) as i32,
                (self.width * window_width.clamp(420, 900) as usize / 1000).min(self.width),
                (self.height
                    * window_height.clamp(self.desktop_app_minimum_height(), 820) as usize
                    / 1000)
                    .min(self.height),
            )
        };
        let title_height = 48 * self.scale;
        let control_size = 26 * self.scale;
        let control_gap = 8 * self.scale;
        let close_left =
            left.saturating_add(width.saturating_sub(control_size + 12 * self.scale) as i32);
        let maximize_left = close_left.saturating_sub((control_size + control_gap) as i32);
        let minimize_left = maximize_left.saturating_sub((control_size + control_gap) as i32);
        let menu_height = 36 * self.scale;
        let toolbar_top = top.saturating_add((title_height + menu_height) as i32);
        let toolbar_height = 48 * self.scale;
        DesktopAppWindowGeometry {
            window: signed_rect(left, top, width, height),
            title: signed_rect(
                left.saturating_add((12 * self.scale) as i32),
                top,
                minimize_left
                    .saturating_sub(left.saturating_add((20 * self.scale) as i32))
                    .max(0) as usize,
                title_height,
            ),
            minimize: signed_rect(
                minimize_left,
                top.saturating_add((11 * self.scale) as i32),
                control_size,
                control_size,
            ),
            maximize: signed_rect(
                maximize_left,
                top.saturating_add((11 * self.scale) as i32),
                control_size,
                control_size,
            ),
            close: signed_rect(
                close_left,
                top.saturating_add((11 * self.scale) as i32),
                control_size,
                control_size,
            ),
            toolbar: signed_rect(left, toolbar_top, width, toolbar_height),
            content: signed_rect(
                left.saturating_add((16 * self.scale) as i32),
                toolbar_top.saturating_add((toolbar_height + 12 * self.scale) as i32),
                width.saturating_sub(32 * self.scale),
                height.saturating_sub(title_height + menu_height + toolbar_height + 28 * self.scale),
            ),
        }
    }

    // ------------------------=
    // FUNC: desktop_app_minimum_height
    // DESC: Keeps app minimum height pixel-based on tall firmware displays so landscape designs are not stretched.
    // ------------------=
    pub fn desktop_app_minimum_height(self) -> i32 {
        ((535 * self.scale * 1000 + self.height.max(1) - 1) / self.height.max(1)).min(820) as i32
    }

    // ------------------------=
    // FUNC: desktop_toolbar_geometry
    // DESC: Derives five equal toolbar actions and a protected trailing status well from shared control metrics.
    // ------------------=
    pub fn desktop_toolbar_geometry(
        self,
        window: DesktopAppWindowGeometry,
    ) -> DesktopToolbarGeometry {
        let toolbar_left = window.toolbar.x.max(0) as usize;
        let toolbar_top = window.toolbar.y.max(0) as usize;
        let toolbar_width = window.toolbar.width as usize;
        let outer_gutter = 8 * self.scale;
        let gap = 4 * self.scale;
        let status_width = (112 * self.scale).min(toolbar_width / 4);
        let available = toolbar_width
            .saturating_sub(outer_gutter * 2 + status_width + 8 * self.scale + gap * 4);
        let action_width = (104 * self.scale).min(available / 5).max(1);
        let action_height = UI_TOOLBAR_ACTION_HEIGHT * self.scale;
        let action_top =
            toolbar_top + (window.toolbar.height as usize).saturating_sub(action_height) / 2;
        let mut actions = [rect(0, 0, 0, 0); 5];
        let mut index = 0usize;
        while index < actions.len() {
            actions[index] = rect(
                toolbar_left + outer_gutter + index * (action_width + gap),
                action_top,
                action_width,
                action_height,
            );
            index += 1;
        }
        DesktopToolbarGeometry {
            actions,
            status: rect(
                toolbar_left + toolbar_width.saturating_sub(outer_gutter + status_width),
                toolbar_top,
                status_width,
                window.toolbar.height as usize,
            ),
        }
    }

    // ------------------------=
    // FUNC: task_manager_process_row
    // DESC: Resolves only real process rows; title chrome and summary space never select a task.
    // ------------------=
    pub fn task_manager_process_row(
        self,
        pointer_x: i32,
        pointer_y: i32,
        geometry: DesktopAppWindowGeometry,
    ) -> Option<usize> {
        let point = self.point(pointer_x, pointer_y);
        if !geometry.content.contains(point) {
            return None;
        }
        let offset = point.y - geometry.content.y - 154 * self.scale as i32;
        if offset < 0 {
            return None;
        }
        let row = offset as usize / (38 * self.scale.max(1));
        (row < 5).then_some(row)
    }

    // ------------------------=
    // FUNC: desktop_app_window_target
    // DESC: Resolves native app title, controls, toolbar actions, and content using rendered geometry.
    // ------------------=
    pub fn desktop_app_window_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
        text_editor: bool,
    ) -> DesktopAppWindowTarget {
        let point = self.point(normalized_x, normalized_y);
        let geometry = self.desktop_app_window_geometry(
            window_x,
            window_y,
            window_width,
            window_height,
            maximized,
        );
        let padding = 6 * self.scale;
        for (target, control) in [
            (DesktopAppWindowTarget::Close, geometry.close),
            (DesktopAppWindowTarget::Maximize, geometry.maximize),
            (DesktopAppWindowTarget::Minimize, geometry.minimize),
        ] {
            if rect(
                (control.x.max(0) as usize).saturating_sub(padding),
                (control.y.max(0) as usize).saturating_sub(padding),
                control.width as usize + padding * 2,
                control.height as usize + padding * 2,
            )
            .contains(point)
            {
                return target;
            }
        }
        if !maximized {
            if let Some(handle) = native_window_resize_target(geometry.window, point, self.scale) {
                return DesktopAppWindowTarget::Resize(handle);
            }
        }
        if geometry.title.contains(point) {
            return DesktopAppWindowTarget::Title;
        }
        if text_editor && geometry.toolbar.contains(point) {
            let toolbar = self.desktop_toolbar_geometry(geometry);
            for (index, action) in toolbar.actions.iter().enumerate() {
                if action.contains(point) {
                    return [
                        DesktopAppWindowTarget::NewDocument,
                        DesktopAppWindowTarget::OpenDocument,
                        DesktopAppWindowTarget::SaveDocument,
                        DesktopAppWindowTarget::SaveAsDocument,
                        DesktopAppWindowTarget::DeleteDocument,
                    ][index];
                }
            }
        }
        if geometry.content.contains(point) {
            return DesktopAppWindowTarget::Content;
        }
        DesktopAppWindowTarget::None
    }

    // ------------------------=
    // FUNC: desktop_editor_scroll_geometry
    // DESC: Derives a proportional editor scrollbar from visual rows and the resizable content viewport.
    // ------------------=
    pub fn desktop_editor_scroll_geometry(
        self,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
        visual_rows: usize,
        scroll_row: usize,
    ) -> EditorScrollGeometry {
        let window = self.desktop_app_window_geometry(
            window_x,
            window_y,
            window_width,
            window_height,
            maximized,
        );
        let visible_rows = ((window.content.height as usize).saturating_sub(130 * self.scale)
            / (24 * self.scale).max(1))
        .max(1);
        let maximum_scroll = visual_rows.saturating_sub(visible_rows);
        let track_height = (window.content.height as usize).saturating_sub(130 * self.scale);
        let track = rect(
            window
                .content
                .right()
                .saturating_sub((14 * self.scale) as i32)
                .max(0) as usize,
            window.content.y.max(0) as usize + 94 * self.scale,
            8 * self.scale,
            track_height,
        );
        let thumb_height = if maximum_scroll == 0 {
            0
        } else {
            (track_height.saturating_mul(visible_rows) / visual_rows.max(1))
                .max(28 * self.scale)
                .min(track_height)
        };
        let travel = track_height.saturating_sub(thumb_height);
        let thumb_top = track.y.max(0) as usize
            + if maximum_scroll == 0 {
                0
            } else {
                travel.saturating_mul(scroll_row.min(maximum_scroll)) / maximum_scroll
            };
        EditorScrollGeometry {
            track,
            thumb: rect(
                track.x.max(0) as usize,
                thumb_top,
                track.width as usize,
                thumb_height,
            ),
            maximum_scroll,
        }
    }

    // ------------------------=
    // FUNC: desktop_editor_scroll_target
    // DESC: Hit-tests the complete editor scrollbar with a forgiving pointer target.
    // ------------------=
    pub fn desktop_editor_scroll_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        geometry: EditorScrollGeometry,
    ) -> Option<EditorScrollTarget> {
        if geometry.maximum_scroll == 0 {
            return None;
        }
        let point = self.point(normalized_x, normalized_y);
        let hit_track = rect(
            geometry
                .track
                .x
                .saturating_sub((5 * self.scale) as i32)
                .max(0) as usize,
            geometry.track.y.max(0) as usize,
            geometry.track.width as usize + 10 * self.scale,
            geometry.track.height as usize,
        );
        if scrollbar_thumb_contains(geometry.thumb, point, self.scale) {
            Some(EditorScrollTarget::Thumb)
        } else if hit_track.contains(point) {
            Some(EditorScrollTarget::Page(point.y >= geometry.thumb.y))
        } else {
            None
        }
    }

    // ------------------------=
    // FUNC: desktop_editor_scroll_offset_for_thumb
    // DESC: Converts editor thumb movement into a bounded visual-row offset.
    // ------------------=
    pub fn desktop_editor_scroll_offset_for_thumb(
        self,
        normalized_y: i32,
        geometry: EditorScrollGeometry,
        grab_offset: i32,
    ) -> usize {
        if geometry.maximum_scroll == 0 {
            return 0;
        }
        let pointer_y = self.height as i32 * normalized_y.clamp(0, 1000) / 1000;
        let travel = geometry
            .track
            .height
            .saturating_sub(geometry.thumb.height)
            .max(1);
        let thumb_y = pointer_y
            .saturating_sub(grab_offset)
            .saturating_sub(geometry.track.y)
            .clamp(0, travel as i32) as usize;
        thumb_y.saturating_mul(geometry.maximum_scroll) / travel as usize
    }

    // ------------------------=
    // FUNC: desktop_editor_dialog_target
    // DESC: Resolves mouse actions inside the modal Save As and Open object sheets from shared window geometry.
    // ------------------=
    pub fn desktop_editor_dialog_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
        open_picker: bool,
        row_count: usize,
    ) -> Option<EditorDialogTarget> {
        let point = self.point(normalized_x, normalized_y);
        let window = self.desktop_app_window_geometry(
            window_x,
            window_y,
            window_width,
            window_height,
            maximized,
        );
        let g = crate::ui::object_picker::geometry(window.content, self.scale, !open_picker);
        if open_picker {
            if g.search.contains(point) {return Some(EditorDialogTarget::Search);}
            if let Some(i) = g.places.iter().position(|r|r.contains(point)) {return Some(EditorDialogTarget::Place(i));}
            if g.rail.contains(point) {
                let y = (point.y - g.rail.y) as usize;
                return Some(EditorDialogTarget::Scroll(y * row_count.saturating_sub(g.rows) / (g.rail.height as usize).saturating_sub(1).max(1)));
            }
        }
        if !open_picker && g.name.contains(point) {
            return Some(EditorDialogTarget::NameField);
        }
        if g.location.contains(point) {
            return Some(EditorDialogTarget::LocationField);
        }
        if g.parent.contains(point) {
            return Some(EditorDialogTarget::Parent);
        }
        if g.previous.contains(point) {
            return Some(EditorDialogTarget::Previous);
        }
        if g.next.contains(point) {
            return Some(EditorDialogTarget::Next);
        }
        if g.cancel.contains(point) {
            return Some(EditorDialogTarget::Cancel);
        }
        if g.accept.contains(point) {
            return Some(EditorDialogTarget::Accept);
        }
        for index in 0..row_count.min(g.rows) {
            let row = Rect {
                x: g.list.x,
                y: g.list.y + (index * g.row_height) as i32,
                width: g.list.width,
                height: g.row_height as u32,
            };
            if row.contains(point) {
                return Some(EditorDialogTarget::Row(index));
            }
        }
        None
    }

    // ------------------------=
    // FUNC: desktop_editor_unsaved_target
    // DESC: Resolves the three explicit dirty-document decisions from shared editor sheet geometry.
    // ------------------=
    pub fn desktop_editor_unsaved_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
    ) -> Option<EditorDialogTarget> {
        let point = self.point(normalized_x, normalized_y);
        let window = self.desktop_app_window_geometry(
            window_x,
            window_y,
            window_width,
            window_height,
            maximized,
        );
        let g = crate::ui::editor_chrome::unsaved_dialog_geometry(window.content, self.scale);
        if g.cancel.contains(point) {
            Some(EditorDialogTarget::Cancel)
        } else if g.discard.contains(point) {
            Some(EditorDialogTarget::Discard)
        } else if g.save.contains(point) {
            Some(EditorDialogTarget::Save)
        } else {
            None
        }
    }

    // ------------------------=
    // FUNC: home_window_geometry
    // DESC: Returns the shared restored or maximized Home window geometry.
    // ------------------=
    pub fn home_window_geometry(
        self,
        window_x: i32,
        window_y: i32,
        maximized: bool,
    ) -> (usize, usize, usize, usize) {
        self.home_window_geometry_sized(window_x, window_y, 430, 380, maximized)
    }

    // ------------------------=
    // FUNC: home_window_geometry_sized
    // DESC: Converts the live normalized Home window position and dimensions into framebuffer bounds.
    // ------------------=
    pub fn home_window_geometry_sized(
        self,
        window_x: i32,
        window_y: i32,
        window_width: i32,
        window_height: i32,
        maximized: bool,
    ) -> (usize, usize, usize, usize) {
        if maximized {
            let left = 10 * self.scale;
            let top = self.top_bar_height() + 10 * self.scale;
            let bottom = self.height.saturating_sub(90 * self.scale);
            return (
                left,
                top,
                self.width.saturating_sub(left * 2),
                bottom.saturating_sub(top),
            );
        }
        (
            self.width * window_x.clamp(0, 900) as usize / 1000,
            self.height * window_y.clamp(50, 900) as usize / 1000,
            (self.width * window_width.clamp(300, 900) as usize / 1000).min(self.width),
            (self.height * window_height.clamp(260, 820) as usize / 1000).min(self.height),
        )
    }

    // ------------------------=
    // FUNC: system_menu_geometry
    // DESC: Returns the shared top-menu origin, bounds, and row count for the selected native menu.
    // ------------------=
    pub fn system_menu_geometry(self, menu_kind: usize) -> (usize, usize, usize, usize, usize) {
        if menu_kind==0 {
            if let Some(menu)=crate::ui::desktop_template::menu(){
                let count=crate::ui::installer_template::navigation::view().count(&menu).max(1).min(crate::ui::installer_template::navigation::PAGE);
                let width=(310*self.scale).min(self.width.saturating_sub(16*self.scale));
                let x=crate::ui::desktop_template::bounds(1,49,self.width,self.height).map(|r|r.x.max(0)as usize).unwrap_or(8*self.scale)
                    .min(self.width.saturating_sub(width+8*self.scale));
                return (x,self.top_bar_height()+6*self.scale,width,(22+count*34)*self.scale,count);
            }
        }
        if menu_kind >= 8 {
            let width = (310 * self.scale).min(self.width.saturating_sub(16 * self.scale));
            let index=menu_kind.saturating_sub(8).min(7);
            let role=if index==7 {52}else{53+index as u8};
            let anchor=crate::ui::desktop_template::bounds(1,role,self.width,self.height)
                .map(|r|r.x.max(0) as usize+r.width as usize/2).unwrap_or(self.width/2);
            let x = anchor
                .saturating_sub(width / 2)
                .min(self.width.saturating_sub(width + 8 * self.scale));
            let count = super::status_menu::items(menu_kind).len();
            let height =
                (22 + count * 34 + if matches!(menu_kind, 15 | 16) { 232 } else { 0 }) * self.scale;
            return (
                x,
                self.top_bar_height() + 6 * self.scale,
                width,
                height,
                count,
            );
        }
        let (anchor, width, count) = match menu_kind {
            1 => (298usize, 248usize, 5usize),
            2 => (358, 230, 6),
            3 => (418, 238, 5),
            4 => (480, 242, 4),
            5 => (608, 252, 4),
            _ => (16, 268, 10),
        };
        let authored=if menu_kind==5 {50}else{49};
        let anchor=crate::ui::desktop_template::bounds(1,authored,self.width,self.height)
            .map(|r|r.x.max(0) as usize).unwrap_or(anchor*self.scale);
        let x = anchor.min(self.width.saturating_sub(width * self.scale + 8));
        let y = self.top_bar_height() + 6 * self.scale;
        let menu_width = (width * self.scale).min(self.width.saturating_sub(x + 8));
        let menu_height = (22 + count * 34) * self.scale;
        (x, y, menu_width, menu_height, count)
    }

    // ------------------------=
    // FUNC: system_menu_damage_geometry
    // DESC: Returns the complete saved region for a menu including its bounded glass shadow.
    // ------------------=
    pub fn system_menu_damage_geometry(self, menu_kind: usize) -> (usize, usize, usize, usize) {
        let (x, y, width, height, _) = self.system_menu_geometry(menu_kind);
        let shadow = 10 * self.scale;
        (
            x,
            y,
            width
                .saturating_add(shadow)
                .min(self.width.saturating_sub(x)),
            height
                .saturating_add(shadow)
                .min(self.height.saturating_sub(y)),
        )
    }

    // ------------------------=
    // FUNC: system_menu_target
    // DESC: Resolves menu rows from the active native menu geometry and identifies outside dismissal.
    // ------------------=
    pub fn system_menu_target(
        self,
        menu_kind: usize,
        normalized_x: i32,
        normalized_y: i32,
    ) -> SystemMenuTarget {
        let point = self.point(normalized_x, normalized_y);
        let (menu_x, menu_y, menu_w, menu_h, count) = self.system_menu_geometry(menu_kind);
        if !rect(menu_x, menu_y, menu_w, menu_h).contains(point) {
            return SystemMenuTarget::Dismiss;
        }
        for index in 0..count {
            let row_y = menu_y + (11 + index * 34) * self.scale;
            if rect(
                menu_x + 7 * self.scale,
                row_y,
                menu_w.saturating_sub(14 * self.scale),
                30 * self.scale,
            )
            .contains(point)
            {
                return SystemMenuTarget::Item(index);
            }
        }
        SystemMenuTarget::Dismiss
    }

    // ------------------------=
    // FUNC: settings_window_geometry
    // DESC: Derives the complete resizable Settings window, scroll viewport, and proportional scrollbar geometry.
    // ------------------=
    pub fn settings_window_geometry(self, state: SettingsWindowState) -> SettingsWindowGeometry {
        self.settings_window_geometry_for_section(state, usize::MAX)
    }

    // ------------------------=
    // FUNC: map_settings_layer
    // DESC: Anchors the title row at the native height and reflows authored content below it.
    // ------------------=
    pub fn map_settings_layer(self, section: usize, window: Rect, frame: crate::ui::installer_template::InstallerTemplateRect,
        console: crate::ui::installer_template::InstallerTemplateRect) -> Rect {
        let header = crate::ui::settings_template::element(section, crate::ui::installer_template::InstallerTemplateRole::Masthead)
            .map(|entry|entry.frame.y.saturating_sub(console.y) as usize + entry.frame.height as usize)
            .unwrap_or(0).min(console.height as usize);
        let height = window.height as usize;
        let fixed = (48 * self.scale).min(height);
        let map_y = |y: usize| if header == 0 { y * height / console.height.max(1) as usize }
            else if y <= header { y * fixed / header }
            else { fixed + (y-header) * (height-fixed) / (console.height as usize-header).max(1) };
        let y = frame.y.saturating_sub(console.y) as usize;
        rect(window.x.max(0) as usize + frame.x.saturating_sub(console.x) as usize * window.width as usize / console.width.max(1) as usize,
            window.y.max(0) as usize + map_y(y), frame.width as usize * window.width as usize / console.width.max(1) as usize,
            map_y(y+frame.height as usize).saturating_sub(map_y(y)))
    }

    // ------------------------=
    // FUNC: settings_window_geometry_for_section
    // DESC: Derives Settings chrome with section-specific intrinsic content height for accurate overflow behavior.
    // ------------------=
    pub fn settings_window_geometry_for_section(
        self,
        state: SettingsWindowState,
        section: usize,
    ) -> SettingsWindowGeometry {
        let top_bar = self.top_bar_height();
        let (left, top, width, height) = if state.maximized {
            let inset = 10 * self.scale;
            (
                inset,
                top_bar + inset,
                self.width.saturating_sub(inset * 2),
                self.height.saturating_sub(top_bar + inset * 2),
            )
        } else {
            (
                self.width * state.x.clamp(0, 850) as usize / 1000,
                self.height * state.y.clamp(50, 850) as usize / 1000,
                (self.width * state.width.clamp(600, 950) as usize / 1000).min(self.width),
                (self.height * state.height.clamp(420, 900) as usize / 1000).min(self.height),
            )
        };
        let authored = (section < 11)
            .then(|| {
                use crate::ui::installer_template::InstallerTemplateRole;
                let console =
                    crate::ui::settings_template::element(section, InstallerTemplateRole::Console)?;
                let title = crate::ui::settings_template::element(
                    section,
                    InstallerTemplateRole::Masthead,
                )?;
                let navigation = crate::ui::settings_template::element(
                    section,
                    InstallerTemplateRole::SectionLabel,
                )?;
                let content =
                    crate::ui::settings_template::element(section, InstallerTemplateRole::Content)?;
                Some((console.frame, title.frame, navigation.frame, content.frame))
            })
            .flatten();
        let map =
            |frame: crate::ui::installer_template::InstallerTemplateRect,
             console: crate::ui::installer_template::InstallerTemplateRect| {
                self.map_settings_layer(section,rect(left,top,width,height),frame,console)
            };
        let authored_title = authored.map(|(console, title, _, _)| map(title, console));
        let authored_navigation =
            authored.map(|(console, _, navigation, _)| map(navigation, console));
        let authored_content = authored.map(|(console, _, _, content)| map(content, console));
        let title_height = authored_title
            .map(|value| value.height as usize)
            .unwrap_or(48 * self.scale);
        let navigation_width = authored_navigation
            .map(|value| value.width as usize)
            .unwrap_or(width * 28 / 100);
        let content_left = authored_content
            .map(|value| value.x.max(0) as usize)
            .unwrap_or(left + navigation_width + 34 * self.scale);
        let scrollbar_width = 10 * self.scale;
        let content_right_padding = 30 * self.scale;
        let content_width = authored_content
            .map(|value| value.width as usize)
            .unwrap_or(width.saturating_sub(navigation_width + 68 * self.scale));
        let mut viewport_top = authored_content
            .map(|value| value.y.max(0) as usize)
            .unwrap_or(top + title_height + 98 * self.scale);
        let mut viewport_height = authored_content
            .map(|value| value.height as usize)
            .unwrap_or(height.saturating_sub(title_height + 116 * self.scale));
        if section==2 {
            viewport_top=authored_content.map(|v|v.y.max(0)as usize).unwrap_or(top+title_height)+16*self.scale;
            viewport_height=(top+height).saturating_sub(viewport_top+20*self.scale);
        }
        // The content panel contains fixed headings and a separately scrolling row area.
        {
            if let Some((console, _, _, _)) = authored.filter(|_|section!=2) {
                let bottom = viewport_top + viewport_height;
                for role in [
                    crate::ui::installer_template::InstallerTemplateRole::Title,
                    crate::ui::installer_template::InstallerTemplateRole::Body,
                ] {
                    if let Some(element) = crate::ui::settings_template::element(section, role) {
                        viewport_top = viewport_top.max(
                            map(element.frame, console).bottom().max(0) as usize + 8 * self.scale,
                        );
                    }
                }
                viewport_height = bottom.saturating_sub(viewport_top);
            }
        }
        let mut total_content_height =
            if matches!(section, SETTINGS_NODE_SECTION | SETTINGS_NETWORK_SECTION) {
                let node = section == SETTINGS_NODE_SECTION;
                let pages = if node { 5 } else { 7 };
                let columns = ((content_width + 12 * self.scale)
                    / ((if node { 184 } else { 112 }) * self.scale + 12 * self.scale))
                    .clamp(1, pages);
                let tab_rows = pages.div_ceil(columns);
                let body = 620;
                tab_rows * 56
                    + 104
                    + 24
                    + body
                    + if content_width < 840 * self.scale {
                        body + 12
                    } else {
                        0
                    }
            } else {
                let detail_height = state
                    .expanded_row
                    .map(|i| settings_detail_height(i, section))
                    .unwrap_or(0);
                state.row_count.clamp(1, 8) * 58 + detail_height
            };
        if section != SETTINGS_NODE_SECTION && section != SETTINGS_NETWORK_SECTION {
            if let Some((console, _, _, _)) = authored {
                use crate::ui::installer_template::InstallerTemplateRole;
                let mut last_bottom = viewport_top;
                let first=crate::ui::settings_template::role_at(section,InstallerTemplateRole::Metadata,0);
                for index in 0..state.row_count.clamp(1, 8) {
                    let Some(row) = crate::ui::settings_template::role_at(
                        section,
                        InstallerTemplateRole::Metadata,
                        index,
                    ) else {
                        break;
                    };
                    if let Some(first)=first {
                        let start=viewport_top.max(map(first.frame,console).y.max(0) as usize);
                        last_bottom=last_bottom.max(start + (usize::from(row.frame.y.saturating_sub(first.frame.y))+usize::from(row.frame.height))*800*self.scale/1000);
                    }
                }
                let detail = state
                    .expanded_row
                    .map(|index| (settings_detail_height(index, section) + 8) * self.scale)
                    .unwrap_or(0);
                total_content_height = last_bottom
                    .saturating_sub(viewport_top)
                    .saturating_add(detail)
                    .div_ceil(self.scale.max(1));
            }
        }
        if section == 1 {
            // Authored paired cards collapse to a readable single column on narrow windows.
            if content_width < 800 * self.scale && self.settings_has_paired_cards(section) {
                total_content_height = state.row_count.clamp(1, 8) * 88 + 40
                    + state.expanded_row.map(|i| settings_detail_height(i, section) + 8).unwrap_or(0);
            }
            total_content_height =
                total_content_height.saturating_add(SETTINGS_WORLD_SHIFT_HERO_HEIGHT + 14);
        }
        let visible_logical_height = viewport_height / self.scale.max(1);
        let maximum_scroll = total_content_height.saturating_sub(visible_logical_height);
        let track = rect(
            left + width.saturating_sub(44 * self.scale),
            viewport_top,
            scrollbar_width,
            viewport_height,
        );
        let thumb_height = if maximum_scroll == 0 {
            0
        } else {
            (viewport_height * visible_logical_height / total_content_height.max(1))
                .max(34 * self.scale)
                .min(viewport_height)
        };
        let clamped_scroll = state.scroll_offset.min(maximum_scroll);
        let thumb_top = if maximum_scroll == 0 {
            viewport_top
        } else {
            viewport_top
                + viewport_height.saturating_sub(thumb_height) * clamped_scroll / maximum_scroll
        };
        SettingsWindowGeometry {
            window: rect(left, top, width, height),
            title: authored_title.unwrap_or(rect(
                left + 12 * self.scale,
                top,
                width.saturating_sub(150 * self.scale),
                title_height,
            )),
            navigation: authored_navigation.unwrap_or(rect(
                left,
                top + title_height,
                navigation_width,
                height.saturating_sub(title_height),
            )),
            content: rect(
                content_left,
                authored_content
                    .map(|value| value.y.max(0) as usize)
                    .unwrap_or(top + title_height + 29 * self.scale),
                if authored_content.is_some() {
                    content_width
                } else {
                    content_width.saturating_sub(content_right_padding)
                },
                authored_content
                    .map(|value| value.height as usize)
                    .unwrap_or(height.saturating_sub(title_height + 47 * self.scale)),
            ),
            viewport: rect(
                content_left,
                viewport_top,
                if authored_content.is_some() {
                    content_width
                } else {
                    content_width.saturating_sub(content_right_padding)
                },
                viewport_height,
            ),
            scrollbar_track: track,
            scrollbar_thumb: rect(
                track.x.max(0) as usize,
                thumb_top,
                scrollbar_width,
                thumb_height,
            ),
            total_content_height,
            maximum_scroll,
        }
    }

    // ------------------------=
    // FUNC: settings_has_paired_cards
    // DESC: Detects a Studio-authored paired row layout without overriding custom single-column documents.
    // ------------------=
    fn settings_has_paired_cards(self, section: usize) -> bool {
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        match (crate::ui::settings_template::role_at(section, Role::Metadata, 0),
               crate::ui::settings_template::role_at(section, Role::Metadata, 1)) {
            (Some(a), Some(b)) => a.frame.y == b.frame.y && a.frame.x != b.frame.x,
            _ => false,
        }
    }

    // ------------------------=
    // FUNC: settings_world_shift_hero_geometry
    // DESC: Places the full-width World Shift gateway at the top of the Themes and Skins scroll content.
    // ------------------=
    pub fn settings_world_shift_hero_geometry(self, state: SettingsWindowState) -> Rect {
        let geometry = self.settings_window_geometry_for_section(state, 1);
        Rect {
            x: geometry.viewport.x,
            y: geometry.viewport.y.saturating_sub(
                (state.scroll_offset.min(geometry.maximum_scroll) * self.scale) as i32,
            ),
            width: geometry.viewport.width,
            height: (SETTINGS_WORLD_SHIFT_HERO_HEIGHT * self.scale) as u32,
        }
    }

    // ------------------------=
    // FUNC: settings_row_geometry
    // DESC: Returns one summary row and its inline detail well after applying the shared scroll offset.
    // ------------------=
    pub fn settings_row_geometry(
        self,
        state: SettingsWindowState,
        index: usize,
    ) -> SettingsRowGeometry {
        self.settings_row_geometry_for_section(state, index, usize::MAX)
    }

    // ------------------------=
    // FUNC: settings_row_geometry_for_section
    // DESC: Maps an authored Settings row into the live resizable viewport while retaining disclosure and scrolling behavior.
    // ------------------=
    pub fn settings_row_geometry_for_section(
        self,
        state: SettingsWindowState,
        index: usize,
        section: usize,
    ) -> SettingsRowGeometry {
        if section < 11 {
            use crate::ui::installer_template::InstallerTemplateRole;
            if let (Some(console), Some(row)) = (
                crate::ui::settings_template::element(section, InstallerTemplateRole::Console),
                crate::ui::settings_template::role_at(
                    section,
                    InstallerTemplateRole::Metadata,
                    index,
                ),
            ) {
                let window = self.settings_window_geometry_for_section(state, section);
                let stacked = section == 1 && window.viewport.width < (800 * self.scale) as u32
                    && self.settings_has_paired_cards(section);
                let outer = window.window;
                let map_x = |value: u16| {
                    outer.x.max(0) as usize
                        + value.saturating_sub(console.frame.x) as usize * outer.width as usize
                            / console.frame.width.max(1) as usize
                };
                let map_y = |value: u16| {
                    outer.y.max(0) as usize
                        + value.saturating_sub(console.frame.y) as usize * outer.height as usize
                            / console.frame.height.max(1) as usize
                };
                let detail_height = state
                    .expanded_row
                    .map(|expanded| settings_detail_height(expanded, section) * self.scale)
                    .unwrap_or(0);
                let prior_detail = usize::from(state.expanded_row.is_some_and(|expanded| {
                    crate::ui::settings_template::role_at(section, InstallerTemplateRole::Metadata, expanded)
                        .is_some_and(|previous| if stacked { expanded < index } else { previous.frame.y < row.frame.y })
                })) * (detail_height + 8 * self.scale);
                let hero_offset = usize::from(section == 1)
                    * (SETTINGS_WORLD_SHIFT_HERO_HEIGHT + 14)
                    * self.scale;
                let first=crate::ui::settings_template::role_at(section,InstallerTemplateRole::Metadata,0).unwrap_or(row);
                let first_top=map_y(first.frame.y);
                let row_top=first_top.max(window.viewport.y.max(0) as usize) + if stacked { index*88*self.scale } else { usize::from(row.frame.y.saturating_sub(first.frame.y))*800*self.scale/1000 };
                let summary_top = row_top as i32 + hero_offset as i32 + prior_detail as i32
                    - (state.scroll_offset.min(window.maximum_scroll) * self.scale) as i32;
                let mut summary = rect(
                    map_x(row.frame.x),
                    summary_top.max(0) as usize,
                    row.frame.width as usize * outer.width as usize
                        / console.frame.width.max(1) as usize,
                    row.frame.height as usize * 800*self.scale/1000,
                );
                summary.y = summary_top;
                if stacked {
                    summary.x = window.viewport.x + (24 * self.scale) as i32;
                    summary.width = window.viewport.width.saturating_sub((24 * self.scale) as u32);
                }
                summary.width = summary.width.min(window.viewport.right().saturating_sub(summary.x).max(0) as u32);
                return SettingsRowGeometry {
                    summary,
                    detail: Rect {
                        x: summary.x,
                        y: summary.bottom().saturating_add((4 * self.scale) as i32),
                        width: summary.width,
                        height: if state.expanded_row == Some(index) {
                            detail_height as u32
                        } else {
                            0
                        },
                    },
                };
            }
        }
        let window = self.settings_window_geometry_for_section(state, section);
        let prior_detail = state
            .expanded_row
            .filter(|expanded| *expanded < index)
            .map(|i| settings_detail_height(i, section))
            .unwrap_or(0);
        let summary_top = window.viewport.y + ((index * 58 + prior_detail) * self.scale) as i32
            - (state.scroll_offset.min(window.maximum_scroll) * self.scale) as i32;
        let detail_height = if state.expanded_row == Some(index) {
            settings_detail_height(index, section) * self.scale
        } else {
            0
        };
        SettingsRowGeometry {
            summary: Rect {
                x: window.viewport.x,
                y: summary_top,
                width: window.viewport.width,
                height: (46 * self.scale) as u32,
            },
            detail: Rect {
                x: window.viewport.x,
                y: summary_top.saturating_add((50 * self.scale) as i32),
                width: window.viewport.width,
                height: detail_height as u32,
            },
        }
    }

    // ------------------------=
    // FUNC: settings_reveal_scroll
    // DESC: Computes the native bounded scroll that reveals an expanded detail well for runtime interaction and Studio selection.
    // ------------------=
    pub fn settings_reveal_scroll(self, mut state: SettingsWindowState, section: usize) -> usize {
        state.scroll_offset = 0;
        let window = self.settings_window_geometry_for_section(state, section);
        state.expanded_row.map(|row| {
            (self.settings_row_geometry_for_section(state, row, section).detail.bottom()
                .saturating_sub(window.viewport.bottom()).max(0) as usize)
                .div_ceil(self.scale.max(1)).min(window.maximum_scroll)
        }).unwrap_or(0)
    }

    // ------------------------=
    // FUNC: settings_action_geometry
    // DESC: Resolves an authored detail-local action once for painting, pointer hit testing and Studio geometry export.
    // ------------------=
    pub fn settings_action_geometry(
        self,
        state: SettingsWindowState,
        section: usize,
        index: usize,
    ) -> Option<SettingsActionGeometry> {
        let action = crate::ui::installer_template::settings_action_for_row(section, index)?;
        let parent = self.settings_row_geometry_for_section(state, index, section).detail;
        let viewport = self.settings_window_geometry_for_section(state, section).viewport;
        let element = crate::ui::settings_template::row_action(section, index);
        let bounds = if let Some(element) = element {
            let frame = element.frame;
            Rect {
                x: parent.x + (u32::from(frame.x) * parent.width / 1000) as i32,
                y: parent.y + (u32::from(frame.y) * parent.height / 1000) as i32,
                width: u32::from(frame.width) * parent.width / 1000,
                height: u32::from(frame.height) * parent.height / 1000,
            }
        } else {
            // Version 6/7 generations retain their original geometry until Studio migrates them.
            Rect {
                x: parent.x + (UI_GUTTER * self.scale) as i32,
                y: parent.bottom().saturating_sub(((UI_COMPACT_ACTION_HEIGHT + 10) * self.scale) as i32),
                width: (240 * self.scale).min((parent.width as usize).saturating_sub(UI_GUTTER * 2 * self.scale)) as u32,
                height: (UI_COMPACT_ACTION_HEIGHT * self.scale) as u32,
            }
        };
        let row_hidden = crate::ui::settings_template::role_at(section,
            crate::ui::installer_template::InstallerTemplateRole::Metadata, index)
            .is_some_and(|parent| parent.hidden || parent.opacity == 0);
        let visible = state.expanded_row == Some(index) && index < state.row_count.clamp(1, 8)
            && !row_hidden && !element.is_some_and(|child| child.hidden || child.opacity == 0);
        Some(SettingsActionGeometry {
            action, element, parent_row_index: index, parent, bounds,
            clip: parent.intersection(viewport), visible,
        })
    }

    // ------------------------=
    // FUNC: settings_row_child_geometry
    // DESC: Resolves authored descriptions, detail surfaces and native-value-owned slider geometry for painting, input and exact Studio inverse transforms.
    // ------------------=
    pub fn settings_row_child_geometry(self, state: SettingsWindowState, section: usize,
        index: usize, role: crate::ui::installer_template::InstallerTemplateRole,
        value: u8, maximum: u8) -> Option<SettingsChildGeometry> {
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        if !(34..=38).contains(&(role as u8)) { return None; }
        let element = crate::ui::settings_template::row_child(section, index, role)?;
        let row = self.settings_row_geometry_for_section(state, index, section);
        let viewport = self.settings_window_geometry_for_section(state, section).viewport;
        let summary = role == Role::SettingsSummaryDescription;
        let mut parent = if summary { row.summary } else { row.detail };
        let mut track_visible = true;
        if role == Role::SettingsSliderThumb {
            let track = self.settings_row_child_geometry(state, section, index, Role::SettingsSliderTrack, value, maximum)?;
            let thumb_width = u32::from(element.frame.width) * track.bounds.width / 1000;
            parent.x = track.bounds.x + (track.bounds.width.saturating_sub(thumb_width)
                * u32::from(value.min(maximum)) / u32::from(maximum.max(1))) as i32;
            parent.width = track.bounds.width;
            track_visible = track.visible;
        }
        let frame = element.frame;
        let bounds = Rect {
            x: parent.x + (u32::from(frame.x) * parent.width / 1000) as i32,
            y: parent.y + (u32::from(frame.y) * parent.height / 1000) as i32,
            width: u32::from(frame.width) * parent.width / 1000,
            height: u32::from(frame.height) * parent.height / 1000,
        };
        let row_hidden = crate::ui::settings_template::role_at(section, Role::Metadata, index)
            .is_some_and(|parent| parent.hidden || parent.opacity == 0);
        let visible = (summary || state.expanded_row == Some(index))
            && index < state.row_count.clamp(1, 8) && !row_hidden
            && !element.hidden && element.opacity > 0 && track_visible
            && bounds.width > 0 && bounds.height > 0;
        Some(SettingsChildGeometry { element, parent_row_index: index, parent, bounds,
            clip: (if summary { row.summary } else { row.detail }).intersection(viewport), visible })
    }

    // ------------------------=
    // FUNC: settings_choice_item
    // DESC: Uses one anchored item rectangle for the native list painter and pointer dispatch.
    // ------------------=
    pub fn settings_choice_item(self,state:SettingsWindowState,section:usize,row:usize,index:usize)->Rect {
        let detail=self.settings_row_geometry_for_section(state,row,section).detail;
        let field=self.settings_field_bounds(state,section,row);
        let height=(crate::ui::controls::choices::ITEM_HEIGHT*self.scale) as u32;
        Rect{x:field.x,width:field.width,y:detail.y+(index as i32)*(height as i32),height}
    }

    // ------------------------=
    // FUNC: settings_field_bounds
    // DESC: Anchors the field to the authored trailing edge and keeps its design size when the window grows.
    // ------------------=
    pub fn settings_field_bounds(self,state:SettingsWindowState,section:usize,row:usize)->Rect {
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        let summary=self.settings_row_geometry_for_section(state,row,section).summary;
        let area=self.settings_row_element_geometry(state,section,row,Role::SettingsRowValue)
            .unwrap_or(crate::ui::settings_cards::content(summary,self.scale).value);
        let element=crate::ui::settings_template::role_at(section,Role::SettingsRowValue,row);
        let width=element.map_or(320,|e|u32::from(e.frame.width)*1280/1000+16)*self.scale as u32;
        let width=width.min(summary.width.saturating_sub((120*self.scale) as u32));
        let height=(36*self.scale as u32).min(summary.height);
        let reserve=if section==0 && row==0 {height+8*self.scale as u32}else{0};
        Rect{x:area.right()+(8*self.scale)as i32-width as i32,y:summary.y+(summary.height-height)as i32/2,width:width.saturating_sub(reserve),height}
    }
    // ------------------------=
    // FUNC: machine_save_bounds
    // DESC: Anchors the circular save action beside its field for both painting and hit testing.
    // ------------------=
    pub fn machine_save_bounds(self,state:SettingsWindowState)->Rect {
        let field=self.settings_field_bounds(state,0,0);
        Rect{x:field.right()+(8*self.scale)as i32,width:field.height,..field}
    }
    // ------------------------=
    // FUNC: settings_row_element_geometry
    // DESC: Carries an authored row child with its summary through expansion and scrolling, preserving Studio offsets.
    // ------------------=
    pub fn settings_row_element_geometry(
        self,
        state: SettingsWindowState,
        section: usize,
        index: usize,
        role: crate::ui::installer_template::InstallerTemplateRole,
    ) -> Option<Rect> {
        let row = self
            .settings_row_geometry_for_section(state, index, section)
            .summary;
        let mut child = self.authored_settings_rect(state, section, role, index)?;
        let anchor = self.authored_settings_rect(
            state,
            section,
            crate::ui::installer_template::InstallerTemplateRole::Metadata,
            index,
        )?;
        if section == 1 && self.settings_has_paired_cards(section)
            && self.settings_window_geometry_for_section(state, section).viewport.width < (800*self.scale) as u32 {
            child.x = row.x + ((child.x-anchor.x) as i64 * row.width as i64 / anchor.width.max(1) as i64) as i32;
            child.width = (child.width as u64 * row.width as u64 / anchor.width.max(1) as u64) as u32;
        } else {
            child.x += row.x - anchor.x;
        }
        let row_frame=crate::ui::settings_template::role_at(section,crate::ui::installer_template::InstallerTemplateRole::Metadata,index)?.frame;
        let frame=crate::ui::settings_template::role_at(section,role,index)?.frame;
        child.y=row.y+(i32::from(frame.y)-i32::from(row_frame.y))*800*self.scale as i32/1000;
        child.height=u32::from(frame.height)*800*self.scale as u32/1000;
        Some(child)
    }

    // ------------------------=
    // FUNC: settings_section_geometry
    // DESC: Fits all Settings sections inside the navigation viewport while preserving generous icon and pointer space.
    // ------------------=
    pub fn settings_section_geometry(self, state: SettingsWindowState, index: usize) -> Rect {
        self.settings_section_geometry_for_section(state, index, usize::MAX)
    }

    // ------------------------=
    // FUNC: navigator_contents
    // DESC: Shares the authored directory viewport between selection, scrolling, OS and Studio.
    // ------------------=
    pub fn navigator_contents(self, window: Rect) -> Rect {
        let sidebar = window.width * 27 / 100;
        let top = (NAVIGATOR_TOOL_Y + 38) as u32 * self.scale as u32;
        let fallback = Rect { x: window.x + sidebar as i32, y: window.y + top as i32,
            width: window.width - sidebar, height: window.height.saturating_sub(top + 58 * self.scale as u32) };
        super::app_scene::geometry(b"files.main.contents", window, self.scale, fallback)
    }

    // ------------------------=
    // FUNC: navigator_history_button
    // DESC: Resolves the history and parent controls for both drawing and pointer input.
    // ------------------=
    pub fn navigator_history_button(self, window: Rect, index: usize) -> Rect {
        let key = [b"files.main.back".as_slice(), b"files.main.forward", b"files.main.up"][index];
        let scale = self.scale as i32;
        let fallback = Rect {
            x: window.x + (7 + index as i32 * 28) * scale,
            y: window.y + (NAVIGATOR_TOOL_Y as i32 + 4) * scale,
            width: (26 * scale) as u32,
            height: (30 * scale) as u32,
        };
        super::app_scene::geometry(key, window, self.scale, fallback)
    }

    // ------------------------=
    // FUNC: navigator_field
    // DESC: Resolves editable location and view buttons for both pointer dispatch and painting.
    // ------------------=
    pub fn navigator_field(self, window:Rect,index:usize)->Rect {
        let scale=self.scale;
        let width=window.width as usize;
        let (key,x,w)=match index {
            0=>(b"files.main.location".as_slice(),100*scale,width.saturating_sub(250*scale)),
            1=>(b"files.main.list".as_slice(),width.saturating_sub(100*scale),42*scale),
            _=>(b"files.main.grid".as_slice(),width.saturating_sub(54*scale),42*scale),
        };
        let fallback=Rect{x:window.x+x as i32,y:window.y+((NAVIGATOR_TOOL_Y+5)*scale) as i32,width:w as u32,height:(28*scale) as u32};
        super::app_scene::geometry(key,window,scale,fallback)
    }

    // ------------------------=
    // FUNC: navigator_sidebar_row
    // DESC: Shares padded, density-aware sidebar paint and hit bounds while keeping device rows inside short windows.
    // ------------------=
    pub fn navigator_sidebar_row(self, window: Rect, index: usize) -> Rect {
        let step = ((window.height as usize).saturating_sub((138 + NAVIGATOR_MENU) * self.scale) / 12)
            .clamp(20 * self.scale, 32 * self.scale);
        let fallback=rect(
            window.x.max(0) as usize + 16 * self.scale,
            window.y.max(0) as usize + (106 + NAVIGATOR_MENU) * self.scale + index * step,
            (window.width as usize * 27 / 100).saturating_sub(32 * self.scale),
            step.saturating_sub(4 * self.scale),
        );
        let keys:[&[u8];12]=[b"files.main.home",b"files.main.personal",b"files.main.documents",b"files.main.downloads",
            b"files.main.pictures",b"files.main.music",b"files.main.videos",b"files.main.projects",b"files.main.trash",b"",b"files.main.devices",b"files.main.storage"];
        match keys.get(index) {
            Some(key) if !key.is_empty()=>super::app_scene::geometry(key,window,self.scale,fallback),
            _=>fallback,
        }
    }

    // ------------------------=
    // FUNC: settings_section_geometry_for_section
    // DESC: Maps one navigation item from the currently displayed WYSIWYG Settings section.
    // ------------------=
    pub fn settings_section_geometry_for_section(
        self,
        state: SettingsWindowState,
        index: usize,
        section: usize,
    ) -> Rect {
        if let (Some(console), Some(item)) = (
            crate::ui::settings_template::element(
                section.min(10),
                crate::ui::installer_template::InstallerTemplateRole::Console,
            )
            .filter(|_| section < 11),
            crate::ui::settings_template::role_at(
                section.min(10),
                crate::ui::installer_template::InstallerTemplateRole::SettingsNavigationItem,
                index.min(10),
            ),
        ) {
            let window = self
                .settings_window_geometry_for_section(state, section.min(10))
                .window;
            return rect(
                window.x.max(0) as usize
                    + item.frame.x.saturating_sub(console.frame.x) as usize * window.width as usize
                        / console.frame.width.max(1) as usize,
                window.y.max(0) as usize
                    + item.frame.y.saturating_sub(console.frame.y) as usize
                        * window.height as usize
                        / console.frame.height.max(1) as usize,
                item.frame.width as usize * window.width as usize
                    / console.frame.width.max(1) as usize,
                item.frame.height as usize * window.height as usize
                    / console.frame.height.max(1) as usize,
            );
        }
        let geometry = self.settings_window_geometry(state);
        let navigation = geometry.navigation;
        let inset = 10 * self.scale;
        let usable_height = (navigation.height as usize).saturating_sub(inset * 2);
        let row_height = (usable_height / 11).min(43 * self.scale).max(1);
        rect(
            navigation.x.max(0) as usize + inset,
            navigation.y.max(0) as usize + inset + index.min(10) * row_height,
            (navigation.width as usize).saturating_sub(inset * 2),
            row_height,
        )
    }

    // ------------------------=
    // FUNC: settings_target
    // DESC: Resolves Settings navigation, accordion, scrolling, chrome, and resize affordances from shared geometry.
    // ------------------=
    pub fn settings_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<SettingsTarget> {
        self.settings_target_for_section(normalized_x, normalized_y, state, usize::MAX)
    }

    // ------------------------=
    // FUNC: settings_target_for_section
    // DESC: Hit-tests Settings chrome and overflow using the active section's intrinsic content height.
    // ------------------=
    pub fn settings_target_for_section(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        section: usize,
    ) -> Option<SettingsTarget> {
        let point = self.point(normalized_x, normalized_y);
        let geometry = self.settings_window_geometry_for_section(state, section);
        let controls = crate::ui::app_launcher::window_controls::bounds(
            geometry.window,
            geometry.title.height,
            self.scale,
        );
        if let Some(index) = crate::ui::app_launcher::window_controls::hit(controls, point) {
            return Some(SettingsTarget::WindowControl(index));
        }
        if !state.maximized {
            if let Some(handle) = native_window_resize_target(geometry.window, point, self.scale) {
                return Some(SettingsTarget::Resize(handle));
            }
        }
        if geometry.title.contains(point) {
            return Some(SettingsTarget::Title);
        }
        for index in 0..11usize {
            if self
                .settings_section_geometry_for_section(state, index, section)
                .contains(point)
            {
                return Some(SettingsTarget::Section(index));
            }
        }
        let scroll_hit = rect(
            geometry
                .scrollbar_track
                .x
                .saturating_sub((5 * self.scale) as i32)
                .max(0) as usize,
            geometry.scrollbar_track.y.max(0) as usize,
            geometry.scrollbar_track.width as usize + 10 * self.scale,
            geometry.scrollbar_track.height as usize,
        );
        if geometry.maximum_scroll > 0
            && scrollbar_thumb_contains(geometry.scrollbar_thumb, point, self.scale)
        {
            return Some(SettingsTarget::ScrollThumb);
        }
        if geometry.maximum_scroll > 0 && scroll_hit.contains(point) {
            return Some(SettingsTarget::ScrollPage(
                point.y >= geometry.scrollbar_thumb.y,
            ));
        }
        if !geometry.viewport.contains(point) {
            return None;
        }
        if section == 1
            && self
                .settings_world_shift_hero_geometry(state)
                .contains(point)
        {
            return Some(SettingsTarget::WorldShiftHero);
        }
        for index in 0..state.row_count.clamp(1, 8) {
            let row = self.settings_row_geometry_for_section(state, index, section);
            if row.summary.contains(point) {
                if section==0 && index==0 && self.machine_save_bounds(state).contains(point) {return Some(SettingsTarget::SaveMachineName);}
                return Some(SettingsTarget::ContentRow(index));
            }
            if state.expanded_row == Some(index) && row.detail.contains(point) {
                if let Some(action) = self.settings_action_geometry(state, section, index) {
                    if action.hit(point) { return Some(SettingsTarget::ExpandedAction); }
                    continue;
                }
                let action = rect(
                    row.detail.x.max(0) as usize + UI_GUTTER * self.scale,
                    row.detail
                        .bottom()
                        .saturating_sub(((UI_COMPACT_ACTION_HEIGHT + 10) * self.scale) as i32)
                        .max(0) as usize,
                    (240 * self.scale).min(
                        (row.detail.width as usize).saturating_sub(UI_GUTTER * 2 * self.scale),
                    ),
                    UI_COMPACT_ACTION_HEIGHT * self.scale,
                );
                let has_action = section == usize::MAX
                    || matches!((section, index), (1, 0) | (8, 0..=7));
                if has_action && action.contains(point) {
                    return Some(SettingsTarget::ExpandedAction);
                }
            }
        }
        None
    }

    // ------------------------=
    // FUNC: network_settings_geometry
    // DESC: Derives a bounded responsive network editor with page navigation and non-overlapping controls.
    // ------------------=
    pub fn network_settings_geometry(self, state: SettingsWindowState) -> NetworkSettingsGeometry {
        self.paged_settings_geometry(state, 7, SETTINGS_NETWORK_SECTION)
    }

    // ------------------------=
    // FUNC: node_settings_geometry
    // DESC: Derives the five-page Nodes and Mesh dashboard with label-safe wrapped tabs.
    // ------------------=
    pub fn node_settings_geometry(self, state: SettingsWindowState) -> NetworkSettingsGeometry {
        self.paged_settings_geometry(state, 5, SETTINGS_NODE_SECTION)
    }

    // ------------------------=
    // FUNC: authored_settings_rect
    // DESC: Maps one Studio-authored Settings layer into the current resizable window.
    // ------------------=
    pub fn authored_settings_rect(
        self,
        state: SettingsWindowState,
        section: usize,
        role: crate::ui::installer_template::InstallerTemplateRole,
        ordinal: usize,
    ) -> Option<Rect> {
        let console = crate::ui::settings_template::element(
            section,
            crate::ui::installer_template::InstallerTemplateRole::Console,
        )?;
        let element = crate::ui::settings_template::role_at(section, role, ordinal)?;
        let window = self
            .settings_window_geometry_for_section(state, section)
            .window;
        Some(self.map_settings_layer(section,window,element.frame,console.frame))
    }

    // ------------------------=
    // FUNC: settings_element_geometry
    // DESC: Exposes actual native layer bounds for Studio selection overlays, including enforced row minimums, scrolling and authored semantic child offsets.
    // ------------------=
    pub fn settings_element_geometry(self,state:SettingsWindowState,section:usize,id:[u8;16])->Option<Rect> {
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        let (element,ordinal)=crate::ui::settings_template::element_identity(section,id)?;
        let window=self.settings_window_geometry_for_section(state,section);
        if element.role == Role::SettingsRowAction as u8 {
            let (_, row) = crate::ui::settings_template::element_identity(section, element.parent_id)?;
            let resolved = self.settings_action_geometry(state, section, row)?;
            return (resolved.parent.height > 0).then_some(resolved.bounds);
        }
        if (34..=38).contains(&element.role) {
            let (_, row) = crate::ui::settings_template::element_identity(section, element.parent_id)?;
            let role = match element.role { 34 => Role::SettingsSummaryDescription, 35 => Role::SettingsDetailDescription,
                36 => Role::SettingsDetailSurface, 37 => Role::SettingsSliderTrack, _ => Role::SettingsSliderThumb };
            // The native authoring snapshot starts at the same 15-minute timeout as its renderer.
            let resolved = self.settings_row_child_geometry(state, section, row, role, 14, 119)?;
            return (resolved.parent.height > 0).then_some(resolved.bounds);
        }
        if element.role==Role::Console as u8{return Some(window.window);}
        if element.role==Role::Masthead as u8{return Some(window.title);}
        if element.role==Role::SectionLabel as u8{return Some(window.navigation);}
        if element.role==Role::Content as u8{return Some(window.content);}
        if matches!(section,SETTINGS_NETWORK_SECTION|SETTINGS_NODE_SECTION) {
            let dashboard=if section==SETTINGS_NETWORK_SECTION {self.network_settings_geometry(state)}else{self.node_settings_geometry(state)};
            if element.role==Role::SettingsTab as u8{return dashboard.tabs.get(ordinal).copied();}
            if element.role==Role::SettingsSummaryCard as u8{return Some(dashboard.summary);}
            if element.role==Role::SettingsMainCard as u8{return Some(dashboard.main);}
            if matches!(element.role,24|29){return Some(dashboard.sidebar);}
            if element.role==Role::Metadata as u8{return dashboard.controls.get(ordinal).copied();}
        }
        if element.role==Role::Metadata as u8{return Some(self.settings_row_geometry_for_section(state,ordinal,section).summary);}
        for role in [Role::SettingsRowLabel,Role::SettingsRowValue,Role::SettingsDisclosure] {
            if element.role==role as u8{return self.settings_row_element_geometry(state,section,ordinal,role);}
        }
        if matches!(element.role,22|23|25) {
            let row=self.settings_section_geometry_for_section(state,ordinal,section);
            if element.role==Role::SettingsNavigationItem as u8{return Some(row);}
            return self.authored_settings_rect(state,section,if element.role==23{Role::SettingsNavigationIcon}else{Role::SettingsNavigationLabel},ordinal);
        }
        if !matches!(element.role,0|4|5|6|24){return None;}
        let console=crate::ui::settings_template::element(section,Role::Console)?;
        let outer=window.window;
        Some(Rect{x:outer.x+(element.frame.x.saturating_sub(console.frame.x)as u32*outer.width/console.frame.width.max(1)as u32)as i32,
            y:outer.y+(element.frame.y.saturating_sub(console.frame.y)as u32*outer.height/console.frame.height.max(1)as u32)as i32,
            width:element.frame.width as u32*outer.width/console.frame.width.max(1)as u32,
            height:element.frame.height as u32*outer.height/console.frame.height.max(1)as u32})
    }

    // ------------------------=
    // FUNC: paged_settings_geometry
    // DESC: Builds one readable scrolling dashboard with wrapped tabs and fixed-height action cards.
    // ------------------=
    fn paged_settings_geometry(
        self,
        state: SettingsWindowState,
        page_count: usize,
        section: usize,
    ) -> NetworkSettingsGeometry {
        let window = self.settings_window_geometry_for_section(state, section);
        let content = window.content;
        let gap = 12 * self.scale;
        let node_panel = section == SETTINGS_NODE_SECTION;
        let top = window.viewport.y.max(0) as usize;
        let left = content.x.max(0) as usize;
        let width = content.width as usize;
        let tab_gap = 12 * self.scale;
        let minimum_tab_width = if node_panel { 184 } else { 112 } * self.scale;
        let columns =
            ((width + tab_gap) / (minimum_tab_width + tab_gap)).clamp(1, page_count.max(1));
        let tab_width = width.saturating_sub(tab_gap * columns.saturating_sub(1)) / columns;
        let tab_height = 44 * self.scale;
        let tab_rows = (page_count + columns - 1) / columns;
        let mut tabs = [rect(0, 0, 0, 0); 7];
        for (index, tab) in tabs.iter_mut().take(page_count).enumerate() {
            let row = index / columns;
            let column = index % columns;
            *tab = rect(
                left + column * (tab_width + tab_gap),
                top + row * (tab_height + tab_gap),
                tab_width,
                tab_height,
            );
        }
        let summary_top =
            top + tab_rows * tab_height + tab_rows.saturating_sub(1) * tab_gap + 12 * self.scale;
        let summary_height = 104 * self.scale;
        let body_top = summary_top + summary_height + gap;
        let preferred_body_height = 620 * self.scale;
        // Never compress controls to fit a short window: overflow is scrollable.
        let body_height = preferred_body_height;
        let stacked = width < 840 * self.scale;
        let main_width = if stacked { width } else { width * 68 / 100 };
        let main = rect(
            left,
            body_top,
            main_width.saturating_sub(if stacked { 0 } else { gap / 2 }),
            body_height,
        );
        let sidebar = rect(
            if stacked {
                left
            } else {
                left + main_width + gap / 2
            },
            if stacked {
                body_top + body_height + gap
            } else {
                body_top
            },
            if stacked {
                width
            } else {
                width.saturating_sub(main_width + gap / 2)
            },
            body_height,
        );
        let control_gap = 12 * self.scale;
        let control_height = if node_panel {
            80 * self.scale
        } else {
            64 * self.scale
        };
        let mut controls = [rect(0, 0, 0, 0); 6];
        for (index, control) in controls.iter_mut().enumerate() {
            *control = rect(
                main.x.max(0) as usize + 12 * self.scale,
                main.y.max(0) as usize + 12 * self.scale + index * (control_height + control_gap),
                (main.width as usize).saturating_sub(24 * self.scale),
                control_height,
            );
        }
        // Studio supplies materials and copy; the responsive kit supplies bounds.
        // Scaling its fixed-height rows independently from native typography was
        // the cause of overlapping labels and summary text at normal resolutions.
        let mut summary = rect(left, summary_top, width, summary_height);
        let mut main = main;
        let mut sidebar = sidebar;
        let scroll = (state.scroll_offset.min(window.maximum_scroll) * self.scale) as i32;
        for tab in tabs.iter_mut() {
            tab.y = tab.y.saturating_sub(scroll);
        }
        summary.y = summary.y.saturating_sub(scroll);
        main.y = main.y.saturating_sub(scroll);
        sidebar.y = sidebar.y.saturating_sub(scroll);
        for control in controls.iter_mut() {
            control.y = control.y.saturating_sub(scroll);
        }
        NetworkSettingsGeometry {
            tabs,
            summary,
            main,
            sidebar,
            controls,
        }
    }

    // ------------------------=
    // FUNC: network_settings_target
    // DESC: Resolves network editor page tabs and page-local controls from shared geometry.
    // ------------------=
    pub fn network_settings_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<NetworkSettingsTarget> {
        self.paged_settings_target(
            normalized_x,
            normalized_y,
            state,
            7,
            SETTINGS_NETWORK_SECTION,
        )
    }

    // ------------------------=
    // FUNC: node_settings_target
    // DESC: Resolves Nodes and Mesh tabs and controls from the five-page dashboard geometry.
    // ------------------=
    pub fn node_settings_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<NetworkSettingsTarget> {
        self.paged_settings_target(normalized_x, normalized_y, state, 5, SETTINGS_NODE_SECTION)
    }

    // ------------------------=
    // FUNC: paged_settings_target
    // DESC: Hit-tests visible dashboard tabs and controls inside the clipped Settings viewport.
    // ------------------=
    fn paged_settings_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        page_count: usize,
        section: usize,
    ) -> Option<NetworkSettingsTarget> {
        let point = self.point(normalized_x, normalized_y);
        if !self
            .settings_window_geometry_for_section(state, section)
            .viewport
            .contains(point)
        {
            return None;
        }
        let geometry = self.paged_settings_geometry(state, page_count, section);
        if let Some(index) = geometry
            .tabs
            .iter()
            .take(page_count)
            .position(|card| card.contains(point))
        {
            return Some(NetworkSettingsTarget::Page(index));
        }
        geometry
            .controls
            .iter()
            .position(|card| card.contains(point))
            .map(NetworkSettingsTarget::Control)
    }

    // ------------------------=
    // FUNC: network_profile_target
    // DESC: Resolves a pointer to one visible page control for compatibility with existing UI harnesses.
    // ------------------=
    pub fn network_profile_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<usize> {
        let point = self.point(normalized_x, normalized_y);
        self.network_settings_geometry(state)
            .controls
            .iter()
            .position(|card| card.contains(point))
    }

    // ------------------------=
    // FUNC: settings_scroll_offset_for_thumb
    // DESC: Converts a dragged scrollbar thumb position into a bounded logical content offset.
    // ------------------=
    pub fn settings_scroll_offset_for_thumb(
        self,
        normalized_y: i32,
        state: SettingsWindowState,
        grab_offset: i32,
    ) -> usize {
        self.settings_scroll_offset_for_thumb_in_section(
            normalized_y,
            state,
            grab_offset,
            usize::MAX,
        )
    }

    // ------------------------=
    // FUNC: settings_scroll_offset_for_thumb_in_section
    // DESC: Converts a Settings thumb drag using the active section's intrinsic overflow range.
    // ------------------=
    pub fn settings_scroll_offset_for_thumb_in_section(
        self,
        normalized_y: i32,
        state: SettingsWindowState,
        grab_offset: i32,
        section: usize,
    ) -> usize {
        let geometry = self.settings_window_geometry_for_section(state, section);
        if geometry.maximum_scroll == 0 {
            return 0;
        }
        let pointer_y = self.height as i32 * normalized_y.clamp(0, 1000) / 1000;
        let travel = geometry
            .scrollbar_track
            .height
            .saturating_sub(geometry.scrollbar_thumb.height)
            .max(1);
        let thumb_y = pointer_y
            .saturating_sub(grab_offset)
            .saturating_sub(geometry.scrollbar_track.y)
            .clamp(0, travel as i32) as usize;
        thumb_y.saturating_mul(geometry.maximum_scroll) / travel as usize
    }

    // ------------------------=
    // FUNC: settings_icon_theme_target
    // DESC: Hit-tests every installed icon-family preview card inside the Icon Set detail well.
    // ------------------=
    pub fn settings_icon_theme_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<u8> {
        if state.expanded_row != Some(1) {
            return None;
        }
        let point = self.point(normalized_x, normalized_y);
        let row = self.settings_row_geometry_for_section(state, 1, 1);
        let theme_count = super::icon_theme::ICON_THEME_COUNT as usize;
        let preview_gap = row.detail.width as usize / theme_count;
        for theme in 0..theme_count {
            if rect(
                row.detail.x.max(0) as usize + theme * preview_gap + 4 * self.scale,
                row.detail.y.max(0) as usize + 8 * self.scale,
                preview_gap.saturating_sub(8 * self.scale),
                (row.detail.height as usize).saturating_sub(16 * self.scale),
            )
            .contains(point)
            {
                return Some(theme as u8);
            }
        }
        None
    }

    // ------------------------=
    // FUNC: settings_accent_geometry
    // DESC: Returns the inline HSV picker geometry owned by the expanded Accent row.
    // ------------------=
    pub fn settings_accent_geometry(self, state: SettingsWindowState) -> SettingsAccentGeometry {
        self.settings_color_geometry(state, 3)
    }

    // ------------------------=
    // FUNC: settings_primary_geometry
    // DESC: Returns the inline HSV picker geometry owned by the expanded Primary row.
    // ------------------=
    pub fn settings_primary_geometry(self, state: SettingsWindowState) -> SettingsAccentGeometry {
        self.settings_color_geometry(state, 2)
    }

    // ------------------------=
    // FUNC: settings_color_geometry
    // DESC: Derives shared inline HSV geometry for one expanded color row.
    // ------------------=
    fn settings_color_geometry(
        self,
        state: SettingsWindowState,
        index: usize,
    ) -> SettingsAccentGeometry {
        let row = self.settings_row_geometry_for_section(state, index, 1);
        let hue_width = 24 * self.scale;
        let gap = 14 * self.scale;
        SettingsAccentGeometry {
            spectrum: rect(
                row.detail.x.max(0) as usize + 12 * self.scale,
                row.detail.y.max(0) as usize + 12 * self.scale,
                (row.detail.width as usize).saturating_sub(hue_width + gap + 24 * self.scale),
                78 * self.scale,
            ),
            hue: rect(
                row.detail
                    .right()
                    .saturating_sub((hue_width + 12 * self.scale) as i32)
                    .max(0) as usize,
                row.detail.y.max(0) as usize + 12 * self.scale,
                hue_width,
                78 * self.scale,
            ),
        }
    }

    // ------------------------=
    // FUNC: settings_accent_target
    // DESC: Maps a pointer position to typed HSV picker coordinates without using rendered text.
    // ------------------=
    pub fn settings_accent_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<SettingsAccentTarget> {
        self.settings_color_target(normalized_x, normalized_y, state, 3)
    }

    // ------------------------=
    // FUNC: settings_primary_target
    // DESC: Maps a pointer position in the Primary picker to typed HSV coordinates.
    // ------------------=
    pub fn settings_primary_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
    ) -> Option<SettingsAccentTarget> {
        self.settings_color_target(normalized_x, normalized_y, state, 2)
    }

    // ------------------------=
    // FUNC: settings_effect_slider_geometry
    // DESC: Returns the shared inline track and thumb geometry for an expanded opacity or blur row.
    // ------------------=
    pub fn settings_effect_slider_geometry(
        self,
        state: SettingsWindowState,
        index: usize,
        value: u8,
        maximum: u8,
    ) -> SettingsSliderGeometry {
        self.settings_effect_slider_geometry_for_section(state, index, value, maximum, usize::MAX)
    }

    // ------------------------=
    // FUNC: settings_effect_slider_geometry_for_section
    // DESC: Returns slider geometry aligned to the active section's authored WYSIWYG row.
    // ------------------=
    pub fn settings_effect_slider_geometry_for_section(
        self,
        state: SettingsWindowState,
        index: usize,
        value: u8,
        maximum: u8,
        section: usize,
    ) -> SettingsSliderGeometry {
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        if let (Some(track), Some(thumb)) = (
            self.settings_row_child_geometry(state, section, index, Role::SettingsSliderTrack, value, maximum),
            self.settings_row_child_geometry(state, section, index, Role::SettingsSliderThumb, value, maximum)) {
            return SettingsSliderGeometry { track: track.bounds, thumb: thumb.bounds };
        }
        let row = self.settings_row_geometry_for_section(state, index, section);
        let track = rect(
            row.detail.x.max(0) as usize + 22 * self.scale,
            row.detail.y.max(0) as usize + 35 * self.scale,
            (row.detail.width as usize).saturating_sub(44 * self.scale),
            8 * self.scale,
        );
        let thumb_size = 20 * self.scale;
        let travel = (track.width as usize).saturating_sub(thumb_size);
        let thumb_left = track.x.max(0) as usize
            + travel.saturating_mul(value.min(maximum) as usize) / maximum.max(1) as usize;
        SettingsSliderGeometry {
            track,
            thumb: rect(
                thumb_left,
                track.y.saturating_sub((6 * self.scale) as i32).max(0) as usize,
                thumb_size,
                thumb_size,
            ),
        }
    }

    // ------------------------=
    // FUNC: settings_effect_slider_target
    // DESC: Hit-tests an opacity or blur track and returns its bounded typed value.
    // ------------------=
    pub fn settings_effect_slider_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
    ) -> Option<u8> {
        if !matches!(index, 4 | 5) {
            return None;
        }
        self.settings_slider_target(normalized_x, normalized_y, state, index, maximum)
    }

    // ------------------------=
    // FUNC: settings_slider_target
    // DESC: Hit-tests a requested expanded Settings slider and returns its bounded typed value.
    // ------------------=
    pub fn settings_slider_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
    ) -> Option<u8> {
        self.settings_slider_target_for_section(
            normalized_x,
            normalized_y,
            state,
            index,
            maximum,
            usize::MAX,
        )
    }

    // ------------------------=
    // FUNC: settings_slider_target_for_section
    // DESC: Hit-tests a Settings slider against the active section's authored row geometry.
    // ------------------=
    pub fn settings_slider_target_for_section(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
        section: usize,
    ) -> Option<u8> {
        if state.expanded_row != Some(index) {
            return None;
        }
        if index >= state.row_count.clamp(1, 8) || crate::ui::settings_template::role_at(section,
            crate::ui::installer_template::InstallerTemplateRole::Metadata, index)
            .is_some_and(|row| row.hidden || row.opacity == 0) { return None; }
        let point = self.point(normalized_x, normalized_y);
        let geometry =
            self.settings_effect_slider_geometry_for_section(state, index, 0, maximum, section);
        let row = self.settings_row_geometry_for_section(state, index, section);
        let viewport = self.settings_window_geometry_for_section(state, section).viewport;
        use crate::ui::installer_template::InstallerTemplateRole as Role;
        for role in [Role::SettingsSliderTrack, Role::SettingsSliderThumb] {
            if self.settings_row_child_geometry(state, section, index, role, 0, maximum)
                .is_some_and(|child| !child.visible) { return None; }
        }
        if !row.detail.contains(point) || !viewport.contains(point)
            || point.x < geometry.track.x || point.x >= geometry.track.right()
            || point.y < geometry.thumb.y
            || point.y >= geometry.thumb.bottom()
        {
            return None;
        }
        Some(self.settings_slider_drag_value_for_section(
            normalized_x,
            state,
            index,
            maximum,
            section,
        ))
    }

    // ------------------------=
    // FUNC: settings_effect_slider_drag_value
    // DESC: Converts captured horizontal pointer motion into a bounded typed slider value.
    // ------------------=
    pub fn settings_effect_slider_drag_value(
        self,
        normalized_x: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
    ) -> u8 {
        self.settings_slider_drag_value(normalized_x, state, index, maximum)
    }

    // ------------------------=
    // FUNC: settings_slider_drag_value
    // DESC: Converts captured horizontal pointer motion for any expanded Settings slider into a bounded value.
    // ------------------=
    pub fn settings_slider_drag_value(
        self,
        normalized_x: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
    ) -> u8 {
        self.settings_slider_drag_value_for_section(normalized_x, state, index, maximum, usize::MAX)
    }

    // ------------------------=
    // FUNC: settings_slider_drag_value_for_section
    // DESC: Converts pointer motion using a Settings section's authored slider placement.
    // ------------------=
    pub fn settings_slider_drag_value_for_section(
        self,
        normalized_x: i32,
        state: SettingsWindowState,
        index: usize,
        maximum: u8,
        section: usize,
    ) -> u8 {
        let point = self.point(normalized_x, 0);
        let geometry =
            self.settings_effect_slider_geometry_for_section(state, index, 0, maximum, section);
        let half_thumb = geometry.thumb.width / 2;
        let start = geometry.track.x + half_thumb as i32;
        let travel = geometry
            .track
            .width
            .saturating_sub(geometry.thumb.width)
            .max(1);
        let offset = point.x.saturating_sub(start).clamp(0, travel as i32) as u32;
        ((offset.saturating_mul(maximum as u32) + travel / 2) / travel).min(maximum as u32) as u8
    }

    // ------------------------=
    // FUNC: settings_color_target
    // DESC: Maps one color row pointer position to typed HSV picker coordinates.
    // ------------------=
    fn settings_color_target(
        self,
        normalized_x: i32,
        normalized_y: i32,
        state: SettingsWindowState,
        index: usize,
    ) -> Option<SettingsAccentTarget> {
        if state.expanded_row != Some(index) {
            return None;
        }
        let point = self.point(normalized_x, normalized_y);
        if !self
            .settings_window_geometry_for_section(state, 1)
            .viewport
            .contains(point)
        {
            return None;
        }
        let geometry = self.settings_color_geometry(state, index);
        if geometry.spectrum.contains(point) {
            let x = point.x.saturating_sub(geometry.spectrum.x) as u32;
            let y = point.y.saturating_sub(geometry.spectrum.y) as u32;
            let width = geometry.spectrum.width.saturating_sub(1).max(1);
            let height = geometry.spectrum.height.saturating_sub(1).max(1);
            return Some(SettingsAccentTarget::Spectrum {
                saturation: (x.saturating_mul(255) / width).min(255) as u8,
                value: 255u8.saturating_sub((y.saturating_mul(255) / height).min(255) as u8),
            });
        }
        if geometry.hue.contains(point) {
            let y = point.y.saturating_sub(geometry.hue.y) as u32;
            let height = geometry.hue.height.saturating_sub(1).max(1);
            return Some(SettingsAccentTarget::Hue(
                (y.saturating_mul(359) / height).min(359) as u16,
            ));
        }
        None
    }
}

// ------------------------=
// FUNC: settings_detail_height
// DESC: Returns the logical inline well height needed by each Settings row's real controls or explanation.
// ------------------=
fn settings_detail_height(index: usize, section: usize) -> usize {
    let options=crate::ui::controls::choices::count(section,index);
    if options>0 {return options*crate::ui::controls::choices::ITEM_HEIGHT;}
    if crate::ui::installer_template::settings_action_for_row(section, index).is_some() {
        return 128;
    }
    if section == 1 && index == 6 {
        return 488;
    }
    if section == 5 && index == 2 {
        return 620;
    }
    if section == 1 && index == 7 {
        return 400;
    }
    if section == 8 {
        return 144;
    }
    match index {
        1 => 108,
        2 | 3 => 112,
        4 | 5 => 78,
        _ => 112,
    }
}

// ------------------------=
// FUNC: native_window_resize_target
// DESC: Resolves four corner grips plus left, right, and bottom resize borders without making the top edge resizable.
// ------------------=
pub fn native_window_resize_target(window: Rect, point: Point, scale: usize) -> Option<usize> {
    let grip = (18 * scale.max(1)) as i32;
    let halo = (6 * scale.max(1)) as i32;
    let corner_size = (grip + halo * 2).max(1) as u32;
    for (handle, x, y) in [
        (0usize, window.x - halo, window.y - halo),
        (1, window.right() - grip - halo, window.y - halo),
        (2, window.x - halo, window.bottom() - grip - halo),
        (
            3,
            window.right() - grip - halo,
            window.bottom() - grip - halo,
        ),
    ] {
        if (Rect {
            x,
            y,
            width: corner_size,
            height: corner_size,
        })
        .contains(point)
        {
            return Some(handle);
        }
    }
    let side_top = window.y + grip;
    let side_height = window.height.saturating_sub((grip * 2).max(0) as u32);
    for (handle, x) in [(5usize, window.x - halo), (6, window.right() - halo)] {
        if (Rect {
            x,
            y: side_top,
            width: (halo * 2 + 1) as u32,
            height: side_height,
        })
        .contains(point)
        {
            return Some(handle);
        }
    }
    let bottom_left = window.x + grip;
    let bottom_width = window.width.saturating_sub((grip * 2).max(0) as u32);
    if (Rect {
        x: bottom_left,
        y: window.bottom() - halo,
        width: bottom_width,
        height: (halo * 2 + 1) as u32,
    })
    .contains(point)
    {
        return Some(4);
    }
    None
}

// ------------------------=
// FUNC: resize_home_window
// DESC: Applies shared border resizing while preserving minimum size and the visible work area.
// ------------------=
pub fn resize_home_window(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    corner: usize,
    pointer_x: i32,
    pointer_y: i32,
) -> (i32, i32, i32, i32) {
    resize_native_window(x, y, width, height, corner, pointer_x, pointer_y, 300, 260)
}

// ------------------------=
// FUNC: resize_native_window
// DESC: Applies corner, side, or bottom-edge resizing while preserving the minimum usable area.
// ------------------=
pub fn resize_native_window(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    corner: usize,
    pointer_x: i32,
    pointer_y: i32,
    minimum_width: i32,
    minimum_height: i32,
) -> (i32, i32, i32, i32) {
    let right = x.saturating_add(width);
    let bottom = y.saturating_add(height);
    let (next_x, next_width) = if matches!(corner, 0 | 2 | 5) {
        let next_x = pointer_x.clamp(0, right.saturating_sub(minimum_width));
        (next_x, right.saturating_sub(next_x))
    } else if matches!(corner, 1 | 3 | 6) {
        (
            x,
            pointer_x
                .saturating_sub(x)
                .clamp(minimum_width, 1000i32.saturating_sub(x)),
        )
    } else {
        (x, width)
    };
    let (next_y, next_height) = if matches!(corner, 0 | 1) {
        let next_y = pointer_y.clamp(50, bottom.saturating_sub(minimum_height));
        (next_y, bottom.saturating_sub(next_y))
    } else if matches!(corner, 2 | 3 | 4) {
        (
            y,
            pointer_y
                .saturating_sub(y)
                .clamp(minimum_height, 920i32.saturating_sub(y)),
        )
    } else {
        (y, height)
    };
    (next_x, next_y, next_width, next_height)
}

// ------------------------=
// FUNC: movable_window_position
// DESC: Allows a bounded desktop-edge overhang while preserving enough visible chrome to recover the window.
// ------------------=
pub fn movable_window_position(
    requested_x: i32,
    requested_y: i32,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let visible_chrome = width.clamp(1, 72);
    let bottom_overhang = height.saturating_sub(140).clamp(0, 120);
    let minimum_x = visible_chrome.saturating_sub(width);
    let maximum_x = 1000i32.saturating_sub(visible_chrome);
    let maximum_y = 920i32
        .saturating_sub(height)
        .saturating_add(bottom_overhang);
    (
        requested_x.clamp(minimum_x.min(0), maximum_x.max(0)),
        requested_y.clamp(50, maximum_y.max(50)),
    )
}

// ------------------------=
// FUNC: signed_rect
// DESC: Constructs desktop geometry that may extend beyond the visible horizontal workspace.
// ------------------=
fn signed_rect(left: i32, top: i32, width: usize, height: usize) -> Rect {
    Rect {
        x: left,
        y: top,
        width: width.min(u32::MAX as usize) as u32,
        height: height.min(u32::MAX as usize) as u32,
    }
}

// ------------------------=
// FUNC: rect
// DESC: Constructs a safely bounded rectangle from framebuffer layout values.
// ------------------=
fn rect(left: usize, top: usize, width: usize, height: usize) -> Rect {
    Rect {
        x: left.min(i32::MAX as usize) as i32,
        y: top.min(i32::MAX as usize) as i32,
        width: width.min(u32::MAX as usize) as u32,
        height: height.min(u32::MAX as usize) as u32,
    }
}
