//! Authenticated workplace commands and shared clipboard integration.
use super::*;
use infinity_enterprise_core::{self as work,Files,Error};
use crate::ui::clipboard::{self,ClipboardKind,ClipboardError};

// ------------------------=
// FUNC: now_ms
// DESC: Reads the same native monotonic time domain used by the browser worker.
// ------------------=
fn now_ms()->u64 {crate::runtime::ai::qwen::workers::clock_ns()/1_000_000}

#[path="console_enterprise_access.rs"] mod access;
use access::NativeFiles;

impl ConsoleRuntime {
    // ------------------------=
    // FUNC: clipboard_menu_pointer
    // DESC: Opens text actions without moving the selected range and keeps overlay hits out of web content.
    // ------------------=
    pub(super) fn clipboard_menu_pointer(&mut self,clicked:bool,right_clicked:bool)->bool {
        use clipboard_menu::{Target,Menu};
        let p=crate::ui::geometry::Point{x:self.system.framebuffer_width as i32*self.pointer_x/1000,
            y:self.system.framebuffer_height as i32*self.pointer_y/1000};
        let mut menu=clipboard_menu::current();
        if menu.open && right_clicked && !menu.rect.contains(p) {clipboard_menu::close();menu=Menu::new();}
        if menu.open {
            if clicked {
                if menu.viewer {
                    if !menu.rect.contains(p) {clipboard_menu::close();}
                    else if let Some(action)=menu.viewer_action(p) {self.clipboard_history_action(action);}
                } else if let Some(row)=menu.row_at(p) {self.clipboard_menu_action(row);}
                else {clipboard_menu::close();}
            } else if let Some(row)=menu.row_at(p) {
                if menu.row!=row {menu.row=row;clipboard_menu::publish(menu);}
            }
            return true;
        }
        if !right_clicked || !matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::AppLauncher|ConsoleMode::Settings) || !self.workplace_authorized(false) {return false;}
        if let Some(slot)=crate::ui::desktop_template::dock_hit(p,self.system.framebuffer_width,self.system.framebuffer_height).filter(|&s|s!=0 && s!=7) {
            menu=Menu::new();menu.open=true;menu.target=Target::Dock(slot);
            menu.place(p.x,p.y,self.system.framebuffer_width,self.system.framebuffer_height,
                SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale());
            clipboard_menu::publish(menu);return true;
        }
        if self.mode!=ConsoleMode::Desktop {return false;}
        let target=if self.desktop_app==DesktopAppKind::TextEditor && self.editor_dialog==EditorDialog::None
            && self.editor_layout().body.contains(p) {Some(Target::Editor)} else {None};
        let target=target.or_else(||{
            if self.desktop_app!=DesktopAppKind::None || !self.home_window_visible {return None;}
            let state=crate::runtime::with_runtime(|r|r.file_navigator).flatten()?;
            let layout=SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height);
            if (state.location_editing || state.paste_to_editing)
                && matches!(self.desktop_target(layout),Some(DesktopTarget::HomeLocation|DesktopTarget::HomeDialogAction(2))) {
                Some(Target::Navigator)
            }else{None}
        });
        #[cfg(feature="native-browser")]
        let target=target.or_else(||browser_controller::context_target(self,p));
        let Some(target)=target else{return false;};
        menu=Menu::new();menu.open=true;menu.target=target;
        menu.place(p.x,p.y,self.system.framebuffer_width,self.system.framebuffer_height,
            SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale());
        clipboard_menu::publish(menu);true
    }
    // ------------------------=
    // FUNC: clipboard_menu_key
    // DESC: Provides keyboard navigation, activation, viewer paging and Escape without editing the covered selection.
    // ------------------=
    pub(super) fn clipboard_menu_key(&mut self,key:ConsoleKey)->bool {
        // Retention is explicit, never inferred from a successful copy or an app name.
        if matches!(key,ConsoleKey::Shortcut(b'C')) && self.workplace_authorized(false)
            && self.mode==ConsoleMode::Desktop && self.desktop_app==DesktopAppKind::TextEditor
            && self.editor_dialog==EditorDialog::None && !clipboard_menu::current().open {
            if let Some((a,b))=self.editor_document.selection() {
                let saved=clipboard::with_shared(|c|c.write_public_text(self.current_session.0,&self.editor_document.bytes()[a..b],now_ms())).is_ok();
                self.editor_tools.notice=if saved {b"Selection copied and retained for this session."}else{b"Could not retain selection."};
            }
            return true;
        }
        if matches!(key,ConsoleKey::Shortcut(b'V')) && self.workplace_authorized(false)
            && matches!(self.mode,ConsoleMode::Desktop|ConsoleMode::Settings) {
            let mut menu=clipboard_menu::Menu::new();menu.open=true;menu.viewer=true;
            menu.can_paste=self.mode==ConsoleMode::Desktop && (self.desktop_app==DesktopAppKind::Browser
                || (self.desktop_app==DesktopAppKind::TextEditor && self.editor_dialog==EditorDialog::None));
            menu.target=if self.desktop_app==DesktopAppKind::Browser {clipboard_menu::Target::Browser}else{clipboard_menu::Target::Editor};
            menu.place((self.system.framebuffer_width/4) as i32,(self.system.framebuffer_height/4) as i32,
                self.system.framebuffer_width,self.system.framebuffer_height,SystemLayout::new(self.system.framebuffer_width,self.system.framebuffer_height).scale());
            self.refresh_clipboard_history(&mut menu);clipboard_menu::publish(menu);return true;
        }
        let mut menu=clipboard_menu::current();if !menu.open {return false;}
        if matches!(key,ConsoleKey::Shortcut(b'L')) {clipboard_menu::close();return false;}
        if menu.viewer {
            match key {
                ConsoleKey::Escape=>clipboard_menu::close(),
                ConsoleKey::Up=>self.clipboard_history_action(1),
                ConsoleKey::Down=>self.clipboard_history_action(2),
                ConsoleKey::Enter=>self.clipboard_history_action(if menu.can_paste {4}else{3}),
                ConsoleKey::Delete=>self.clipboard_history_action(5),
                ConsoleKey::Left|ConsoleKey::Right=>{
                    menu.page=if matches!(key,ConsoleKey::Left) {menu.page.saturating_sub(1)}else{(menu.page+1).min(menu.length.saturating_sub(1)/192)};
                    clipboard_menu::publish(menu);
                },
                ConsoleKey::Character(c) if (32..=126).contains(&c) && menu.query_length<menu.query.len()=>{
                    menu.query[menu.query_length]=c;menu.query_length+=1;menu.selected_id=0;menu.page=0;
                    self.refresh_clipboard_history(&mut menu);clipboard_menu::publish(menu);
                },
                ConsoleKey::Backspace=>{
                    menu.query_length=menu.query_length.saturating_sub(1);menu.query[menu.query_length]=0;
                    menu.selected_id=0;menu.page=0;self.refresh_clipboard_history(&mut menu);clipboard_menu::publish(menu);
                },
                _=>{},
            }
            return true;
        }
        match key {
            ConsoleKey::Escape=>clipboard_menu::close(),
            ConsoleKey::Up|ConsoleKey::Left=>{
                menu.row=(menu.row+menu.labels().len()-1)%menu.labels().len();
                clipboard_menu::publish(menu);
            },
            ConsoleKey::Down|ConsoleKey::Right=>{
                menu.row=(menu.row+1)%menu.labels().len();
                clipboard_menu::publish(menu);
            },
            ConsoleKey::Enter if !menu.viewer=>self.clipboard_menu_action(menu.row),
            _=>{},
        }true
    }
    // ------------------------=
    // FUNC: clipboard_menu_action
    // DESC: Executes the same authenticated clipboard operations used by editing shortcuts.
    // ------------------=
    fn clipboard_menu_action(&mut self,row:usize) {
        use clipboard_menu::Target;
        let mut menu=clipboard_menu::current();clipboard_menu::close();
        if !self.workplace_authorized(false) {return;}
        if let Target::Dock(slot)=menu.target {
            let mut state=crate::ui::app_launcher::shortcuts::current();
            if row==0 && state.remove(slot) {crate::ui::app_launcher::shortcuts::publish(state);self.save_app_shortcuts();self.redraw();}
            return;
        }
        if menu.target == Target::Trash { self.open_personal_trash(row); return; }
        if row==6 {
            if menu.target==Target::Editor {self.clipboard_menu_key(ConsoleKey::Shortcut(b'C'));}
            #[cfg(feature="native-browser")]
            if menu.target==Target::Browser {browser_controller::save_context_image(self);}
            return;
        }
        if row==4 {
            menu.viewer=true;menu.open=true;menu.page=0;
            self.refresh_clipboard_history(&mut menu);
            menu.place(menu.rect.x,menu.rect.y,self.system.framebuffer_width,self.system.framebuffer_height,menu.scale);
            clipboard_menu::publish(menu);return;
        }
        if row==5 {
            #[cfg(feature="native-browser")]
            match menu.target {
                Target::Editor=>if let Some((start,end))=self.editor_document.selection() {
                    let mut selected=[0;16384];let bytes=&self.editor_document.bytes()[start..end];
                    let n=bytes.len().min(selected.len());selected[..n].copy_from_slice(&bytes[..n]);
                    browser_controller::search_text(self,&selected[..n]);
                },
                Target::Address=>{
                    let view=crate::runtime::browser::presentation();
                    if view.address_selected {browser_controller::search_text(self,&view.edit[..view.edit_length]);}
                },
                Target::Browser=>browser_controller::search_selection(self),
                Target::Trash|Target::Dock(_)=>{},
                Target::Navigator=>{
                    if let Some(state)=crate::runtime::with_runtime(|r|r.file_navigator).flatten().filter(|n|n.editor_selected) {
                        browser_controller::search_text(self,state.editor_text.as_bytes());
                    }
                },
            }
            return;
        }
        let Some(&key)=b"cxva".get(row) else{return;};
        match menu.target {
            Target::Trash|Target::Dock(_)=>{},
            Target::Editor=>{self.input_editor_tools(ConsoleKey::Shortcut(key));},
            Target::Navigator=>{self.input_file_navigator(ConsoleKey::Shortcut(key));},
            #[cfg(feature="native-browser")]
            Target::Browser|Target::Address=>browser_controller::key(self,ConsoleKey::Shortcut(key)),
            #[cfg(not(feature="native-browser"))]
            _=>{},
        }
    }
    // ------------------------=
    // FUNC: workplace_authorized
    // DESC: Checks the full active session and native Personal Space capability before workplace operations.
    // ------------------=
    pub(super) fn workplace_authorized(&self,write:bool)->bool {
        NativeFiles{owner:self.current_user,session:self.current_session}.authorized(write)
    }
    // ------------------------=
    // FUNC: synchronize_workplace
    // DESC: Revokes clipboard and history on every observed lock, logout or identity transition, including console-issued locks.
    // ------------------=
    pub(super) fn synchronize_workplace(&mut self) {
        let active=self.workplace_authorized(false);
        self.synchronize_image_view();
        crate::ui::terminal_edit::session(self.current_session.0);
        #[cfg(feature="native-browser")]
        crate::runtime::browser::native_fields_session(self.current_session.0,active);
        if !active {self.authored_host=None;crate::ui::installer_template::navigation::set_scene(0);crate::ui::installer_template::navigation::publish(crate::ui::installer_template::navigation::View::new());}
        crate::ui::user_wallpaper::session(self.current_user.0,active);
        let preview=crate::ui::file_preview::current();
        if preview.open && (!active || preview.owner!=self.current_session.0) {self.end_surface_task(crate::runtime::task_manager::IMAGE_PREVIEW);crate::ui::file_preview::close();}
        if self.workplace_session!=self.current_session.0 {
            self.shell_path=super::shell_tools::default_path();
            crate::ui::file_preview::set_desktop_files([crate::ui::file_preview::EMPTY_FILE;16]);
            clipboard_menu::close();
            self.command_history=work::History::new();self.workplace_session=self.current_session.0;
            self.workplace_result=[0;8];
        }
        if !active {self.command_history.clear();clipboard_menu::close();crate::ui::file_preview::set_desktop_files([crate::ui::file_preview::EMPTY_FILE;16]);}
        let now=now_ms();
        clipboard::with_shared(|c|{c.session(self.current_session.0,active);c.expire(now);});
        let mut menu=clipboard_menu::current();
        if menu.open && menu.viewer {
            let previous=menu.entries;
            self.refresh_clipboard_history(&mut menu);
            if previous!=menu.entries {clipboard_menu::publish(menu);}
        }
    }
    // ------------------------=
    // FUNC: refresh_clipboard_history
    // DESC: Projects eligible copies outside paint and retains selection by stable item identity.
    // ------------------=
    fn refresh_clipboard_history(&self,menu:&mut clipboard_menu::Menu) {
        clipboard::with_shared(|c| {
            menu.entries=c.history_previews(self.current_session.0,&menu.query[..menu.query_length],now_ms());
            menu.row=menu.entries.iter().position(|e|e.id==menu.selected_id && e.id!=0).unwrap_or(0);
            menu.selected_id=menu.entries[menu.row].id;
            menu.bytes.fill(0);
            menu.length=c.history_read(self.current_session.0,menu.selected_id,&mut menu.bytes,now_ms()).unwrap_or(0);
            menu.page=menu.page.min(menu.length.saturating_sub(1)/192);
        });
    }
    // ------------------------=
    // FUNC: clipboard_history_action
    // DESC: Shares keyboard and pointer selection, erasure, clipboard restoration and normal paste dispatch.
    // ------------------=
    fn clipboard_history_action(&mut self,action:usize) {
        let mut menu=clipboard_menu::current();
        if !self.workplace_authorized(false) {clipboard_menu::close();return;}
        match action {
            0=>{clipboard_menu::close();return;},
            1|2=>{
                let count=menu.entries.iter().filter(|e|e.id!=0).count();
                if count!=0 {menu.row=if action==1 {menu.row.saturating_sub(1)}else{(menu.row+1).min(count-1)};
                    menu.selected_id=menu.entries[menu.row].id;menu.page=0;}
            },
            3|4=>{
                if action==4 && !menu.can_paste {return;}
                let ok=clipboard::with_shared(|c|c.history_select(self.current_session.0,menu.selected_id,now_ms())).is_ok();
                if !ok {self.refresh_clipboard_history(&mut menu);clipboard_menu::publish(menu);return;}
                if action==4 {self.clipboard_menu_action(2);} else {clipboard_menu::close();}
                return;
            },
            5=>{clipboard::with_shared(|c|c.history_remove(self.current_session.0,menu.selected_id));},
            6=>{clipboard::with_shared(|c|c.clear());},
            10..=17=>{let index=action-10;if menu.entries[index].id!=0 {menu.selected_id=menu.entries[index].id;menu.page=0;}},
            _=>{},
        }
        self.refresh_clipboard_history(&mut menu);clipboard_menu::publish(menu);
    }
    // ------------------------=
    // FUNC: copy_workplace_text
    // DESC: Places complete selected text in the session clipboard without partially replacing prior contents.
    // ------------------=
    pub(super) fn copy_workplace_text(&self,bytes:&[u8])->bool {
        if bytes.is_empty() {return false;}
        clipboard::with_shared(|c|c.write(self.current_session.0,ClipboardKind::Utf8Text,bytes,now_ms())).is_ok()
    }
    // ------------------------=
    // FUNC: read_workplace_text
    // DESC: Reads shared text only for the current unlocked session and never coerces file references into text.
    // ------------------=
    pub(super) fn read_workplace_text(&self,out:&mut [u8])->Result<usize,ClipboardError> {
        clipboard::with_shared(|c|c.read(self.current_session.0,ClipboardKind::Utf8Text,out,now_ms()))
    }
    // ------------------------=
    // FUNC: workplace_console_key
    // DESC: Implements native command history, completion and atomic single-line paste without auto-execution.
    // ------------------=
    pub(super) fn workplace_console_key(&mut self,key:ConsoleKey)->bool {
        if !self.workplace_authorized(false) {return false;}
        match key {
            ConsoleKey::Shortcut(b'r')=>{
                if let Some(entry)=self.command_history.reverse_search(&self.command[..self.command_length]) {self.set_workplace_draft(entry.text());}
            },
            ConsoleKey::Up|ConsoleKey::Down=>{
                if let Some(entry)=self.command_history.recall(matches!(key,ConsoleKey::Up),&self.command[..self.command_length]) {
                    self.set_workplace_draft(entry.text());
                }
            },
            ConsoleKey::Tab(false)=>{
                if self.complete_shell_path() {return true;}
                let _capture=crate::ui::command_terminal::Capture::new(self.command_terminal_visible());
                let mut c=work::Completion::new(&self.command[..self.command_length]);
                if !self.command[..self.command_length].contains(&b' ') {
                    for dir in self.shell_path.as_bytes().split(|&b|b==b';').filter(|dir|!dir.is_empty()){
                        let Some(path)=self.utility_path(dir) else{continue;};
                        for i in 0..crate::storage::object::PUBLIC_NAMESPACE_CAPACITY {
                            let Ok(Some(item))=crate::storage::namespace_list_nth(path.as_bytes(),i) else{break;};
                            let full=&item.path[..item.path_len as usize];
                            if !crate::runtime::object_navigation::is_immediate_namespace_child(path.as_bytes(),full){continue;}
                            let Some(name)=full.rsplit(|&b|b==b'/').next().and_then(|n|n.strip_suffix(b".py")) else{continue;};
                            if name.starts_with(&self.command[..self.command_length]) && crate::storage::object_inspect_path(full)
                                .is_ok_and(|(m,_)|crate::runtime::native_python_scope::readable(m.owner.0,self.current_user.0,
                                m.space==crate::storage::object::Space::Personal,full)){
                                c.offer(name);self.output.write_line(name);
                            }
                        }
                    }
                }
                for command in work::COMMANDS {c.offer(command);}
                for op in crate::runtime::console_language::OPERATIONS {
                    let mut name=[0;work::INPUT];let n=op.domain.len();let m=op.action.len();
                    if n+m+1>name.len() {continue;}
                    name[..n].copy_from_slice(op.domain);name[n]=b' ';name[n+1..n+1+m].copy_from_slice(op.action);c.offer(&name[..n+1+m]);
                }
                if let Some(entry)=c.result() {self.set_workplace_draft(entry.text());}
                if c.matches>1 {self.output.write_number(b"Matching commands: ",c.matches as u64);}
            },
            ConsoleKey::Shortcut(b'c'|b'x')=>{
                if self.copy_workplace_text(&self.command[..self.command_length]) && matches!(key,ConsoleKey::Shortcut(b'x')) {self.reset_input();}
            },
            ConsoleKey::Shortcut(b'v')=>{
                let mut bytes=[0;clipboard::MAX_CLIPBOARD_BYTES];
                match self.read_workplace_text(&mut bytes) {
                    Ok(n)=>if work::paste_line(&mut self.command,&mut self.command_length,&mut self.command_cursor,&bytes[..n]).is_err() {
                        self.output.write_line(b"Paste rejected: use one printable line within the input limit.");
                    },
                    Err(_)=>self.output.write_line(b"Clipboard empty, expired, or unavailable."),
                }
            },
            _=>return false,
        }true
    }
    // ------------------------=
    // FUNC: set_workplace_draft
    // DESC: Replaces the command draft without invoking any command handler.
    // ------------------=
    fn set_workplace_draft(&mut self,text:&[u8]) {
        if text.len()>self.command.len() {return;}
        self.command.fill(0);self.command[..text.len()].copy_from_slice(text);self.command_length=text.len();self.command_cursor=text.len();
    }
    // ------------------------=
    // FUNC: execute_workplace
    // DESC: Parses explicit workplace commands, rejects excess arguments, and reports actual operation failures.
    // ------------------=
    pub(super) fn execute_workplace(&mut self,input:&[u8])->bool {
        if input!=b"work" && !input.starts_with(b"work ") {return false;}
        if !self.workplace_authorized(false) {self.output.fail(crate::runtime::console_execution::Diagnostic::Denied);self.output.write_line(b"An active personal session is required.");return true;}
        let sequence=self.workplace_result[0].wrapping_add(1);self.workplace_result=[0;8];self.workplace_result[0]=sequence;
        let result=self.workplace_command(input);
        self.workplace_result[2]=if result.is_ok() {1}else{2};
        if let Err(error)=result {
            self.output.fail(match error {Error::Denied=>crate::runtime::console_execution::Diagnostic::Denied,
                Error::Capacity=>crate::runtime::console_execution::Diagnostic::Capacity,
                Error::Storage|Error::Integrity=>crate::runtime::console_execution::Diagnostic::Unavailable,
                _=>crate::runtime::console_execution::Diagnostic::Syntax});
            self.output.write_line(match error {Error::Denied=>b"This session cannot access that clipboard or file.",Error::Integrity=>b"Integrity verification failed; do not trust this backup.",
                Error::Conflict=>b"Destination exists or source and destination conflict.",Error::Capacity=>b"Operation exceeds native capacity limits.",
                Error::Storage=>b"Storage operation failed; check the path, permissions, and capacity.",
                _=>b"Invalid arguments or unsupported object. Run work help."});
        }true
    }
    // ------------------------=
    // FUNC: workplace_command
    // DESC: Executes bounded clipboard, history, integrity, backup, restore and redacted support workflows.
    // ------------------=
    fn workplace_command(&mut self,input:&[u8])->Result<(),Error> {
        let w=work::Words::parse(input)?;let action=w.get(1).unwrap_or(b"help");let count=w.len();
        let mut files=NativeFiles{owner:self.current_user,session:self.current_session};
        self.workplace_result[1]=match action {b"help"=>1,b"clipboard"=>2,b"private"=>3,b"history"=>4,b"checksum"=>5,
            b"compare"=>6,b"backup"=>7,b"restore"=>8,b"report"=>9,_=>0};
        match action {
            b"help" if count<=2=>{
                self.output.write_line(b"work clipboard clear|status|ttl SECONDS|browser-read on/off|browser-write on/off");
                self.output.write_line(b"work history find QUERY | work history clear | work private on/off");
                self.output.write_line(b"work checksum PATH | work compare LEFT RIGHT | work backup SOURCE NEW_PATH");
                self.output.write_line(b"work restore BACKUP TARGET SHA256 | work report NEW_PATH");
                self.output.write_line(b"Quote paths with spaces. Clipboard policy and history are session-local.");
                self.output.write_line(b"Up/Down recalls drafts; Tab completes; paste never executes commands.");
            },
            b"clipboard"=>{
                let option=w.get(2).ok_or(Error::Invalid)?;
                let (mut ttl,mut read,mut write)=clipboard::with_shared(|c|if c.authorized(self.current_session.0){Ok(c.policy())}else{Err(Error::Denied)})?;
                match option {
                    b"clear" if count==3=>clipboard::with_shared(|c|access::clear_clipboard(c,self.current_session.0))?,
                    b"status" if count==3=>{
                        self.output.write_number(b"Expiry seconds (0 disables): ",ttl as u64);
                        self.output.write_number(b"Browser paste enabled: ",read as u64);
                        self.output.write_number(b"Browser copy/cut enabled: ",write as u64);return Ok(());
                    },
                    b"ttl" if count==4=>{
                        let value=core::str::from_utf8(w.get(3).unwrap()).map_err(|_|Error::Invalid)?;
                        ttl=value.parse::<u32>().map_err(|_|Error::Invalid)?;
                    },
                    b"browser-read"|b"browser-write" if count==4=>{
                        let enabled=match w.get(3) {Some(b"on")=>true,Some(b"off")=>false,_=>return Err(Error::Invalid)};
                        if option==b"browser-read" {read=enabled;}else{write=enabled;}
                    },
                    _=>return Err(Error::Invalid),
                }
                if !clipboard::with_shared(|c|c.configure(self.current_session.0,ttl,read,write,now_ms())) {return Err(Error::Invalid);}
                self.output.write_line(b"Clipboard updated for this session.");
            },
            b"private" if count==3=>{
                let enabled=match w.get(2) {Some(b"on")=>true,Some(b"off")=>false,_=>return Err(Error::Invalid)};
                self.command_history.set_private(enabled);
                self.output.write_line(if enabled {b"Private command mode on; history erased and command echo disabled."}else{b"Private command mode off."});
            },
            b"history"=>match w.get(2) {
                Some(b"clear") if count==3=>{self.command_history.clear();self.remote_history_clear=true;self.output.write_line(b"Command history erased.");},
                Some(b"find") if count==4=>{
                    let mut before=work::HISTORY;let mut found=0;
                    while found<OUTPUT_ROWS {
                        let Some((index,entry))=self.command_history.search(w.get(3).unwrap(),before) else {break;};
                        self.output.write_line(entry.text());before=index;found+=1;
                    }
                    if found==0 {self.output.write_line(b"No matching retained commands.");}
                },_=>return Err(Error::Invalid),
            },
            b"checksum" if count==3=>{
                let mut bytes=[0;work::CONTENT];let n=files.read(w.get(2).unwrap(),&mut bytes)?;
                let hash=work::checksum(&bytes[..n]);self.workplace_digest(hash);
                self.output.write_hex(b"SHA256: ",&hash);
            },
            b"compare" if count==4=>{
                let mut left=[0;work::CONTENT];let mut right=[0;work::CONTENT];
                let a=files.read(w.get(2).unwrap(),&mut left)?;let b=files.read(w.get(3).unwrap(),&mut right)?;
                let result=work::compare(&left[..a],&right[..b]);
                self.workplace_result[3]=result.same as u64;self.workplace_result[4]=a as u64;self.workplace_result[5]=b as u64;
                self.workplace_result[6]=result.first_difference.map_or(u64::MAX,|v|v as u64);
                self.output.write_line(if result.same {b"Files are byte-identical."}else{b"Files differ."});
                self.output.write_number(b"Left bytes: ",a as u64);self.output.write_number(b"Right bytes: ",b as u64);
                if let Some(at)=result.first_difference {self.output.write_number(b"First difference (byte offset): ",at as u64);}
            },
            b"backup" if count==4=>{
                if !self.workplace_authorized(true) {return Err(Error::Denied);}
                let digest=work::backup(&mut files,w.get(2).unwrap(),w.get(3).unwrap())?;
                self.workplace_digest(digest);
                self.output.write_line(b"Independent backup verified. Retain this digest for restore.");self.output.write_hex(b"SHA256: ",&digest);
            },
            b"restore" if count==5=>{
                if !self.workplace_authorized(true) {return Err(Error::Denied);}
                let digest=work::parse_digest(w.get(4).unwrap())?;
                let version=work::restore(&mut files,w.get(2).unwrap(),w.get(3).unwrap(),digest)?;
                self.workplace_result[3]=version as u64;
                self.output.write_number(b"Restored and verified version: ",version as u64);
                self.output.write_line(b"Previous target content remains in native object history.");
            },
            b"report" if count==3=>{
                if !self.workplace_authorized(true) {return Err(Error::Denied);}
                let path=w.get(2).unwrap();files.destination(path)?;
                let storage=crate::storage::storage_usage().ok();
                let tasks=crate::runtime::with_runtime(|r|r.task_manager.task_count(&r.execution) as u32);
                #[cfg(feature="native-browser")]
                let browser=Some(crate::runtime::browser::status());
                #[cfg(not(feature="native-browser"))]
                let browser:Option<(u32,u32,u64,u64)>=None;
                let report=work::SupportReport{architecture:if cfg!(target_arch="aarch64") {1}else{2},installed:!self.system.live_profile,
                    width:self.system.framebuffer_width as u32,height:self.system.framebuffer_height as u32,
                    ready_devices:self.system.ready_device_count() as u32,storage_used:storage.map(|s|s.0),storage_total:storage.map(|s|s.1),tasks,
                    browser_state:browser.map(|v|v.0),browser_error:browser.map(|v|v.1)};
                let mut bytes=[0;512];let n=report.json(&mut bytes)?;
                files.create(path,&bytes[..n])?;
                let mut verified=[0;512];let actual=files.read(path,&mut verified)?;
                if actual!=n || verified[..n]!=bytes[..n] {return Err(Error::Integrity);}
                self.workplace_result[3]=n as u64;self.workplace_result[4]=crate::storage::object::crc32(&verified[..n]) as u64;
                self.output.write_line(b"Redacted JSON support report saved and verified.");
            },
            _=>return Err(Error::Invalid),
        }Ok(())
    }
    // ------------------------=
    // FUNC: workplace_digest
    // DESC: Publishes the digest explicitly requested by an authenticated integrity command to read-only diagnostics.
    // ------------------=
    fn workplace_digest(&mut self,digest:[u8;32]) {
        for (i,word) in digest.chunks_exact(8).enumerate() {self.workplace_result[4+i]=u64::from_le_bytes(word.try_into().unwrap());}
    }
    // ------------------------=
    // FUNC: file_clipboard
    // DESC: Copies or stages a move using a full object identity; paste refuses stale sources and never overwrites collisions.
    // ------------------=
    pub(super) fn file_clipboard(&mut self,key:u8,state:crate::runtime::object_navigation::FileNavigatorState) {
        let result=(||->Result<(),Error>{
            let mut files=NativeFiles{owner:self.current_user,session:self.current_session};
            if !files.authorized(key!=b'c') {return Err(Error::Denied);}
            if key==b'c' || key==b'x' {
                if (state.selected_index as usize)<crate::runtime::object_navigation::FILE_NAVIGATOR_NAVIGATION_ENTRY_COUNT {return Err(Error::Invalid);}
                let entry=navigator_child_nth(state.active_namespace_ref.as_bytes(),state.selected_index as usize).ok_or(Error::Invalid)?;
                let path=&entry.path[..entry.path_len as usize];let id=crate::storage::namespace_resolve(path).map_err(|_|Error::Storage)?;
                files.metadata(path,key==b'x')?;
                let mut value=[0;512];if path.len()+17>value.len() {return Err(Error::Capacity);}
                value[0]=(key==b'x') as u8;value[1..17].copy_from_slice(&id.0);value[17..17+path.len()].copy_from_slice(path);
                clipboard::with_shared(|c|c.write(self.current_session.0,ClipboardKind::ObjectRefs,&value[..17+path.len()],now_ms())).map_err(|_|Error::Invalid)?;
            }else if key==b'v' {
                let mut value=[0;512];let n=clipboard::with_shared(|c|c.read(self.current_session.0,ClipboardKind::ObjectRefs,&mut value,now_ms())).map_err(|_|Error::Invalid)?;
                if n<=17 || value[0]>1 {return Err(Error::Invalid);}
                let source=&value[17..n];let id=crate::storage::namespace_resolve(source).map_err(|_|Error::Storage)?;
                if id.0!=value[1..17] {return Err(Error::Conflict);}
                let destination=crate::runtime::object_navigation::namespace_child_path(state.active_namespace_ref.as_bytes(),
                    crate::runtime::object_navigation::namespace_basename(source)).map_err(|_|Error::Invalid)?;
                files.metadata(source,value[0]==1)?;
                files.destination(destination.as_bytes())?;
                if value[0]==1 {
                    crate::storage::namespace_move(source,destination.as_bytes()).map_err(|_|Error::Storage)?;
                    clipboard::with_shared(|c|c.clear());
                }else{files.copy(source,destination.as_bytes())?;}
            }else{return Err(Error::Invalid);}Ok(())
        })();
        let notice=if result.is_ok() {if key==b'v' {1}else if key==b'x' {2}else{3}} else {4};
        let _=crate::runtime::with_runtime(|r|{if let Some(n)=r.file_navigator.as_mut() {
            n.workplace_notice=notice;n.context_menu_open=false;
            if result.is_ok() && key==b'v' {n.cancel_edit();n.dialog_open=None;}
        }});
    }
}
