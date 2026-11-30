use super::DisplayDevice;
use crate::ui::{geometry::Rect,system_layout::SystemLayout};
impl DisplayDevice {
    // ------------------------=
    // FUNC: navigator_chrome
    // DESC: Paints the same live navigation, location and sidebar controls in Studio and File Navigator.
    // ------------------=
    pub(super) fn navigator_chrome(&mut self, window:Rect, scale:usize, window_maximized:bool,
        home_location:usize, menu:Option<usize>, navigation:[bool;3], location_editing:bool,
        selected_text:bool, path:Option<&[u8]>, navigator_list_view:bool) {
        let (browser_left,browser_top,browser_width,browser_height)=(window.x.max(0) as usize,window.y.max(0) as usize,window.width as usize,window.height as usize);
        let layout=SystemLayout::new(self.width,self.height);
        let (header_r, header_g, header_b) =
            self.active_accent_surface(crate::ui::skin::AccentSurface::Header);
        let (selection_r, selection_g, selection_b) =
            self.active_accent_surface(crate::ui::skin::AccentSurface::Selection);
        use crate::ui::system_layout::{NAVIGATOR_TITLE, NAVIGATOR_MENU, NAVIGATOR_MENUS, NAVIGATOR_TOOL_Y};
        let title_h = NAVIGATOR_TITLE * scale;
        self.fill_rect_alpha(
            browser_left,
            browser_top,
            browser_width,
            title_h,
            header_r,
            header_g,
            header_b,
            225,
        );
        let title_center_y = browser_top + title_h / 2;
        self.app_label(
            crate::ui::geometry::Rect {
                x: (browser_left + 14 * scale) as i32,
                y: title_center_y.saturating_sub(12 * scale) as i32,
                width: (140 * scale) as u32,
                height: (24 * scale) as u32,
            },
            crate::ui::app_design::title(0, b"File Navigator"),
            (226, 237, 245), true, scale,
        );
        let menu_top = browser_top + title_h;
        self.fill_rect_alpha(browser_left, menu_top, browser_width, NAVIGATOR_MENU * scale,
            header_r, header_g, header_b, 215);
        for (index, &(label, _, _)) in NAVIGATOR_MENUS.iter().enumerate() {
            let anchor=layout.navigator_menu_anchor(window,index);
            let selected = menu == Some(index+1);
            let key: &[u8] = [b"files.main.file".as_slice(), b"files.main.performance", b"files.main.view", b"files.main.navigate", b"files.main.help"][index];
            if let Some(style) = crate::ui::app_scene::appearance(key) {
                if style.surface != 0 || selected { self.app_button_surface(anchor,style.surface==1,if selected {255}else{0},false,scale); }
                self.authored_caption(anchor,&style,label,(221,233,241),16,scale,true);
                continue;
            }
            if selected {
                self.fill_rounded_rect_alpha(
                    anchor.x.max(0) as usize,
                    anchor.y.max(0) as usize + 3*scale,
                    anchor.width as usize,
                    anchor.height.saturating_sub(6*scale as u32) as usize,
                    6 * scale,
                    selection_r,
                    selection_g,
                    selection_b,
                    190,
                );
            }
            self.app_text(
                anchor.x.max(0) as usize + 4*scale,
                anchor.y.max(0) as usize + 4*scale,
                label,
                (221, 233, 241), false, scale,
            );
        }
        for (index,control) in crate::ui::app_launcher::window_controls::bounds(
            crate::ui::geometry::Rect{x:browser_left as i32,y:browser_top as i32,width:browser_width as u32,height:browser_height as u32},
            title_h as u32,scale).into_iter().enumerate() {
            self.window_control(
                control.x.max(0) as usize,
                control.y.max(0) as usize,
                control.width as usize,
                index,
                window_maximized,
            );
        }
        let tool_top = browser_top + NAVIGATOR_TOOL_Y * scale;
        self.fill_rect_alpha(
            browser_left,
            tool_top,
            browser_width,
            38 * scale,
            4,
            15,
            27,
            216,
        );
        for (index, role) in [45usize, 46, 47].iter().enumerate() {
            let enabled = navigation[index];
            let bounds = layout.navigator_history_button(window, index);
            let center_x = bounds.x + bounds.width as i32 / 2;
            let center_y = bounds.y + bounds.height as i32 / 2;
            if !self.themed_icon(
                center_x.max(0) as usize,
                center_y.max(0) as usize,
                *role,
                18 * scale,
            ) {
                let color = if enabled {
                    (184, 224, 245)
                } else {
                    (66, 91, 109)
                };
                if index == 2 {
                    self.icon_line(
                        center_x - 5 * scale as i32,
                        center_y,
                        center_x,
                        center_y - 5 * scale as i32,
                        color,
                        18 * scale,
                    );
                    self.icon_line(
                        center_x,
                        center_y - 5 * scale as i32,
                        center_x + 5 * scale as i32,
                        center_y,
                        color,
                        18 * scale,
                    );
                } else {
                    let direction = if index == 0 { -1 } else { 1 };
                    self.icon_line(
                        center_x,
                        center_y - 5 * scale as i32,
                        center_x + direction * 5 * scale as i32,
                        center_y,
                        color,
                        18 * scale,
                    );
                    self.icon_line(
                        center_x + direction * 5 * scale as i32,
                        center_y,
                        center_x,
                        center_y + 5 * scale as i32,
                        color,
                        18 * scale,
                    );
                }
            }
        }
        let location_rect = layout.navigator_field(window, 0);
        self.app_input_surface(location_rect,location_editing,scale);
        let location_text=crate::ui::geometry::Rect{x:location_rect.x+14*scale as i32,
            width:location_rect.width.saturating_sub(28*scale as u32),..location_rect};
        let location_names: [&[u8]; 9] = [
            b"/home/default",
            b"/home/default",
            b"/home/default/documents",
            b"/home/default/downloads",
            b"/home/default/pictures",
            b"/home/default/media",
            b"/home/default/media",
            b"/home/default/projects",
            b"/trash",
        ];
        if location_editing && selected_text {
            self.fill_rect_alpha(location_rect.x.max(0) as usize+12*scale,location_rect.y.max(0) as usize+2*scale,
                location_rect.width.saturating_sub(24*scale as u32) as usize,location_rect.height.saturating_sub(4*scale as u32) as usize,20,90,140,220);
        }
        self.app_label(location_text,path.unwrap_or(location_names[home_location.min(8)]),(193,211,224),false,scale);
        if location_editing {self.app_field_caret(location_text,path.unwrap_or(b""),2,scale);}
        for (index,label) in [b"List".as_slice(), b"Grid"].iter().enumerate() {
            let r = layout.navigator_field(window,index+1);
            let selected = (index==0)==navigator_list_view;
            let key: &[u8] = if index == 0 { b"files.main.list" } else { b"files.main.grid" };
            if let Some(style) = crate::ui::app_scene::appearance(key) {
                self.app_button_surface(r,if style.surface == 0 {selected} else {style.surface == 1},if selected {255}else{0},false,scale);
                self.authored_caption(r,&style,label,(226,237,245),16,scale,true);
            } else {
                self.app_button(r,label,selected,scale);
            }
        }
        let sidebar_w = browser_width * 27 / 100;
        self.fill_rect_alpha(
            browser_left,
            tool_top + 38 * scale,
            sidebar_w,
            browser_height.saturating_sub(NAVIGATOR_TOOL_Y * scale + 38 * scale),
            5,
            18,
            31,
            216,
        );
        if scale == 1 {
            self.app_text(browser_left + 14, tool_top + 51, b"FAVORITES", (90, 191, 230), true, 1);
        } else {
            self.ui_text_strong(
                browser_left + 14 * scale,
                tool_top + 51 * scale,
                b"FAVORITES",
                90, 191, 230, 1,
            );
        }
        for (index, item) in [
            b"Home".as_slice(),
            b"Personal Space",
            b"Documents",
            b"Downloads",
            b"Pictures",
            b"Music",
            b"Videos",
            b"Projects",
            b"Trash",
            b"",
            b"DEVICES",
            b"Infinity Storage",
            b"",
        ]
        .iter()
        .enumerate()
        {
            let row = crate::ui::system_layout::SystemLayout::new(self.width, self.height)
                .navigator_sidebar_row(crate::ui::geometry::Rect {x: browser_left as i32, y: browser_top as i32,
                    width: browser_width as u32, height: browser_height as u32}, index);
            let item_y = row.y.max(0) as usize + (row.height as usize).saturating_sub(20*scale)/2;
            let key: &[u8] = [b"files.main.home".as_slice(), b"files.main.personal", b"files.main.documents", b"files.main.downloads",
                b"files.main.pictures", b"files.main.music", b"files.main.videos", b"files.main.projects", b"files.main.trash",
                b"", b"", b"files.main.storage", b""][index];
            let style = crate::ui::app_scene::appearance(key);
            if let Some(surface) = style.as_ref().map(|s|s.surface).filter(|s|*s != 0) {
                self.app_button_surface(row,surface==1,if index==home_location {255}else{0},false,scale);
            } else if index == home_location {
                self.fill_rect_alpha(
                    row.x.max(0) as usize,
                    row.y.max(0) as usize,
                    row.width as usize,
                    row.height as usize,
                    selection_r,
                    selection_g,
                    selection_b,
                    218,
                );
            }
            if !item.is_empty() && index != 10 {
                let role = [0,1,4,5,6,7,8,9,10,2,2,12,13][index];
                self.themed_icon(row.x.max(0) as usize + 10*scale,
                    row.y.max(0) as usize + row.height as usize/2, role,
                    (20*scale).min(row.height as usize));
            }
            if let Some(style) = style {
                let indent = 32*scale;
                let bounds = Rect { x: row.x + indent as i32, width:row.width.saturating_sub(indent as u32), ..row };
                self.authored_caption(bounds,&style,item,(204,224,236),16,scale,false);
                continue;
            }
            if scale == 1 {
                self.app_text(row.x.max(0) as usize + (if index == 10 { 0 } else { 32 }), item_y, item,
                    (if index == 10 { 90 } else { 204 }, if index == 10 { 191 } else { 224 }, 236),
                    index == 10, 1);
            } else {
                self.ui_text_weighted(
                    row.x.max(0) as usize + (if index == 10 { 0 } else { 32 }) * scale,
                    item_y,
                    item,
                    if index == 10 { 90 } else { 204 }, if index == 10 { 191 } else { 224 }, 236,
                    1, index == 10,
                );
            }
        }
    }

    // ------------------------=
    // FUNC: navigator_columns
    // DESC: Draws the directory list headings at the current cell positions.
    // ------------------=
    pub(super) fn navigator_columns(&mut self,grid_x:usize,grid_y:usize,gap:usize,scale:usize) {
            self.app_text(
                grid_x,
                grid_y.saturating_sub(30 * scale),
                b"NAME",
                (132,180,207), true, scale,
            );
            self.app_text(
                grid_x + gap * 2,
                grid_y.saturating_sub(30 * scale),
                b"KIND",
                (132,180,207), true, scale,
            );
            self.app_text(
                grid_x + gap * 3,
                grid_y.saturating_sub(30 * scale),
                b"SIZE",
                (132,180,207), true, scale,
            );
    }

    // ------------------------=
    // FUNC: navigator_item
    // DESC: Paints one live directory item or its Studio preview using the same selected and rename states.
    // ------------------=
    pub(super) fn navigator_item(&mut self,grid_x:usize,grid_y:usize,gap:usize,tile_step:usize,
        width:usize,scale:usize,navigator_list_view:bool,index:usize,visible_index:usize,selected:bool,
        is_renaming:bool,icon_role:usize,name:&[u8],kind_name:&[u8],size:&[u8]) {
        let (selection_r,selection_g,selection_b)=self.active_accent_surface(crate::ui::skin::AccentSurface::Selection);
            let column = index % 4;
            let row = (visible_index) / 4;
            if navigator_list_view {
                let row_y = grid_y + (visible_index) * 34 * scale;
                self.fill_rect_alpha(
                    grid_x.saturating_sub(18 * scale),
                    row_y.saturating_sub(7 * scale),
                    width.saturating_sub(48 * scale),
                    30 * scale,
                    8,
                    28,
                    44,
                    if index % 2 == 0 { 170 } else { 105 },
                );
                if selected {
                    self.fill_rounded_rect_alpha(
                        grid_x.saturating_sub(18 * scale),
                        row_y.saturating_sub(7 * scale),
                        width.saturating_sub(48 * scale),
                        30 * scale,
                        6 * scale,
                        selection_r,
                        selection_g,
                        selection_b,
                        190,
                    );
                }
                let _ = self.themed_icon(grid_x, row_y + 7 * scale, icon_role, 22 * scale);
                self.app_label(crate::ui::geometry::Rect {
                    x: (grid_x + 22 * scale) as i32, y: row_y.saturating_sub(4 * scale) as i32,
                    width: (gap * 2).saturating_sub(34 * scale) as u32, height: (26 * scale) as u32,
                }, name, (215,229,238), false, scale);
                if is_renaming {
                    self.app_field_caret(crate::ui::geometry::Rect {
                        x:(grid_x+22*scale) as i32,y:row_y.saturating_sub(4*scale) as i32,
                        width:(gap*2).saturating_sub(34*scale) as u32,height:(26*scale) as u32,
                    },name,2,scale);
                }
                self.app_label(crate::ui::geometry::Rect {
                    x: (grid_x + gap * 2) as i32, y: row_y.saturating_sub(4 * scale) as i32,
                    width: gap.saturating_sub(12 * scale) as u32, height: (26 * scale) as u32,
                }, kind_name, (164,190,205), false, scale);
                self.app_label(crate::ui::geometry::Rect {
                    x: (grid_x + gap * 3) as i32, y: row_y.saturating_sub(4 * scale) as i32,
                    width: gap.saturating_sub(12 * scale) as u32, height: (26 * scale) as u32,
                }, size, (164,190,205), false, scale);
            } else {
                let center_x = grid_x + column * gap;
                let center_y = grid_y + row * tile_step;
                if selected {
                    self.fill_rounded_rect_alpha(
                        center_x.saturating_sub(6 * scale),
                        center_y.saturating_sub(8 * scale),
                        gap.max(44 * scale),
                        tile_step.max(54 * scale),
                        8 * scale,
                        selection_r,
                        selection_g,
                        selection_b,
                        190,
                    );
                }
                let _ = self.themed_icon(center_x, center_y, icon_role, 52 * scale);
                self.ui_text_centered(
                    center_x.saturating_sub(gap / 2),
                    gap,
                    center_y + 34 * scale,
                    name,
                    215,
                    229,
                    238,
                    1,
                );
                if is_renaming {
                    let name_width = self.ui_text_width(name, 1);
                    self.text_field_caret(
                        center_x.saturating_sub(name_width / 2),
                        center_y + 28 * scale,
                        28 * scale,
                        name,
                        true,
                        2,
                    );
                }
            }
    }
}
