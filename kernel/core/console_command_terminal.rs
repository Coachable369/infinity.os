//! Unified standalone terminal controller. Native command authority is unchanged.
use super::*;
use crate::ui::command_terminal::{self as terminal,Menu,Layout};
impl ConsoleRuntime {
    // ------------------------=
    // FUNC: command_terminal_visible
    // DESC: Restricts terminal interaction to the authenticated standalone Command Window.
    // ------------------=
    pub(super) fn command_terminal_visible(&self)->bool {
        self.output.remote.is_none() && !self.current_session.is_zero() && (self.mode==ConsoleMode::Console || self.mode==ConsoleMode::Desktop&&self.desktop_app==DesktopAppKind::CommandWindow)
            && crate::ui::installer_template::navigation::scene()==0 && !crate::ui::native_uikit::presentation().active
    }
    // ------------------------=
    // FUNC: publish_command_terminal
    // DESC: Revokes private scrollback on lock or identity change and synchronizes the inline local prompt.
    // ------------------=
    pub(super) fn publish_command_terminal(&self) {
        if self.output.remote.is_some() { return; }
        let active=!self.current_session.is_zero()&&!matches!(self.mode,ConsoleMode::Locked|ConsoleMode::Authentication|ConsoleMode::Startup);
        let revoke=terminal::inspect(|s|s.authorized&&(!active||s.owner!=self.current_session.0));
        if revoke {crate::ui::terminal_vt::mutate(|t|t.reset());}
        let load=terminal::mutate(|s|s.session(self.current_session.0,active));
        if load {crate::ui::terminal_vt::mutate(|t|t.reset());if let Ok(bytes)=crate::storage::command_terminal_preferences(self.current_user.0,self.current_session.0,None){terminal::mutate(|s|s.restore_settings(&bytes));}}
        if active {terminal::mutate(|s|s.publish_draft(self.navigation_context.path(),&self.command[..self.command_length],self.command_cursor,!self.ssh_terminal.active&&!self.log_reader.active));}
        terminal::publish_snapshot();
    }
    // ------------------------=
    // FUNC: command_terminal_layout
    // DESC: Shares measured geometry with the framebuffer painter and SSH PTY dimensions.
    // ------------------=
    fn command_terminal_layout(&self)->Layout {
        let l=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        let g=l.desktop_app_window_geometry(self.app_window_x,self.app_window_y,self.app_window_width,self.app_window_height,self.app_window_maximized);
        terminal::inspect(|s|s.layout(g.content,g.toolbar,l.scale()))
    }
    // ------------------------=
    // FUNC: command_terminal_save
    // DESC: Atomically saves preferences under the active user's identity, reporting storage failures visibly.
    // ------------------=
    fn command_terminal_save(&self) {
        let bytes=terminal::inspect(|s|s.settings());
        let saved=crate::storage::command_terminal_preferences(self.current_user.0,self.current_session.0,Some(bytes)).is_ok();
        terminal::mutate(|s|{s.notice=if saved{b"Preferences saved"}else{b"Could not save preferences"};s.changed();});
    }
    // ------------------------=
    // FUNC: command_terminal_adjust
    // DESC: Changes one selected preference; row and column limits use zero for dynamic sizing.
    // ------------------=
    fn command_terminal_adjust(&self,delta:isize) {
        terminal::mutate(|s|{match s.menu_row {
            0=>s.appearance.font=(s.appearance.font as isize+delta).rem_euclid(4)as u8,
            1=>s.appearance.size=(s.appearance.size as isize+delta).clamp(0,8)as u8,
            2=>s.appearance.scheme=(s.appearance.scheme as isize+delta).rem_euclid(10)as u8,
            3=>s.row_override=if s.row_override==0&&delta>0{24}else{(s.row_override as isize+delta).clamp(0,96)as usize},
            4=>s.column_override=if s.column_override==0&&delta>0{80}else{(s.column_override as isize+delta).clamp(0,320)as usize},
            5=>s.opacity=(s.opacity as isize+delta*13).clamp(64,255)as u8,
            6=>s.background=(s.background as isize+delta).rem_euclid(terminal::BACKGROUNDS.len() as isize) as u8,
            _=>{s.background=0;s.appearance=crate::ui::editor_tools::preferences::Preferences{scheme:1,font:2,size:3};s.row_override=0;s.column_override=0;s.opacity=255;}
        }s.changed();});self.command_terminal_save();
    }
    // ------------------------=
    // FUNC: command_terminal_key
    // DESC: Handles preferences and keyboard help without injecting their navigation into a shell or remote PTY.
    // ------------------=
    pub(super) fn command_terminal_key(&mut self,key:ConsoleKey)->bool {
        if !self.command_terminal_visible()||crate::ui::terminal_edit::inspect(|s|s.active){return false;}
        if matches!(key,ConsoleKey::Shortcut(b',')){self.shell_menu=0;terminal::mutate(|s|{s.search=false;s.menu=Menu::Appearance;s.menu_row=0;s.setting_edit=false;s.changed();});return true;}
        if matches!(key,ConsoleKey::Shortcut(b'f')) {
            terminal::mutate(|s|s.search_action(terminal::SearchAction::Open));return true;
        }
        if self.shell_menu==0 && terminal::inspect(|s|s.search && s.menu==Menu::None) {
            let action=match key {
                ConsoleKey::Escape=>Some(terminal::SearchAction::Close),
                ConsoleKey::Enter|ConsoleKey::Down=>Some(terminal::SearchAction::Next),
                ConsoleKey::Up=>Some(terminal::SearchAction::Previous),
                ConsoleKey::Backspace=>Some(terminal::SearchAction::Erase),
                ConsoleKey::Character(byte)=>Some(terminal::SearchAction::Type(byte)),_=>None,
            };
            if let Some(action)=action{terminal::mutate(|s|s.search_action(action));}return true;
        }
        if self.log_reader_key(key){return true;}
        if self.disk_key(key) {return true;}
        if let Some(row)=terminal::inspect(|s|s.monitor.then_some(s.monitor_row)) {
            let count=crate::runtime::with_runtime(|r|r.execution.count()).unwrap_or(0);
            let row=row.min(count.saturating_sub(1));
            self.task_manager_selected=row;
            match key {
                ConsoleKey::Escape|ConsoleKey::Character(b'q')=>terminal::mutate(|s|s.monitor=false),
                ConsoleKey::Up=>terminal::mutate(|s|s.monitor_row=row.saturating_sub(1)),
                ConsoleKey::Down=>terminal::mutate(|s|s.monitor_row=(row+1).min(count.saturating_sub(1))),
                ConsoleKey::Character(b'p')=>self.task_manager_action(2),
                ConsoleKey::Character(b'k')=>self.task_manager_action(0),
                ConsoleKey::Character(b't')=>self.task_manager_action(3),
                ConsoleKey::Character(b'm')=>self.task_manager_action(4),
                ConsoleKey::Character(b'r')=>self.task_manager_action(1), _=>{}
            }
            terminal::mutate(|s|s.changed());return true;
        }

        if terminal::inspect(|s|s.menu!=Menu::None){
            if terminal::inspect(|s|matches!(s.menu_row,3|4)) {
                if let ConsoleKey::Character(b'0'..=b'9')=key {
                    if let ConsoleKey::Character(b)=key {terminal::mutate(|s|{if !s.setting_edit{s.setting_value=0;}s.setting_edit=true;s.setting_value=(s.setting_value*10+(b-b'0')as usize).min(if s.menu_row==3{96}else{320});s.changed();});}return true;
                }
                if terminal::inspect(|s|s.setting_edit){match key {
                    ConsoleKey::Backspace=>{terminal::mutate(|s|{s.setting_value/=10;s.changed();});return true;},
                    ConsoleKey::Enter=>{terminal::mutate(|s|{if s.menu_row==3{s.row_override=s.setting_value;}else{s.column_override=s.setting_value;}s.setting_edit=false;s.changed();});self.command_terminal_save();return true;},
                    _=>terminal::mutate(|s|s.setting_edit=false)
                }}
            }
            match key {
                ConsoleKey::Escape=>terminal::mutate(|s|s.menu=Menu::None),
                ConsoleKey::Up=>terminal::mutate(|s|s.menu_row=(s.menu_row+terminal::PREFERENCE_ROWS-1)%terminal::PREFERENCE_ROWS),
                ConsoleKey::Down|ConsoleKey::Tab(false)=>terminal::mutate(|s|s.menu_row=(s.menu_row+1)%terminal::PREFERENCE_ROWS),
                ConsoleKey::Left=>self.command_terminal_adjust(-1),
                ConsoleKey::Right|ConsoleKey::Enter=>self.command_terminal_adjust(1),
                ConsoleKey::Character(b'0')=>{terminal::mutate(|s|{if s.menu_row==3{s.row_override=0;}if s.menu_row==4{s.column_override=0;}});self.command_terminal_save();}
                _=>()
            }return true;
        }
        if terminal::inspect(|s| s.help) {
            use crate::runtime::console_help::{self as help, Navigation};
            let action = match key {
                ConsoleKey::Up => Navigation::Up, ConsoleKey::Down => Navigation::Down,
                ConsoleKey::Enter => Navigation::Open, ConsoleKey::Tab(false) => Navigation::Insert,
                ConsoleKey::Escape => Navigation::Back, ConsoleKey::Backspace => Navigation::Erase,
                ConsoleKey::Character(byte) => Navigation::Type(byte), _ => Navigation::Ignore,
            };
            let draft = terminal::mutate(|s| help::navigate(s,action));
            if let Some(draft) = draft {
                self.reset_input();
                let length = draft.len().min(self.command.len());
                self.command[..length].copy_from_slice(&draft[..length]);
                self.command_length = length; self.command_cursor = length;
                self.publish_command_terminal();
            }
            return true;
        }
        if matches!(key,ConsoleKey::Shortcut(b'c'))&&!terminal::inspect(|s|s.remote){let mut bytes=[0;8192];if let Some(n)=terminal::inspect(|s|s.copy(&mut bytes)){if n>0{self.copy_workplace_text(&bytes[..n]);return true;}}}
        if let ConsoleKey::Shortcut(code)=key {if let Some(p)=terminal::inspect(|s|s.appearance.zoom_shortcut(code)) {
            terminal::mutate(|s|{s.appearance=p;s.changed();});self.command_terminal_save();return true;
        }}false
    }
    // ------------------------=
    // FUNC: scroll_command_terminal
    // DESC: Scrolls retained output independently of the editable command and remote process lifecycle.
    // ------------------=
    pub(super) fn scroll_command_terminal(&mut self,amount:i8)->bool {
        if !self.command_terminal_visible()||crate::ui::terminal_edit::inspect(|s|s.active){return false;}
        let l=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
        if !self.command_terminal_layout().body.contains(l.point(self.pointer_x,self.pointer_y)){return false;}
        terminal::mutate(|s|s.scroll_by(amount as isize*3));self.redraw();true
    }
    // ------------------------=
    // FUNC: command_terminal_pointer
    // DESC: Opens the shared preferences menu, selects rows, and selects transcript text without intercepting window controls.
    // ------------------=
    pub(super) fn command_terminal_pointer(&mut self,clicked:bool,held:bool)->bool {
        if !clicked && !terminal::inspect(|s|s.scroll_drag||s.dragging){return false;}
        if !self.command_terminal_visible()||crate::ui::terminal_edit::inspect(|s|s.active)||self.app_window_dragging{return false;}
        let l=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);let point=l.point(self.pointer_x,self.pointer_y);let g=self.command_terminal_layout();
        let headers=Layout::header_menus(g.toolbar,g.scale);
        if clicked&&Layout::help_menu(g.toolbar,g.scale).contains(point){self.shell_menu=0;terminal::mutate(|s|s.open_help());return true;}
        if clicked&&headers[1].contains(point){self.shell_menu=0;terminal::mutate(|s|{s.search=false;s.menu=if s.menu==Menu::None{Menu::Appearance}else{Menu::None};s.menu_row=0;s.setting_edit=false;s.changed();});return true;}
        if terminal::inspect(|s|s.menu!=Menu::None)&&clicked {
            let hit=terminal::inspect(|s|g.preference_hit(s,point));
            if let Some(index)=hit{terminal::mutate(|s|{s.menu_row=index;s.setting_edit=false;});self.command_terminal_adjust(1);}
            else{terminal::mutate(|s|{s.menu=Menu::None;s.setting_edit=false;s.changed();});return false;}return true;
        }
        if self.shell_menu==20 || self.shell_menu==21{return false;}
        if clicked {
            let action=if g.field.contains(point){Some(terminal::SearchAction::Open)}
                else if g.previous.contains(point){Some(terminal::SearchAction::Previous)}
                else if g.next.contains(point){Some(terminal::SearchAction::Next)}
                else if g.close.contains(point){Some(terminal::SearchAction::Close)}else{None};
            if let Some(action)=action{terminal::mutate(|s|s.search_action(action));return true;}
            if g.text.contains(point){terminal::mutate(|s|{s.search_action(terminal::SearchAction::Close);});}
        }
        if terminal::mutate(|s|g.track_pointer(s,point,clicked,held)){return true;}
        if clicked&&g.text.contains(point){terminal::mutate(|s|{let at=g.at(point,s);s.selection=Some((at,at));s.dragging=true;s.changed();});return true;}
        if terminal::inspect(|s|s.dragging){terminal::mutate(|s|{if held{let at=g.at(point,s);if let Some((start,_))=s.selection{s.selection=Some((start,at));}}else{s.dragging=false;}s.changed();});return true;}false
    }
}
