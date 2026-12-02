//! Native editor window composed from shared menu and viewport geometry.
use super::app_style::{CYAN, MUTED, TEXT};
use crate::ui::{
    editor_chrome::{Layout, Menu, CODE_INSET},
    editor_tools::{self, Field, Token},
    geometry::Rect,
};
// ------------------------=
// FUNC: decimal
// DESC: Formats a bounded status number without allocation.
// ------------------=
pub(super) fn decimal(mut value: usize, out: &mut [u8; 20]) -> &[u8] {
    let mut i = out.len();
    loop {
        i -= 1;
        out[i] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    &out[i..]
}
impl super::DisplayDevice {
    // ------------------------=
    // FUNC: editor_terminal
    // DESC: Paints the native dock from real shell output with bounded text, crisp kit controls and a focused input caret.
    // ------------------=
    fn editor_terminal(&mut self,layout:Layout,s:usize) {
        use crate::ui::editor_chrome::terminal;
        let parent_clip=self.render_clip;
        let area=Rect{height:(layout.status.y-layout.body.y).max(0)as u32,..layout.body};
        let appearance=crate::ui::editor_tools::preferences::current();
        let cell=crate::ui::editor_tools::preferences::Preferences{size:3,..appearance}.cell()*s;
        let g=terminal::layout(area,s,cell);
        let state=terminal::read();let count=state.visual_count(state.viewport_columns);
        let background=appearance.color(0);let foreground=appearance.color(4);let border=(33,58,85);
        self.fill_rect(g.panel.x.max(0) as usize,g.panel.y.max(0) as usize,g.panel.width as usize,g.panel.height as usize,background.0,background.1,background.2);
        self.fill_rect(g.header.x.max(0) as usize,g.header.y.max(0) as usize,g.header.width as usize,s,border.0,border.1,border.2);
        if state.preferences.open {
            self.fill_rounded_rect_alpha((g.header.x+g.header.width as i32/2-16*s as i32).max(0)as usize,g.header.y.max(0)as usize,32*s,2*s,s,94,166,214,220);
        }
        self.app_disclosure(Rect{x:g.toggle.x+8*s as i32,width:18*s as u32,..g.toggle},state.preferences.open,MUTED,s);
        self.app_label(Rect{x:g.toggle.x+32*s as i32,width:g.toggle.width.saturating_sub(32*s as u32),..g.toggle},b"Terminal",MUTED,false,s);
        for (rect,label,enabled) in [(g.run,b"Run".as_slice(),!state.running),(g.stop,b"Stop",state.running),(g.restart,b"Restart",true)] {
            if enabled { self.app_button_surface(rect,false,0,false,s); }
            else { self.app_card(rect,(11,18,32),border,s); }
            self.app_label(Rect{x:rect.x+10*s as i32,width:rect.width.saturating_sub(12*s as u32),..rect},label,if enabled{TEXT}else{MUTED},false,s);
        }
        if !state.preferences.open{return;}
        // Terminal rows keep their kit density independently of source-code zoom.
        crate::ui::editor_tools::preferences::publish(crate::ui::editor_tools::preferences::Preferences{size:3,..appearance});
        self.intersect_render_clip(g.output.x.max(0)as usize,g.output.y.max(0)as usize,g.output.width as usize,g.output.height as usize);
        let rows=g.rows(s);let start=count.saturating_sub(rows).saturating_sub(state.scroll);
        let path=crate::ui::editor_tools::current();
        for index in 0..rows {
            let Some((row,from,to))=state.visual_line(start+index,state.viewport_columns)else{break;};
            let text=&state.lines[row][..state.lengths[row]];
            let color=if terminal::diagnostic(text,&path.path[..path.path_len]).is_some(){CYAN}else{foreground};
            for (column,&byte) in text[from..to].iter().enumerate(){
                self.editor_glyph(g.output.x.max(0)as usize+column*cell,g.output.y.max(0)as usize+index*18*s,byte,s,color);
            }
        }
        self.render_clip=parent_clip;
        if count>rows {
            self.fill_rounded_rect_alpha(g.track.x.max(0)as usize,g.track.y.max(0)as usize,g.track.width as usize,g.track.height as usize,2*s,21,39,56,255);
            self.fill_rounded_rect_alpha(g.thumb.x.max(0)as usize,g.thumb.y.max(0)as usize,g.thumb.width as usize,g.thumb.height as usize,2*s,94,166,214,255);
        }
        self.app_card(g.input,(15,27,46),if state.focused{CYAN}else{border},s);
        let visible=(g.input.width as usize).saturating_sub(28*s)/cell.max(1);
        let start=state.cursor.saturating_sub(visible.saturating_sub(1));
        self.intersect_render_clip((g.input.x+10*s as i32).max(0)as usize,g.input.y.max(0)as usize,g.input.width.saturating_sub(20*s as u32)as usize,g.input.height as usize);
        if state.input_length==0&&!state.focused {self.app_label(Rect{x:g.input.x+12*s as i32,..g.input},b"Enter a command or program input...",MUTED,false,s);}
        for(column,&byte)in state.input[start.min(state.input_length)..state.input_length].iter().take(visible).enumerate(){
            self.editor_glyph((g.input.x+12*s as i32).max(0)as usize+column*cell,(g.input.y+5*s as i32).max(0)as usize,byte,s,foreground);
        }
        if state.focused {self.fill_rect((g.input.x+12*s as i32).max(0)as usize+(state.cursor-start)*cell,(g.input.y+5*s as i32).max(0)as usize,s,18*s,CYAN.0,CYAN.1,CYAN.2);}
        self.render_clip=parent_clip;
        crate::ui::editor_tools::preferences::publish(appearance);
    }
    // ------------------------=
    // FUNC: editor_caret_blink
    // DESC: Repaints only the caret strip, retaining window chrome and all other document pixels.
    // ------------------=
    pub(super) fn editor_caret_blink(&mut self, g: Layout, input: &[u8], scroll: usize) {
        let view = editor_tools::current();
        for rect in g.caret_damage(input, view.cursor, scroll) {
            self.set_render_clip(
                rect.x.max(0) as usize,
                rect.y.max(0) as usize,
                rect.width as usize,
                rect.height as usize,
            );
            self.code_editor(g, input, scroll, g.scale);
        }
        self.clear_render_clip();
    }
    // ------------------------=
    // FUNC: editor_window
    // DESC: Renders the kit-aligned editor with menus, document identity and a reflowed code viewport.
    // ------------------=
    pub(super) fn editor_window(
        &mut self,
        window: crate::ui::system_layout::DesktopAppWindowGeometry,
        input: &[u8],
        scroll: usize,
        saved: bool,
        maximized: bool,
        s: usize,
    ) {
        let view = editor_tools::current();
        let g = Layout::new(
            window.window,
            s,
            crate::ui::app_assistant::read(2).expanded,
            view.field,
        );
        let w = g.window;
        self.editor_window_substrate(w, s);
        self.application_title(Rect { height: (48 * s) as u32, ..w }, 1,
            crate::ui::app_design::title(1, b"Text Editor"), s);
        for (i, r) in [window.minimize, window.maximize, window.close]
            .iter()
            .enumerate()
        {
            self.window_control(r.x.max(0) as usize,r.y.max(0) as usize,r.width as usize,i,maximized);
        }
        for (m, label) in [
            (Menu::File, b"File".as_slice()),
            (Menu::Edit, b"Edit"),
            (Menu::Selection, b"Selection"),
            (Menu::View, b"View"),
            (Menu::Help, b"Help"),
        ] {
            let r = g.menu_button(m);
            if view.menu == m {
                self.app_card(r, (20, 36, 56), (33, 58, 85), s);
            }
            self.app_label(
                Rect {
                    x: r.x + 8 * s as i32,
                    width: r.width.saturating_sub(16 * s as u32),
                    ..r
                },
                label,
                TEXT,
                false,
                s,
            );
        }
        let path_width=g.menu_bar.width.saturating_sub(if g.menu_bar.width>700*s as u32{608*s as u32}else{304*s as u32});
        if path_width >= 96 * s as u32 && view.path_len > 0 {
            let path=&view.path[..view.path_len];
            let mut short=[0u8;98];let mut skip=0;
            if self.app_text_width(path,false,s)>path_width as usize {
                let ellipsis=self.app_text_width(b"...",false,s);
                while skip<path.len()&&self.app_text_width(&path[skip..],false,s)+ellipsis>path_width as usize{skip+=1;}
            }
            let text=if skip>0{short[..3].copy_from_slice(b"...");short[3..3+path.len()-skip].copy_from_slice(&path[skip..]);&short[..3+path.len()-skip]}else{path};
            self.app_label(
                Rect {
                    x: g.menu_bar.x + 288 * s as i32,
                    y: g.menu_bar.y,
                    width: path_width,
                    height: g.menu_bar.height,
                },
                text,
                MUTED,
                false,
                s,
            );
        }
        if g.menu_bar.width > 700 * s as u32 {
            for (index, symbol, label) in [
                (2usize, b's', b"Save" as &[u8]),
            ] {
                let r = g.toolbar_action(index);
                self.app_symbol(
                    Rect {
                        x: r.x + 5 * s as i32,
                        width: 22 * s as u32,
                        ..r
                    },
                    symbol,
                    if index == 2 { CYAN } else { MUTED },
                    s,
                );
                self.app_label(
                    Rect {
                        x: r.x + 27 * s as i32,
                        width: r.width.saturating_sub(30 * s as u32),
                        ..r
                    },
                    label,
                    TEXT,
                    false,
                    s,
                );
            }
        }
        self.fill_rect(
            g.menu_bar.x as usize,
            g.menu_bar.bottom() as usize - 1,
            g.menu_bar.width as usize,
            1,
            33,
            58,
            85,
        );
        self.app_card(g.search, (16, 27, 58), (33, 58, 85), s);
        if view.field != Field::Find { self.app_label(Rect { x:g.search.x+12*s as i32, width:g.search.width.saturating_sub(24*s as u32), ..g.search },
            b"Find in document...", MUTED, false, s); }
        self.app_button(g.assistant, b"Ask this app", false, s);
        let name = if view.filename_len == 0 {
            b"Untitled".as_slice()
        } else {
            &view.filename[..view.filename_len]
        };
        let tab = g.document_tab();
        self.app_card(tab, (15, 27, 46), (33, 92, 124), s);
        self.app_symbol(
            Rect {
                x: tab.x + 6 * s as i32,
                width: 24 * s as u32,
                ..tab
            },
            b'd',
            MUTED,
            s,
        );
        self.app_symbol(g.tab_close(), b'x', MUTED, s);
        self.app_symbol(g.new_document(), b'+', MUTED, s);
        self.app_label(
            Rect {
                x: tab.x + 36 * s as i32,
                width: tab.width.saturating_sub(70 * s as u32),
                ..tab
            },
            name,
            TEXT,
            false,
            s,
        );
        if !saved {
            self.fill_rounded_rect_alpha(
                tab.x as usize + 7 * s,
                tab.y as usize + 27 * s,
                4 * s,
                4 * s,
                2 * s,
                34,
                211,
                238,
                255,
            );
        }
        self.app_label(
            Rect {
                x: tab.right() + 56 * s as i32,
                y: tab.y,
                width: g.document.width.saturating_sub(tab.width + 88 * s as u32),
                height: tab.height,
            },
            if !view.notice.is_empty() {
                view.notice
            } else if saved {
                b"Saved"
            } else {
                b"Unsaved changes"
            },
            MUTED,
            false,
            s,
        );
        if view.field != Field::None {
            self.app_card(g.field, (16, 27, 58),
                self.active_accent_surface(crate::ui::skin::AccentSurface::Focus), s);
            let label = match view.field {
                Field::Find => b"Find / Enter: next match".as_slice(),
                Field::ReplaceFind => b"Find / Tab: replacement",
                Field::ReplaceWith => b"Replace all / Enter: apply",
                Field::GoTo => b"Go to line",
                Field::Command => b"Command palette",
                _ => b"",
            };
            if view.field != Field::Find { self.app_label(
                Rect {
                    x: g.field.x + 12 * s as i32,
                    y: g.field.y,
                    width: g.field.width - 24 * s as u32,
                    height: 24 * s as u32,
                },
                label,
                MUTED,
                false,
                s,
            ); }
            let text_y = if view.field == Field::Find { 7 } else { 23 };
            let text = if view.field == Field::ReplaceWith {
                &view.replacement[..view.replacement_len]
            } else {
                &view.query[..view.query_len]
            };
            let mut start = 0;
            while start < text.len()
                && self.app_text_width(&text[start..], false, s) > g.field.width.saturating_sub(48 * s as u32) as usize
            {
                start += 1;
            }
            self.app_text(
                g.field.x as usize + 12 * s,
                g.field.y as usize + text_y * s,
                &text[start..],
                TEXT,
                false,
                s,
            );
            self.fill_rect(
                g.field.x as usize + 13 * s + self.app_text_width(&text[start..], false, s),
                g.field.y as usize + (text_y + 1) * s,
                s,
                17 * s,
                34,
                211,
                238,
            );
            self.app_button(g.field_close, b"x", false, s);
        }
        self.code_editor(g, input, scroll, s);
        self.editor_terminal(g,s);
        self.fill_rect(
            g.status.x as usize,
            g.status.y as usize,
            g.status.width as usize,
            1,
            33,
            58,
            85,
        );
        let mut n = [0; 20];
        let cursor = view.cursor.min(input.len());
        let line = input[..cursor].iter().filter(|b| **b == b'\n').count() + 1;
        let col = cursor
            - input[..cursor]
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |i| i + 1)
            + 1;
        self.app_text(
            g.status.x as usize + 16 * s,
            g.status.y as usize + 7 * s,
            b"Ln",
            MUTED,
            false,
            s,
        );
        self.app_text(
            g.status.x as usize + 38 * s,
            g.status.y as usize + 7 * s,
            decimal(line, &mut n),
            TEXT,
            false,
            s,
        );
        if g.status.width > 360 * s as u32 {
            self.app_text(
                g.status.x as usize + 86 * s,
                g.status.y as usize + 7 * s,
                b"Col",
                MUTED,
                false,
                s,
            );
            self.app_text(
                g.status.x as usize + 115 * s,
                g.status.y as usize + 7 * s,
                decimal(col, &mut n),
                TEXT,
                false,
                s,
            );
        }
        if g.status.width > 540 * s as u32 {
            self.app_text(
                g.status.x as usize + 176 * s,
                g.status.y as usize + 7 * s,
                b"Spaces: 4    ASCII    LF",
                MUTED,
                false,
                s,
            );
        }
        self.app_label(
            Rect {
                x: g.syntax.x + 12 * s as i32,
                width: g.syntax.width.saturating_sub(36 * s as u32),
                ..g.syntax
            },
            view.language.name(),
            CYAN,
            false,
            s,
        );
        self.app_label(
            Rect {
                x: g.syntax.right() - 22 * s as i32,
                width: 16 * s as u32,
                ..g.syntax
            },
            if view.menu == Menu::Syntax {
                b"^"
            } else {
                b"v"
            },
            CYAN,
            false,
            s,
        );
        self.window_assistant(2, w, s);
        if view.menu != Menu::None {
            self.editor_popup(g, s);
        }
    }
    // ------------------------=
    // FUNC: code_editor
    // DESC: Paints code and selection using the same reflowed monospace grid as navigation and hit testing.
    // ------------------=
    fn code_editor(&mut self, g: Layout, input: &[u8], scroll: usize, s: usize) {
        if input.is_empty() {
            use crate::ui::app_assistant as assistant;
            let view = editor_tools::current();
            let revision = assistant::fingerprint(input, view.cursor, view.selection)
                ^ assistant::fingerprint(&view.path[..view.path_len], 0, None);
            let panel = assistant::read(2);
            if let Some(draft) = panel.editor_draft(revision) {
                self.paint_editor_source(g, draft, usize::MAX, s, true);
                return;
            }
        }
        self.paint_editor_source(g, input, scroll, s, false);
    }

    // ------------------------=
    // FUNC: paint_editor_source
    // DESC: Draws document or provisional source in the same editor grid.
    // ------------------=
    fn paint_editor_source(&mut self, g: Layout, input: &[u8], scroll: usize, s: usize, draft: bool) {
        let view = editor_tools::current();
        let appearance = editor_tools::preferences::current();
        let cell = appearance.cell();
        let line_height = appearance.line();
        let background = appearance.color(0);
        let gutter = appearance.color(1);
        let active = appearance.color(2);
        let selection = appearance.color(3);
        let body = g.body;
        let x = body.x as usize;
        let y = body.y as usize;
        let clip = self.render_clip;
        self.intersect_render_clip(x, y, body.width as usize, body.height as usize);
        self.fill_rect(
            x,
            y,
            body.width as usize,
            body.height as usize,
            background.0,
            background.1,
            background.2,
        );
        self.fill_rect(
            x,
            y,
            76 * s,
            body.height as usize,
            gutter.0,
            gutter.1,
            gutter.2,
        );
        self.fill_rect(x + 76 * s, y, s, body.height as usize, 25, 43, 64);
        let columns = g.columns().max(1);
        let total = crate::ui::text_editor::visual_line_count(input, columns);
        let scroll = scroll.min(total.saturating_sub(g.rows().max(1)));
        let mut start = crate::ui::text_editor::visual_line_start(input, columns, scroll);
        let mut tokens = [Token::Text; crate::ui::text_editor::DOCUMENT_CAPACITY];
        editor_tools::highlight(input, view.language, &mut tokens);
        let mut logical = input[..start.min(input.len())]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
            + 1;
        for row in 0..g.rows() {
            if start > input.len() {
                break;
            }
            let line_y = y + (8 + row * line_height) * s;
            let end = input[start..]
                .iter()
                .position(|b| *b == b'\n')
                .map_or(input.len(), |i| start + i);
            let take = (end - start).min(columns);
            // Blink repaint has a one-pixel-wide clip. Skip untouched rows before
            // text measurement and glyph work, not just at framebuffer writes.
            if self
                .render_clip
                .is_some_and(|clip| line_y >= clip.bottom || line_y + line_height * s <= clip.top)
            {
                if take == columns {
                    start += take;
                } else if end == input.len() {
                    break;
                } else {
                    start = end + 1;
                    logical += 1;
                }
                continue;
            }
            if !draft && view.cursor >= start && view.cursor <= start + take {
                self.fill_rect(
                    x + 77 * s,
                    line_y,
                    body.width as usize - 77 * s,
                    line_height * s,
                    active.0,
                    active.1,
                    active.2,
                );
            }
            let mut n = [0; 20];
            let number = decimal(logical, &mut n);
            let width = number.len() * cell * s;
            for (column, byte) in number.iter().enumerate() {
                self.editor_glyph(x + 58 * s - width.min(56 * s) + column * cell * s,
                    line_y + 3 * s, *byte, s, appearance.color(8));
            }
            if let Some((a,b))=view.selection {
                let selected_start=a.max(start).min(start+take);
                let selected_end=b.min(start+take).max(selected_start);
                self.fill_rect(x+(CODE_INSET+(selected_start-start)*cell)*s,line_y,
                    (selected_end-selected_start)*cell*s,line_height*s,
                    selection.0,selection.1,selection.2);
            }
            for col in 0..take {
                let i = start + col;
                let cx = x + (CODE_INSET + col * cell) * s;
                let byte = if matches!(input[i], b'\t' | b'\r') {
                    b' '
                } else {
                    input[i]
                };
                let role = match tokens[i] {
                    Token::Keyword => 5,
                    Token::String => 6,
                    Token::Number => 7,
                    Token::Comment => 8,
                    _ => 4,
                };
                self.editor_glyph(cx, line_y + 3 * s, byte, s, appearance.color(role));
            }
            if let Some((visible, cursor)) = crate::ui::text_input::caret(4) {
                if !draft && visible && view.field == Field::None && cursor >= start && cursor <= start + take
                {
                    self.fill_rect(
                        x + (CODE_INSET + (cursor - start) * cell) * s,
                        line_y + 3 * s,
                        s,
                        (line_height - 4) * s,
                        appearance.color(4).0,
                        appearance.color(4).1,
                        appearance.color(4).2,
                    );
                }
            }
            if take == columns {
                start += take;
            } else if end == input.len() {
                break;
            } else {
                start = end + 1;
                logical += 1;
            }
        }
        let bar = g.scrollbar(total, scroll);
        if bar.maximum_scroll > 0 {
            self.fill_rounded_rect_alpha(
                bar.thumb.x as usize,
                bar.thumb.y as usize,
                bar.thumb.width as usize,
                bar.thumb.height as usize,
                3 * s,
                62,
                89,
                119,
                255,
            );
        }
        self.render_clip = clip;
    }
    // ------------------------=
    // FUNC: editor_popup
    // DESC: Paints compact executable menu rows, continuous scroll arrows, shortcut hints and the selected syntax mode.
    // ------------------=
    fn editor_popup(&mut self, g: Layout, s: usize) {
        let view = editor_tools::current();
        let p = g.popup(view.menu);
        self.app_dropdown_panel(p, s);
        let cap = g.menu_capacity();
        let window = crate::ui::app_menu::window(view.menu.count(), cap, view.menu_index);
        for i in window.first..window.first + window.visible {
            let item = view.menu.entry(i).unwrap();
            let r = g.menu_row(view.menu, i - window.first);
            if i == view.menu_index {
                self.app_dropdown_row(r, true, s);
            }
            let prefs = editor_tools::preferences::current();
            let selected = match item.command {
                crate::ui::editor_chrome::Command::Language(i) => {
                    editor_tools::LANGUAGES[i] == view.language
                }
                crate::ui::editor_chrome::Command::Scheme(i) => i == prefs.scheme as usize,
                crate::ui::editor_chrome::Command::Font(i) => i == prefs.font as usize,
                crate::ui::editor_chrome::Command::Size(i) => i == prefs.size as usize,
                _ => false,
            };
            self.app_menu_label(
                Rect {
                    x: r.x + 10 * s as i32,
                    width: 18 * s as u32,
                    ..r
                },
                if selected { b">" } else { b"" },
                CYAN,
                s,
            );
            let hint = self.app_menu_text_width(item.shortcut, s);
            self.app_menu_label(
                Rect {
                    x: r.x + 30 * s as i32,
                    width: r.width.saturating_sub((54 * s + hint) as u32),
                    ..r
                },
                item.label,
                TEXT,
                s,
            );
            self.app_menu_label(
                Rect {
                    x: r.right() - 12 * s as i32 - hint as i32,
                    width: hint as u32,
                    ..r
                },
                item.shortcut,
                MUTED,
                s,
            );
        }
        if window.overflow {
            let up = g.menu_scroll_row(view.menu, false);
            let down = g.menu_scroll_row(view.menu, true);
            self.app_symbol(up, b'^', if window.can_scroll_up { CYAN } else { MUTED }, s);
            self.app_symbol(down, b'v', if window.can_scroll_down { CYAN } else { MUTED }, s);
        }
    }
    // ------------------------=
    // FUNC: editor_glyph
    // DESC: Rasterizes the selected bundled font and size using the same cell metrics as caret and pointer selection.
    // ------------------=
    pub(super) fn editor_glyph(
        &mut self,
        x: usize,
        y: usize,
        byte: u8,
        scale: usize,
        color: (u8, u8, u8),
    ) {
        if !(32..=126).contains(&byte) {
            return;
        }
        let record = editor_tools::preferences::current().record();
        let ink_width = record[3] as usize;
        let height = record[1] as usize;
        let left=x.max(self.render_clip.map_or(0,|clip|clip.left));
        let top=y.max(self.render_clip.map_or(0,|clip|clip.top));
        let right=x.saturating_add(ink_width.saturating_mul(scale)).min(self.width)
            .min(self.render_clip.map_or(self.width,|clip|clip.right));
        let bottom=y.saturating_add(height.saturating_mul(scale)).min(self.height)
            .min(self.render_clip.map_or(self.height,|clip|clip.bottom));
        if left>=right || top>=bottom {return;}
        let glyph = (byte as usize - 32) * 24;
        let mut painted=false;
        for py in top..bottom {
            let row=4+(py-y)/scale*24*95+glyph;
            for px in left..right {
                let a = record[row+(px-x)/scale];
                if a != 0 {
                    self.blend_color_unchecked(
                        px,
                        py,
                        color.0,
                        color.1,
                        color.2,
                        a,
                    );
                    painted=true;
                }
            }
        }
        if painted {self.mark_dirty_rect(left,top,right-left,bottom-top);}
    }
}

impl super::DisplayDevice {
    // ------------------------=
    // FUNC: desktop_editor_unsaved_dialog
    // DESC: Renders the blocking kit-aligned Save, Discard, Cancel decision without obscuring document identity.
    // ------------------=
    pub(super) fn desktop_editor_unsaved_dialog(
        &mut self,
        content: crate::ui::geometry::Rect,
        filename: &[u8],
        focus: usize,
        scale: usize,
    ) {
        let g = crate::ui::editor_chrome::unsaved_dialog_geometry(content, scale);
        let clip = self.render_clip;
        self.intersect_render_clip(
            content.x.max(0) as usize,
            content.y.max(0) as usize,
            content.width as usize,
            content.height as usize,
        );
        self.fill_rect_alpha(
            content.x.max(0) as usize,
            content.y.max(0) as usize,
            content.width as usize,
            content.height as usize,
            3,
            9,
            18,
            174,
        );
        let x = g.sheet.x.max(0) as usize;
        let y = g.sheet.y.max(0) as usize;
        self.glass_window_substrate(g.sheet,true);
        self.ui_text_strong(
            x + 26 * scale,
            y + 24 * scale,
            b"Save changes before closing?",
            255,
            255,
            255,
            1,
        );
        self.ui_text(
            x + 26 * scale,
            y + 61 * scale,
            if filename.is_empty() { b"Untitled" } else { filename },
            34,
            211,
            238,
            1,
        );
        self.ui_text_wrapped(
            x + 26 * scale,
            y + 91 * scale,
            (g.sheet.width as usize).saturating_sub(52 * scale),
            b"Your edits are still in memory. Choose Save, Discard, or Cancel.",
            159,
            176,
            200,
            2,
        );
        for (index, rect, label, primary) in [
            (0usize, g.cancel, b"CANCEL" as &[u8], false),
            (1usize, g.discard, b"DISCARD", false),
            (2usize, g.save, b"SAVE", true),
        ] {
            self.polished_button(
                rect.x.max(0) as usize,
                rect.y.max(0) as usize,
                rect.width as usize,
                rect.height as usize,
                label,
                primary,
                focus == index,
            );
        }
        self.precision_window_frame(g.sheet,true,scale);
        self.render_clip = clip;
    }

}
