//! Authenticated BSP-side launch and viewport synchronization for the native browser.
use super::*;
use infinity_browser_core::worker as abi;
use crate::runtime::{capability::CapabilityType,execution::SecurityIdentity};
struct Launch {owner:SecurityIdentity,url:[u8;2048],length:usize,stage:u8,size:(u32,u32),error_logged:bool}
static mut LAUNCH:Option<Launch>=None;
static mut INPUT:infinity_browser_core::input_queue::Queue<64>=infinity_browser_core::input_queue::Queue::new();
static mut POINTER:infinity_browser_core::pointer::Pointer=infinity_browser_core::pointer::Pointer::new();
static mut PICKED_DOWNLOAD:Option<(u64,u64)>=None;
static mut SAVED_FOLDER:Option<crate::ui::object_picker::Entry>=None;
static mut DOWNLOAD:Option<crate::runtime::browser::Download>=None;
static mut IMAGE_AUTO_SAVE:bool=false;
static mut CANCEL_ACK:u64=0;
static mut CONSENT:Option<Launch>=None;
static mut NEW_TABS:u8=0;
static mut FAVORITES:infinity_browser_core::favorites::Favorites=infinity_browser_core::favorites::Favorites::new();
static mut FAVORITES_OWNER:Option<[u8;16]>=None;
static mut FAVORITES_OFFSET:usize=0;
static mut FAVORITES_ERROR:u8=0;
static mut SETTINGS_OWNER:Option<[u8;16]>=None;

// ------------------------=
// FUNC: settings_sync
// DESC: Loads preferences on authenticated profile transitions without sharing state across users.
// ------------------=
fn settings_sync(console:&ConsoleRuntime,active:bool) {unsafe {
    let owner=if active {Some(console.current_user.0)}else{None};
    if SETTINGS_OWNER==owner {return;}SETTINGS_OWNER=owner;
    let mut settings=infinity_browser_core::settings::Settings::new();let mut notice=0;
    if active {let mut bytes=[0u8;6];
        match crate::storage::browser_settings(console.current_user.0,console.current_session.0,None,&mut bytes) {
            Ok(n)=>match infinity_browser_core::settings::Settings::decode(&bytes[..n]) {Some(s)=>settings=s,None=>notice=2},
            Err(crate::storage::object::ObjectError::NamespaceNotFound)=>{},Err(_)=>notice=2,
        }
    }
    crate::runtime::browser::settings_presentation(settings,false,notice,false);
}}
// ------------------------=
// FUNC: settings_action
// DESC: Applies native settings only after durable commit and requires confirmation before clearing favorites.
// ------------------=
fn settings_action(console:&ConsoleRuntime,index:usize) {
    if !favorites_sync(console) {return;}
    let v=crate::runtime::browser::presentation();let mut next=v.settings;
    if index==6 {crate::runtime::browser::settings_presentation(next,false,0,false);return;}
    if index==4 {
        if !v.settings_confirm {crate::runtime::browser::settings_presentation(next,true,0,true);return;}
        let mut empty=infinity_browser_core::favorites::Favorites::new();
        let _=empty.set_preferences(v.settings.search,v.settings.favorites);
        let ok=crate::storage::browser_favorites_save(console.current_user.0,console.current_session.0,empty.bytes()).is_ok();
        if ok {unsafe {FAVORITES=empty;FAVORITES_OFFSET=0;FAVORITES_ERROR=0;}favorites_sync(console);}
        crate::runtime::browser::settings_presentation(next,true,if ok {1}else{2},false);return;
    }
    match index {0..=2=>next.search=index as u8,7=>next.search=3,3=>next.favorites=!next.favorites,5=>next=infinity_browser_core::settings::Settings::new(),_=>return}
    let mut previous=[0u8;6];
    let ok=crate::storage::browser_settings(console.current_user.0,console.current_session.0,Some(&next.bytes()),&mut previous).is_ok();
    if ok {unsafe {FAVORITES_OWNER=None;}favorites_sync(console);}
    crate::runtime::browser::settings_presentation(if ok {next}else{v.settings},true,if ok {1}else{2},false);
}
// ------------------------=
// FUNC: settings_dimensions
// DESC: Computes settings scale and visible height from the same window geometry as painting.
// ------------------=
fn settings_dimensions(console:&ConsoleRuntime)->(u32,u32) {
    let s=console.browser_window_state();let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(s.x,s.y,s.width,s.height,s.maximized).window;
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1)) as u32;
    (viewport(console).map(|(_,h)|h).unwrap_or(320*scale),scale)
}

// ------------------------=
// FUNC: favorites_sync
// DESC: Loads only the active profile's durable favorites and preserves corrupt or unavailable objects untouched.
// ------------------=
fn favorites_sync(console:&ConsoleRuntime)->bool {unsafe {
    let active=crate::runtime::with_runtime(|runtime|(0..crate::runtime::identity::MAX_SESSIONS)
        .filter_map(|i|runtime.identity.session_nth(i)).any(|s|s.id==console.current_session&&s.user==console.current_user
        &&s.state==crate::runtime::identity::SessionState::Active)).unwrap_or(false);
    if !active {
        if (&mut *(&raw mut FAVORITES_OWNER)).take().is_some() { FAVORITES=infinity_browser_core::favorites::Favorites::new(); }
        FAVORITES_OFFSET=0;FAVORITES_ERROR=0;
    }
    else if FAVORITES_OWNER!=Some(console.current_user.0) {
        FAVORITES=infinity_browser_core::favorites::Favorites::new();FAVORITES_OFFSET=0;FAVORITES_ERROR=0;
        let mut bytes=[0u8;infinity_browser_core::favorites::BYTES];
        match crate::storage::browser_favorites_load(console.current_user.0,console.current_session.0,&mut bytes) {
            Ok(length)=>match infinity_browser_core::favorites::Favorites::decode(&bytes[..length]) {
                Ok(value)=>FAVORITES=value,Err(_)=>FAVORITES_ERROR=2,
            },
            Err(crate::storage::object::ObjectError::NamespaceNotFound)=>{},
            Err(_)=>FAVORITES_ERROR=3,
        }
        FAVORITES_OWNER=Some(console.current_user.0);
    }
    settings_sync(console,active);
    crate::runtime::browser::favorites_presentation(&*(&raw const FAVORITES),FAVORITES_OFFSET,FAVORITES_ERROR);active
}}
// ------------------------=
// FUNC: toggle_favorite
// DESC: Saves or removes the current destination only after an authenticated durable object commit succeeds.
// ------------------=
fn toggle_favorite(console:&ConsoleRuntime) {unsafe {
    if crate::runtime::browser::presentation().welcome_open {return;}
    if FAVORITES_ERROR==3 {FAVORITES_OWNER=None;}
    if !favorites_sync(console) || matches!(FAVORITES_ERROR,2|3) {return;}
    let view=crate::runtime::browser::presentation();let url=&view.address[..view.address_length];
    let mut next=FAVORITES;
    let result=if let Some(index)=next.find(url) {next.remove(index)} else {
        let title=if view.title_length>0 && !view.loading && view.error==0 {&view.title[..view.title_length]}else{url};
        let mut end=title.len().min(96);while core::str::from_utf8(&title[..end]).is_err() && end>0 {end-=1;}
        next.add(url,&title[..end])
    };
    match result {
        Ok(())=>if crate::storage::browser_favorites_save(console.current_user.0,console.current_session.0,next.bytes()).is_ok() {
            FAVORITES=next;FAVORITES_ERROR=0;FAVORITES_OFFSET=FAVORITES_OFFSET.min(next.count().saturating_sub(1));
        }else{FAVORITES_ERROR=1;},
        Err(infinity_browser_core::favorites::Error::Full)=>FAVORITES_ERROR=4,
        Err(_)=>FAVORITES_ERROR=5,
    }
    crate::runtime::browser::favorites_presentation(&*(&raw const FAVORITES),FAVORITES_OFFSET,FAVORITES_ERROR);
}}

// ------------------------=
// FUNC: open_home
// DESC: Opens a local start page for a new session while preserving an existing browser's tabs.
// ------------------=
pub(super) fn open_home(console:&mut ConsoleRuntime) {
    if !favorites_sync(console) {return;}
    if !console.ensure_app_task(crate::runtime::task_manager::IMAGE_BROWSER){return;}
    let resume=console.browser_window.visible || unsafe {(&*(&raw const LAUNCH)).as_ref()
        .is_some_and(|l|l.stage<3 && l.owner==SecurityIdentity(console.current_session.0))};
    if console.mode!=ConsoleMode::Desktop {console.enter_desktop();}
    console.store_active_app_window();console.desktop_app=DesktopAppKind::Browser;
    console.browser_window.visible=true;console.load_active_app_window();
    console.ai_chat_focus=0;console.shell_menu=0;
    if !resume {
        let v=crate::runtime::browser::presentation();
        crate::runtime::browser::settings_presentation(v.settings,false,0,false);
        crate::runtime::browser::chrome_menu_presentation(0,0);
        crate::runtime::browser::welcome_presentation(true,0,0);
    }
}
// ------------------------=
// FUNC: welcome_action
// DESC: Dispatches start-page controls to real address editing or persisted browser preferences.
// ------------------=
fn welcome_action(index:usize) {
    let v=crate::runtime::browser::presentation();
    crate::runtime::browser::welcome_presentation(true,index,v.welcome_scroll);
    if index==0 {crate::runtime::browser::focus_address(true);}
    else {crate::runtime::browser::focus_address(false);crate::runtime::browser::settings_position(6,0);
        crate::runtime::browser::settings_presentation(v.settings,true,v.settings_notice,false);}
}

// ------------------------=
// FUNC: request_access
// DESC: Opens the browser immediately under the signed-in user's Network Settings policy.
// ------------------=
pub(super) fn request_access(console:&mut ConsoleRuntime,url:&[u8]) {
    if url.len()>2048 || !console.ensure_app_task(crate::runtime::task_manager::IMAGE_BROWSER){return;}
    crate::runtime::browser::welcome_presentation(false,0,0);
    crate::runtime::browser::chrome_menu_presentation(0,0);
    favorites_sync(console);
    let view=crate::runtime::browser::presentation();
    crate::runtime::browser::settings_presentation(view.settings,false,view.settings_notice,false);
    if url.len()>2048 {return;}
    let mut consent=Launch{owner:SecurityIdentity(console.current_session.0),url:[0;2048],length:url.len(),stage:0,size:(0,0),error_logged:false};
    consent.url[..url.len()].copy_from_slice(url);
    unsafe {CONSENT=Some(consent);}
    if console.mode!=ConsoleMode::Desktop {console.enter_desktop();}
    console.store_active_app_window();console.desktop_app=DesktopAppKind::Browser;
    console.browser_window.visible=true;console.load_active_app_window();
    console.ai_chat_focus=0;console.shell_menu=0;
    approve_access(console);
}

// ------------------------=
// FUNC: approve_access
// DESC: Retries normal browser launch without overriding Network Settings restrictions.
// ------------------=
fn approve_access(console:&mut ConsoleRuntime) {unsafe {
    let Some(consent)=(&*(&raw const CONSENT)).as_ref() else {return;};
    if consent.owner!=SecurityIdentity(console.current_session.0) {CONSENT=None;crate::runtime::browser::permission_presentation(0);return;}
    let mut command=[0u8;2056];command[..8].copy_from_slice(b"browser ");
    command[8..8+consent.length].copy_from_slice(&consent.url[..consent.length]);let length=8+consent.length;
    crate::runtime::browser::permission_presentation(0);
    execute(console,&command[..length]);
}}

struct DownloadPolicy {owner:SecurityIdentity,capability:u64}
impl crate::storage::object::ObjectCapabilityPolicy for DownloadPolicy {
    // ------------------------=
    // FUNC: authorize
    // DESC: Revalidates only the ephemeral user-approved download creation authority at each object-service boundary.
    // ------------------=
    fn authorize(&self,operation:crate::storage::object::ObjectOperation,_:Option<crate::storage::object::ObjectRef>)->bool {
        use crate::storage::object::ObjectOperation as O;
        if !matches!(operation,O::Create|O::NamespaceAttach|O::RelationshipAttach) {return false;}
        let Some(now)=crate::runtime::node_client::clock() else {return false;};
        crate::runtime::with_runtime(|runtime|
            runtime.capabilities.validate(self.capability,self.owner,CapabilityType::ObjectWrite,0,1,0,now).is_ok()).unwrap_or(false)
    }
}

// ------------------------=
// FUNC: save_download
// DESC: Requires an active session and explicit native Save click before granting a one-operation object-write lease.
// ------------------=
pub(super) fn save_download(console:&ConsoleRuntime, destination:Option<&[u8]>)->bool {unsafe {
    let Some(download)=(&*(&raw const DOWNLOAD)).as_ref() else {return false;};
    if destination.is_some() && PICKED_DOWNLOAD != Some((download.generation,download.epoch)) {return false;}
    let owner=SecurityIdentity(console.current_session.0);
    if !(&*(&raw const LAUNCH)).as_ref().is_some_and(|launch|launch.owner==owner && launch.stage==2) {return false;}
    let now=crate::runtime::node_client::clock();
    let capability=crate::runtime::with_runtime(|runtime| {
        let active=(0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i|runtime.identity.session_nth(i))
            .any(|s|s.id==console.current_session&&s.user==console.current_user&&s.state==crate::runtime::identity::SessionState::Active);
        if !active {return None;}
        let now=now?;
        runtime.capabilities.grant(CapabilityType::ObjectWrite,0,1,0,owner,owner,Some(now.saturating_add(5)),0).ok()
    }).flatten();
    let Some(capability)=capability else {crate::runtime::browser::download_presentation(&download.name[..download.name_length],3);return false;};
    let policy=DownloadPolicy{owner,capability};
    let mut saved_name=[0u8;63];let mut saved_length=0;
    let saved=crate::runtime::browser::with_download_bytes(owner,download.length,|bytes|{
        for attempt in 0..100 {let(generated,length)=infinity_browser_core::download::destination(console.current_user.0,&download.name[..download.name_length],attempt);
            let path=destination.unwrap_or(&generated[..length]);
            let name=crate::runtime::object_navigation::namespace_basename(path);
            if destination.is_some() {
                let parent=&path[..path.len().saturating_sub(name.len()+1)];
                let Ok((meta,_))=crate::storage::object_inspect_path(parent) else {return false;};
                if meta.owner.0!=console.current_user.0 || meta.kind!=crate::storage::object::ObjectType::NamespaceNode
                    || meta.space!=crate::storage::object::Space::Personal {return false;}
            }
            let result=crate::storage::object_save_download(crate::storage::object::DownloadCreateRequest {
                name,content:bytes,path,media_type:&download.media_type[..download.type_length],
                owner:crate::storage::object::ObjectId(console.current_user.0),
            },&policy);
            match result {Ok(_)=>{saved_length=name.len();saved_name[..saved_length].copy_from_slice(name);
                let mut folder=crate::ui::object_picker::Entry::empty();
                folder.len=path.len()-name.len()-1;folder.path[..folder.len].copy_from_slice(&path[..folder.len]);SAVED_FOLDER=Some(folder);return true;},Err(crate::storage::object::ObjectError::NameConflict) if destination.is_none()=>{},Err(_)=>return false}
        }false
    }).unwrap_or(false);
    crate::runtime::with_runtime(|runtime|{let _=runtime.capabilities.retire_leaf(capability,owner);});
    crate::runtime::browser::download_presentation(if saved{&saved_name[..saved_length]}else{&download.name[..download.name_length]},if saved {2}else{3});
    if saved {PICKED_DOWNLOAD=None;DOWNLOAD=None;crate::runtime::browser::discard_download();}
    saved
}}

// ------------------------=
// FUNC: viewport
// DESC: Uses the same physical content bounds and scale as the browser painter.
// ------------------=
fn viewport(console:&ConsoleRuntime)->Option<(u32,u32)> {
    let state=console.browser_window_state();
    let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1));
    let layout=crate::ui::browser_start::chrome_layout(bounds.width,bounds.height,scale as u32)?.with_favorites(crate::runtime::browser::presentation().settings.favorites);
    Some((layout.content.width,layout.content.height))
}

// ------------------------=
// FUNC: execute
// DESC: Opens a native browser only for an active session already holding the required network capabilities.
// ------------------=
pub(super) fn execute(console:&mut ConsoleRuntime,command:&[u8])->bool {
    if command==b"browser status" {
        let (state,failure,generation,peak)=crate::runtime::browser::status();
        console.output.write_number(b"Browser worker state: ",state as u64);
        console.output.write_number(b"Browser failure: ",failure as u64);
        console.output.write_number(b"Browser generation: ",generation);
        console.output.write_number(b"Browser peak bytes: ",peak);
        console.output.write_number(b"Browser failed allocation bytes: ",crate::runtime::browser::INFINITY_BROWSER_FAILED_ALLOCATION.load(core::sync::atomic::Ordering::Acquire) as u64);
        console.output.write_number(b"Browser network failure: ",crate::drivers::browser_network::INFINITY_BROWSER_NETWORK_FAILURE.load(core::sync::atomic::Ordering::Acquire) as u64);
        console.output.write_number(b"Browser page error: ",crate::runtime::browser::presentation().error as u64);
        let (detail,length)=crate::runtime::browser::diagnostic();
        for line in detail[..length].split(|byte|*byte==b'\n').filter(|line|!line.is_empty()) {
            for part in line.chunks(LINE_CAPACITY) {console.output.write_line(part);}
        }
        return true;
    }
    if command==b"browser authorize" || command==b"browser authorize confirm=true" {
        geturl::authorize_for(console,command==b"browser authorize confirm=true",true);return true;
    }
    let Some(url)=command.strip_prefix(b"browser ") else {return false;};
    if url.len()>2048 || !(url.starts_with(b"https://") || url.starts_with(b"http://")) || core::str::from_utf8(url).is_err() {
        console.output.write_line(b"Usage: browser https://example.com/");return true;
    }
    crate::runtime::browser::welcome_presentation(false,0,0);
    let owner=SecurityIdentity(console.current_session.0);
    let now=crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000_000;
    let caps=crate::runtime::with_runtime(|runtime| {
        if !(0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i|runtime.identity.session_nth(i))
            .any(|s|s.id==console.current_session && s.user==console.current_user
                && s.state==crate::runtime::identity::SessionState::Active) {return None;}
        runtime.network.browser_authority(&mut runtime.capabilities,owner,true,now)
    }).flatten();
    let Some(caps)=caps else {
        crate::runtime::browser::permission_presentation(2);
        console.output.write_line(b"Browser access unavailable. Check your session and Network Settings.");return true;
    };
    if !console.ensure_app_task(crate::runtime::task_manager::IMAGE_BROWSER){return true;}
    let size=viewport(console);
    let restarting=matches!(crate::runtime::browser::status().0,3|4);
    let result=match size {
        Some((w,h)) if infinity_browser_core::startup::valid_viewport(w,h)=>unsafe {crate::runtime::browser::start(owner,caps)},
        _=>Err(infinity_browser_core::startup::Error::Viewport),
    };
    crate::runtime::browser::launch_presentation(url,result.err());
    if let Err(error)=result {
        let _ = crate::storage::app_errors::record(b"InfinityBrowser",super::certificate_time(console.system.firmware_runtime_services),
            "launch",format_args!("Browser worker startup error={}", error as u32));
        console.output.write_number(b"Native browser startup failure: ",error as u64);return true;
    }
    let size=size.unwrap();
    unsafe { CONSENT=None; }
    crate::runtime::browser::permission_presentation(0);
    let mut launch=Launch{owner,url:[0;2048],length:url.len(),stage:0,size,error_logged:false};
    launch.url[..url.len()].copy_from_slice(url);
    unsafe {
        if let Some(previous)=(&*(&raw const LAUNCH)).as_ref() {
            if !restarting && previous.owner==owner && previous.stage!=0 {
                // OPEN was already accepted. Preserve its last sent viewport so
                // a new navigation cannot accidentally suppress a pending resize.
                launch.stage=1;launch.size=previous.size;
            }
        }
        if launch.stage==0 {
            (&mut *(&raw mut INPUT)).clear();POINTER=infinity_browser_core::pointer::Pointer::new();
            if restarting {NEW_TABS=0;CANCEL_ACK=0;DOWNLOAD=None;IMAGE_AUTO_SAVE=false;crate::runtime::browser::discard_download();crate::runtime::browser::download_presentation(&[],0);}
        }
        LAUNCH=Some(launch);
    }
    if console.mode!=ConsoleMode::Desktop {console.enter_desktop();}
    console.store_active_app_window();console.desktop_app=DesktopAppKind::Browser;
    console.browser_window.visible=true;console.load_active_app_window();
    console.ai_chat_focus=0;console.shell_menu=0;
    console.app_window_dragging=false;console.app_window_resizing=None;
    poll(console);true
}

// ------------------------=
// FUNC: close
// DESC: Retains a close request until the worker mailbox accepts it, superseding pending navigation.
// ------------------=
pub(super) fn close() {unsafe {
    SAVED_FOLDER=None;PICKED_DOWNLOAD=None;
    crate::runtime::browser::welcome_presentation(false,0,0);
    crate::runtime::browser::chrome_menu_presentation(0,0);
    NEW_TABS=0;
    CONSENT=None;crate::runtime::browser::permission_presentation(0);
    DOWNLOAD=None;IMAGE_AUTO_SAVE=false;crate::runtime::browser::discard_download();crate::runtime::browser::download_presentation(&[],0);
    (&mut *(&raw mut INPUT)).clear();
    POINTER=infinity_browser_core::pointer::Pointer::new();
    if let Some(launch)=(&mut *(&raw mut LAUNCH)).as_mut() {launch.stage=3;}
}}

// ------------------------=
// FUNC: key
// DESC: Admits native text and editing keys as complete press/release pairs for focused web content.
// ------------------=
pub(super) fn key(console:&mut ConsoleRuntime,key:ConsoleKey) {
    let settings=crate::runtime::browser::presentation();
    use infinity_browser_core::shortcuts::{self,Action};
    let action=if let ConsoleKey::Shortcut(code)=key {shortcuts::resolve(code)}else{None};
    if let ConsoleKey::Shortcut(value @ (b'+'|b'='|b'-'|b'_'|b'0'))=key {
        let mut command=abi::Command::empty();command.kind=abi::ZOOM;
        command.x=match value {b'+'|b'='=>1,b'-'|b'_'=>-1,_=>0};
        if enqueue(console,command) {poll(console);}
        return;
    }
    if settings.chrome_menu!=0 {
        let count=match settings.chrome_menu {1=>3,4=>settings.tab_count.max(1),_=>1};
        match key {
            ConsoleKey::Escape=>crate::runtime::browser::chrome_menu_presentation(0,0),
            ConsoleKey::Down|ConsoleKey::Tab(false)=>crate::runtime::browser::chrome_menu_presentation(settings.chrome_menu,(settings.menu_focus+1)%count),
            ConsoleKey::Up|ConsoleKey::Tab(true)=>crate::runtime::browser::chrome_menu_presentation(settings.chrome_menu,(settings.menu_focus+count-1)%count),
            ConsoleKey::Enter|ConsoleKey::Character(b' ')=>menu_action(console,settings.chrome_menu,settings.menu_focus),
            _=>{},
        }return;
    }
    if matches!(key,ConsoleKey::Shortcut(b'f'|b'F')) {open_find();return;}
    if settings.find_open && !action.is_some_and(shortcuts::bypasses_field) {
        use infinity_browser_core::text_field::Key as K;
        let mut field=settings.find_editor;
        let before=field;
        match key {
            ConsoleKey::Escape=>{crate::runtime::browser::find_presentation(false,&[],0);find_page(console,0);return;},
            ConsoleKey::Tab(_)=>{crate::runtime::browser::find_presentation(false,&[],0);find_page(console,0);return;},
            ConsoleKey::Shortcut(b'a'|b'A')=>{field.key(K::SelectAll);},
            ConsoleKey::Shortcut(b'z')=>{field.key(K::Undo);},
            ConsoleKey::Shortcut(b'y'|b'Y'|b'Z')=>{field.key(K::Redo);},
            ConsoleKey::Shortcut(b'c'|b'C'|b'x'|b'X')=>{
                let (a,b)=field.selection();
                if a!=b && console.copy_workplace_text(&field.text()[a..b]) && matches!(key,ConsoleKey::Shortcut(b'x'|b'X')) {field.replace(&[]);}
            },
            ConsoleKey::Shortcut(b'v'|b'V')=>{
                let mut bytes=[0;crate::ui::clipboard::MAX_CLIPBOARD_BYTES];
                if let Ok(n)=console.read_workplace_text(&mut bytes) {field.replace(&bytes[..n]);}
            },
            ConsoleKey::Enter|ConsoleKey::Down=>{find_page(console,1);return;},
            ConsoleKey::Up=>{find_page(console,-1);return;},
            ConsoleKey::Backspace=>{field.key(K::Backspace);},
            ConsoleKey::Delete=>{field.key(K::Delete);},
            ConsoleKey::Left=>{field.key(K::Move(-1,false));},
            ConsoleKey::Right=>{field.key(K::Move(1,false));},
            ConsoleKey::Home=>{field.key(K::Move(-2,false));},
            ConsoleKey::End=>{field.key(K::Move(2,false));},
            ConsoleKey::SelectMove(d)=>{field.key(K::Move(match d {-3=>-2,3=>2,-1=>-1,1=>1,_=>0},true));},
            ConsoleKey::Character(c)=>{field.key(K::Character(c));},
            _=>return,
        }
        crate::runtime::browser::edit_find(field);
        if before.text()!=field.text() {find_page(console,0);}return;
    }
    if settings.settings_open {
        if matches!(key,ConsoleKey::Escape) {settings_action(console,6);}
        else if matches!(key,ConsoleKey::Enter|ConsoleKey::Character(b' ')) {settings_action(console,settings.settings_focus);}
        else if let ConsoleKey::Tab(reverse)=key {
            let focus=(settings.settings_focus+if reverse {7}else{1})%8;
            let (height,scale)=settings_dimensions(console);
            let r=crate::ui::browser_settings::control(infinity_browser_core::Viewport{x:0,y:0,width:viewport(console).map(|(w,_)|w).unwrap_or(760*scale),height},scale,focus);
            crate::runtime::browser::settings_position(focus,(r.y as u32+r.height+8*scale).saturating_sub(height));
        }
        return;
    }
    if let ConsoleKey::Shortcut(value)=key {
        let value=if let Some(Action::Edit(code))=action {code}else{value.to_ascii_lowercase()};
        if settings.address_focused && matches!(value,b'z'|b'y') {
            crate::runtime::browser::address_history(value==b'y');return;
        }
        if settings.address_focused && matches!(value,b'c'|b'x'|b'v') {
            if value==b'v' {
                let mut bytes=[0;crate::ui::clipboard::MAX_CLIPBOARD_BYTES];
                if let Ok(n)=console.read_workplace_text(&mut bytes) {crate::runtime::browser::paste_address(&bytes[..n]);}
            } else if settings.address_selected && console.copy_workplace_text(&settings.edit[..settings.edit_length]) && value==b'x' {
                crate::runtime::browser::edit_address(crate::ui::text_input::TextEditKey::Delete);
            }
            return;
        }
        if !settings.address_focused && matches!(value,b'c'|b'x'|b'v') {
            let allowed=crate::ui::clipboard::with_shared(|c|{let (_,read,write)=c.policy();
                c.authorized(console.current_session.0) && if value==b'v' {read}else{write}});
            if !allowed {return;}
        }
        let mut command=abi::Command::empty();
        if let Some(Action::Tab(reverse))=action {
            let Some(active)=settings.tabs[..settings.tab_count].iter().position(|tab|tab.id==settings.active_tab) else{return;};
            let Some(index)=shortcuts::adjacent_tab(active,settings.tab_count,reverse) else{return;};
            command.kind=abi::TAB_SELECT;command.a=settings.tabs[index].id;
            if enqueue(console,command) {poll(console);}return;
        }
        if let Some(Action::Page(named))=action {
            if !settings.address_focused && !settings.welcome_open {
                command.kind=abi::KEY;command.flags=abi::KEY_DOWN|abi::KEY_NAMED;command.a=named;
                send_key(console,command);
            }return;
        }
        match value {
            b'['=>{command.kind=abi::BACK;},
            b']'=>{command.kind=abi::FORWARD;},
            b'1'..=b'9'=>{
                let index=if value==b'9' {settings.tab_count.saturating_sub(1)}else{usize::from(value-b'1')};
                if index>=settings.tab_count {return;}
                command.kind=abi::TAB_SELECT;command.a=settings.tabs[index].id;
            },
            b'r'|0x86=>{command.kind=abi::RELOAD;},
            b'd'|b'D'=>{toggle_favorite(console);return;},
            b't'|b'T'=>{new_tab(console);return;},
            b'w'|b'W'=>{
                let view=crate::runtime::browser::presentation();
                if view.tab_count<=1 {console.close_desktop_app();return;}
                command.kind=abi::TAB_CLOSE;command.a=view.active_tab;
            },
            b'l'|b'L'=>{
                if settings.find_open {crate::runtime::browser::find_presentation(false,&[],0);find_page(console,0);}
                crate::runtime::browser::select_address();return;
            },
            b'a'|b'A' if crate::runtime::browser::presentation().address_focused=>{
                crate::runtime::browser::select_address();return;
            },
            b'a'|b'c'|b'x'|b'v'|b'z'|b'y' if !settings.address_focused && !settings.welcome_open=>{
                command.kind=abi::KEY;command.flags=abi::KEY_DOWN;
                command.a=u32::from(value);command.b=abi::MOD_CONTROL;
                send_key(console,command);return;
            },
            _=>return,
        }
        if enqueue(console,command) {poll(console);}
        return;
    }
    if crate::runtime::browser::presentation().address_focused {
        if matches!(key,ConsoleKey::Enter) {navigate_address(console);}
        else if matches!(key,ConsoleKey::Escape|ConsoleKey::Tab(_)) {crate::runtime::browser::focus_address(false);}
        else if let Some(key)=text_edit_key(key) {crate::runtime::browser::edit_address(key);}
        return;
    }
    if settings.welcome_open {
        match key {
            ConsoleKey::Tab(_)=>crate::runtime::browser::welcome_presentation(true,1-settings.welcome_focus,0),
            ConsoleKey::Enter|ConsoleKey::Character(b' ')=>welcome_action(settings.welcome_focus),
            _=>{},
        }return;
    }
    let mut down=abi::Command::empty();down.kind=abi::KEY;down.flags=abi::KEY_DOWN|abi::KEY_NAMED;
    down.a=match key {
        ConsoleKey::Character(c)=>{down.flags=abi::KEY_DOWN;u32::from(c)},
        ConsoleKey::Enter=>1,ConsoleKey::Tab(shift)=>{if shift {down.b=abi::MOD_SHIFT;}2},
        ConsoleKey::Backspace=>3,ConsoleKey::Delete=>4,ConsoleKey::Left=>5,ConsoleKey::Right=>6,
        ConsoleKey::Up=>7,ConsoleKey::Down=>8,ConsoleKey::Home=>9,ConsoleKey::End=>10,ConsoleKey::Escape=>11,
        ConsoleKey::SelectMove(direction)=>{
            down.b=abi::MOD_SHIFT;
            match direction {-1=>5,1=>6,-2=>7,2=>8,-3=>9,3=>10,_=>return}
        },
        _=>return,
    };
    send_key(console,down);
}

// ------------------------=
// FUNC: context_target
// DESC: Preserves text selection while routing native right-click actions to the address field or web viewport.
// ------------------=
pub(super) fn context_target(console:&ConsoleRuntime,p:crate::ui::geometry::Point)->Option<super::clipboard_menu::Target> {
    if console.desktop_app!=DesktopAppKind::Browser {return None;}
    let state=console.browser_window_state();if !state.visible {return None;}
    let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
    let view=crate::runtime::browser::presentation();if view.permission!=0 || view.settings_open {return None;}
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1));
    let layout=crate::ui::browser_start::chrome_layout(bounds.width,bounds.height,scale as u32)?.with_favorites(view.settings.favorites).with_download_list(if view.download_state==5{view.downloads_count}else{0});
    let (x,y)=(p.x-bounds.x,p.y-bounds.y);
    if layout.address.local(x,y).is_some() {
        crate::runtime::browser::focus_address(true);Some(super::clipboard_menu::Target::Address)
    }else if !view.welcome_open && !(view.download_state!=0 && layout.download_card.local(x,y).is_some()) && layout.content.local(x,y).is_some() {
        if let Some((cx,cy))=layout.content.local(x,y){let mut command=abi::Command::empty();command.kind=abi::IMAGE_TARGET;command.x=cx as i32;command.y=cy as i32;
            if enqueue(console,command){poll(console);}}
        crate::runtime::browser::focus_address(false);Some(super::clipboard_menu::Target::Browser)
    }else{None}
}
// ------------------------=
// FUNC: save_context_image
// DESC: Starts the captured image download only for an explicit authenticated native menu action.
// ------------------=
pub(super) fn save_context_image(console:&ConsoleRuntime){
    if unsafe{DOWNLOAD.is_some()||CANCEL_ACK!=0} || crate::runtime::browser::presentation().download_state==4 {return;}
    let mut command=abi::Command::empty();command.kind=abi::IMAGE_SAVE;
    if enqueue(console,command){unsafe{IMAGE_AUTO_SAVE=true;}poll(console);}
}
// ------------------------=
// FUNC: search_text
// DESC: Encodes explicit selected-text Google searches through the normal permission and navigation path.
// ------------------=
pub(super) fn search_text(console:&mut ConsoleRuntime,bytes:&[u8]) {
    let Ok(text)=core::str::from_utf8(bytes) else{return;};if text.trim().is_empty() {return;}
    let mut url=[0;2048];
    let Ok(length)=infinity_browser_core::omnibox::search(text,"https://www.google.com/search?q=",&mut url) else{return;};
    request_access(console,&url[..length]);
}
// ------------------------=
// FUNC: search_selection
// DESC: Sends an explicit user context-menu action to the focused engine selection.
// ------------------=
pub(super) fn search_selection(console:&ConsoleRuntime) {
    let mut command=abi::Command::empty();command.kind=abi::SEARCH_SELECTION;
    if enqueue(console,command) {poll(console);}
}

// ------------------------=
// FUNC: send_key
// DESC: Enqueues a complete modified key gesture without risking a stuck key under pressure.
// ------------------=
fn send_key(console:&mut ConsoleRuntime,mut down:abi::Command) {
    down.clipboard_epoch=crate::ui::clipboard::with_shared(|c|c.epoch(console.current_session.0));
    let mut up=down;up.flags&=!abi::KEY_DOWN;
    unsafe {
        let Some(launch)=(&*(&raw const LAUNCH)).as_ref() else{return;};
        if launch.stage!=2 || launch.owner!=SecurityIdentity(console.current_session.0) {return;}
        let accepted=(&mut *(&raw mut INPUT)).push_reserved(&[down,up],3);
        crate::runtime::browser::input_pressure(!accepted);
    }
    poll(console);
}

// ------------------------=
// FUNC: enqueue
// DESC: Admits a native chrome operation only into its authenticated active engine lifetime.
// ------------------=
fn enqueue(console:&ConsoleRuntime,command:abi::Command)->bool {unsafe {
    if command.kind==abi::RELOAD && matches!(crate::runtime::browser::status().0,3|4) {
        let Some(launch)=(&mut *core::ptr::addr_of_mut!(LAUNCH)).as_mut() else{return false;};
        let owner=SecurityIdentity(console.current_session.0);
        if launch.owner!=owner {return false;}
        let now=crate::ui::performance::monotonic_ns().unwrap_or(0)/1_000_000_000;
        let caps=crate::runtime::with_runtime(|runtime| {
            if !(0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i|runtime.identity.session_nth(i))
                .any(|session|session.id==console.current_session && session.user==console.current_user
                    && session.state==crate::runtime::identity::SessionState::Active) {return None;}
            runtime.network.browser_authority(&mut runtime.capabilities,owner,true,now)
        }).flatten();
        let Some(caps)=caps else {crate::runtime::browser::permission_presentation(2);return false;};
        if crate::runtime::browser::start(owner,caps).is_err() {return false;}
        let view=crate::runtime::browser::presentation();
        launch.length=view.address_length;launch.url[..launch.length].copy_from_slice(&view.address[..launch.length]);
        launch.stage=0;launch.error_logged=false;INPUT.clear();POINTER=infinity_browser_core::pointer::Pointer::new();NEW_TABS=0;CANCEL_ACK=0;DOWNLOAD=None;IMAGE_AUTO_SAVE=false;
        crate::runtime::browser::discard_download();
        crate::runtime::browser::download_presentation(&[],0);
        crate::runtime::browser::launch_presentation(&launch.url[..launch.length],None);
        return true;
    }
    let Some(launch)=(&*(&raw const LAUNCH)).as_ref() else{return false;};
    if launch.stage!=2 || launch.owner!=SecurityIdentity(console.current_session.0) {return false;}
    let accepted=(&mut *(&raw mut INPUT)).push_reserved(&[command],3);
    crate::runtime::browser::input_pressure(!accepted);
    if accepted && command.kind==abi::RELOAD {
        let view=crate::runtime::browser::presentation();
        crate::runtime::browser::launch_presentation(&view.address[..view.address_length],None);
    }
    accepted
}}

// ------------------------=
// FUNC: navigate_address
// DESC: Routes the current native address field through the same governed engine navigation queue.
// ------------------=
fn navigate_address(console:&mut ConsoleRuntime) {
    let view=crate::runtime::browser::presentation();
    let (bytes,length)=if view.address_focused {(&view.edit,view.edit_length)}else{(&view.address,view.address_length)};
    let mut command=abi::Command::empty();command.kind=abi::NAVIGATE;
    let Ok(input)=core::str::from_utf8(&bytes[..length]) else{return;};
    let Ok((_,length))=infinity_browser_core::omnibox::resolve(input,
        view.settings.search_prefix(),&mut command.text) else{return;};
    command.length=length as u32;
    let retained=unsafe {
        if matches!(crate::runtime::browser::status().0,3|4) {false}
        else if let Some(launch)=(&mut *(&raw mut LAUNCH)).as_mut().filter(|launch|
            launch.owner==SecurityIdentity(console.current_session.0) && launch.stage<3) {
            launch.url[..length].copy_from_slice(&command.text[..length]);
            launch.length=length;
            // Preserve OPEN during startup; otherwise retain NAVIGATE until
            // the worker accepts it. Older admitted input drains first.
            launch.stage=if launch.stage==0 {0}else{1};
            true
        } else {false}
    };
    if retained {
        crate::runtime::browser::launch_presentation(&command.text[..length],None);
        crate::runtime::browser::focus_address(false);poll(console);
    } else {
        request_access(console,&command.text[..length]);
    }
}

// ------------------------=
// FUNC: new_tab
// DESC: Retains add-tab gestures across worker startup and mailbox pressure instead of silently discarding clicks.
// ------------------=
fn new_tab(console:&mut ConsoleRuntime) {
    let view=crate::runtime::browser::presentation();
    crate::runtime::browser::settings_presentation(view.settings,false,view.settings_notice,false);
    unsafe {
        if (&*(&raw const LAUNCH)).as_ref().is_some_and(|launch|
            launch.owner==SecurityIdentity(console.current_session.0) && launch.stage<3) {
            NEW_TABS=NEW_TABS.saturating_add(1).min(8);
            poll(console);
            return;
        }
    }
    request_access(console,b"https://example.com/");
}

// ------------------------=
// FUNC: menu_action
// DESC: Routes visible menu entries to existing browser commands and the same persistent settings page.
// ------------------=
fn menu_action(console:&mut ConsoleRuntime,menu:u8,index:usize) {
    crate::runtime::browser::chrome_menu_presentation(0,0);
    if menu==3 && index==0 {open_find();}
    else if menu==4 {
        let v=crate::runtime::browser::presentation();
        if v.welcome_open {crate::runtime::browser::settings_presentation(v.settings,false,0,false);return;}
        if index<v.tab_count {let mut c=abi::Command::empty();c.kind=abi::TAB_SELECT;c.a=v.tabs[index].id;
            if enqueue(console,c) {poll(console);}}
    } else if menu==2 && index==0 {
        let v=crate::runtime::browser::presentation();crate::runtime::browser::settings_position(6,0);
        crate::runtime::browser::settings_presentation(v.settings,true,v.settings_notice,false);
    } else if menu==1 {
        let v=crate::runtime::browser::presentation();crate::runtime::browser::settings_presentation(v.settings,false,v.settings_notice,false);
        match index {0=>new_tab(console),1=>key(console,ConsoleKey::Shortcut(b'w')),2=>console.close_desktop_app(),_=>{}}
    }
}

// ------------------------=
// FUNC: open_find
// DESC: Focuses the current page's native search strip without sharing input with the document.
// ------------------=
fn open_find() {
    let v=crate::runtime::browser::presentation();
    crate::runtime::browser::settings_presentation(v.settings,false,v.settings_notice,false);
    crate::runtime::browser::focus_address(false);
    crate::runtime::browser::find_presentation(true,&v.find_text[..v.find_length],0);
    let mut field=v.find_editor;field.key(infinity_browser_core::text_field::Key::SelectAll);
    crate::runtime::browser::edit_find(field);
}

// ------------------------=
// FUNC: find_page
// DESC: Submits a bounded search to the active native engine with wraparound match navigation.
// ------------------=
fn find_page(console:&ConsoleRuntime,direction:i32) {
    let v=crate::runtime::browser::presentation();let count=v.find_result&65535;let current=v.find_result>>16;
    let index=if count==0 {0}else if direction<0 {(current+count-2)%count}else if direction>0 {current%count}else{0};
    let token=crate::runtime::browser::find_presentation(v.find_open,&v.find_text[..v.find_length],0);
    let mut c=abi::Command::empty();c.kind=abi::FIND;c.a=index;c.b=token;c.length=v.find_length as u32;
    c.text[..v.find_length].copy_from_slice(&v.find_text[..v.find_length]);
    if enqueue(console,c) {poll(console);}
}

// ------------------------=
// FUNC: chrome_pointer
// DESC: Hit-tests native chrome with the exact painter layout and keeps those clicks out of web content.
// ------------------=
pub(super) fn chrome_pointer(console:&mut ConsoleRuntime)->bool {
    use infinity_browser_core::layout::Control;
    let state=console.browser_window_state();
    let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1));
    let current=crate::runtime::browser::presentation();
    let Some(layout)=crate::ui::browser_start::chrome_layout(bounds.width,bounds.height,scale as u32).map(|layout|layout.with_tab_count(if current.welcome_open {1}else{current.tab_count}).with_favorites(current.settings.favorites).with_download_list(if current.download_state==5{current.downloads_count}else{0})) else{return false;};
    let x=(console.system.framebuffer_width as i64*i64::from(console.pointer_x)/1000) as i32-bounds.x;
    let y=(console.system.framebuffer_height as i64*i64::from(console.pointer_y)/1000) as i32-bounds.y;
    let view=crate::runtime::browser::presentation();
    for (r,menu) in [(layout.file_menu,1),(layout.settings_menu,2),(layout.edit_menu,3),(layout.view_menu,4)] {
        if r.local(x,y).is_some() {crate::runtime::browser::focus_address(false);
            crate::runtime::browser::chrome_menu_presentation(if view.chrome_menu==menu {0}else{menu},0);return true;}
    }
    if view.chrome_menu!=0 {
        for index in 0..if view.chrome_menu==4 {if view.welcome_open {1}else{view.tab_count}}else{3} {if layout.menu_item(view.chrome_menu,index).is_some_and(|r|r.local(x,y).is_some()) {
            menu_action(console,view.chrome_menu,index);return true;
        }}
        crate::runtime::browser::chrome_menu_presentation(0,0);return true;
    }
    if layout.menu.local(x,y).is_some() {
        crate::runtime::browser::settings_position(6,0);
        crate::runtime::browser::settings_presentation(view.settings,!view.settings_open,view.settings_notice,false);return true;
    }
    if view.find_open {
        for index in 0..4 {if layout.find_control(index).local(x,y).is_some() {
            match index {1=>find_page(console,-1),2=>find_page(console,1),3=>{crate::runtime::browser::find_presentation(false,&[],0);find_page(console,0);},_=>{}}
            return true;
        }}
    }
    if !view.settings_open && view.permission!=0 {
        if layout.download_save.local(x,y).is_some() {approve_access(console);}
        else if layout.download_discard.local(x,y).is_some() {console.close_desktop_app();}
        else if layout.close.local(x,y).is_some() {console.close_desktop_app();}
        return true;
    }
    if !view.settings_open && view.download_state!=0 && layout.download_card.local(x,y).is_some() {
        if layout.download_save.local(x,y).is_some() {
            if matches!(view.download_state,2|5){
                let Some(path)=crate::storage::provision_user_home(console.current_user.0).ok().and_then(|home|home.child(b"downloads")) else{return true;};
                let saved=unsafe{SAVED_FOLDER};
                let folder=if view.download_state==2 {saved.as_ref().map_or(path.as_bytes(),|entry|entry.bytes())}else{path.as_bytes()};
                let _=console.open_file_navigator_window(folder);}
            else if view.download_state!=4 {if let Some(download)=unsafe{(&*(&raw const DOWNLOAD)).as_ref()} {
                let Ok(home)=crate::storage::provision_user_home(console.current_user.0) else{return true;};
                let Some(folder)=home.child(b"downloads") else{return true;};
                let (safe,len)=infinity_browser_core::download::destination(console.current_user.0,&download.name[..download.name_length],0);
                console.editor_picker.set_location(folder.as_bytes());
                unsafe{PICKED_DOWNLOAD=Some((download.generation,download.epoch));}
                console.begin_file_picker(super::EditorDialog::BrowserSave);
                console.editor_picker.name.len=len-49;
                console.editor_picker.name.path[..len-49].copy_from_slice(&safe[49..len]);
                console.select_editor_picker_field(0);
                console.redraw();
            }else{save_context_image(console);}}
        }
        if layout.download_discard.local(x,y).is_some() && unsafe{CANCEL_ACK==0} {
            if matches!(view.download_state,2|5){crate::runtime::browser::download_presentation(&[],0);}
            else {let mut command=abi::Command::empty();command.kind=abi::DOWNLOAD_CANCEL;
                if enqueue(console,command){unsafe {CANCEL_ACK=crate::runtime::browser::download_cancel_ack().wrapping_add(1);DOWNLOAD=None;IMAGE_AUTO_SAVE=false;}
                    crate::runtime::browser::discard_download();crate::runtime::browser::download_presentation(&[],6);}}
        }
        return true;
    }
    let mut command=abi::Command::empty();
    let view=crate::runtime::browser::presentation();
    if view.settings_open && layout.content.local(x,y).is_some() {
        let content=infinity_browser_core::Viewport{y:layout.content.y-view.settings_scroll as i32,..layout.content};
        for index in 0..8 {if crate::ui::browser_settings::control(content,scale as u32,index).local(x,y).is_some() {
            settings_action(console,index);poll(console);break;
        }}return true;
    }
    if view.welcome_open && layout.content.local(x,y).is_some() {
        let welcome=infinity_browser_core::welcome::Layout::new(layout.content,scale as u32,view.welcome_scroll);
        use crate::ui::browser_start::Element;
        for (index, action) in [Element::Browse,Element::Settings].iter().enumerate().rev() {
            if action.placement(&welcome).local(x,y).is_some() {welcome_action(index);break;}
        }
        return true;
    }
    if view.welcome_open && layout.tab(0,1).is_some_and(|(_,close)|close.local(x,y).is_some()) {
        console.close_desktop_app();return true;
    }
    if layout.favorites.local(x,y).is_some() {
        for index in 0..layout.favorite_slots() {
            if layout.favorite_item(index).is_some_and(|r|r.local(x,y).is_some()) {
                if favorites_sync(console) {unsafe {
                    if let Some((url,_))=(&*(&raw const FAVORITES)).get(FAVORITES_OFFSET+index) {
                        let mut destination=[0u8;2048];let length=url.len();destination[..length].copy_from_slice(url);
                        request_access(console,&destination[..length]);
                    }
                }}return true;
            }
        }
    }
    for index in 0..if view.welcome_open {0}else{view.tab_count} {
        let Some((tab,close))=layout.tab(index,view.tab_count) else {continue;};
        if tab.local(x,y).is_some_and(|(x,y)|infinity_browser_core::tab_style::contains(tab.width,tab.height,x,y)) {
            crate::runtime::browser::settings_presentation(view.settings,false,view.settings_notice,false);
            if close.local(x,y).is_some() && view.tab_count==1 {console.close_desktop_app();return true;}
            command.kind=if close.local(x,y).is_some(){abi::TAB_CLOSE}else{abi::TAB_SELECT};
            command.a=view.tabs[index].id;
            if enqueue(console,command) {poll(console);}
            return true;
        }
    }
    let Some(control)=layout.hit(x,y) else{return false;};
    match control {
        Control::Favorite=>{toggle_favorite(console);return true;},
        Control::FavoritesPrevious|Control::FavoritesNext=>{unsafe {
            let slots=layout.favorite_slots();
            if control==Control::FavoritesPrevious {FAVORITES_OFFSET=FAVORITES_OFFSET.saturating_sub(slots);}
            else if FAVORITES_OFFSET+slots<view.favorite_count {FAVORITES_OFFSET+=slots;}
            favorites_sync(console);
        }return true;},
        Control::Address=>{crate::runtime::browser::settings_presentation(view.settings,false,view.settings_notice,false);crate::runtime::browser::focus_address(true);},
        Control::Go=>{crate::runtime::browser::settings_presentation(view.settings,false,view.settings_notice,false);navigate_address(console);},
        Control::Back=>{if view.settings_open {settings_action(console,6);return true;}if view.history&1!=0 {command.kind=abi::BACK;}},
        Control::Forward=>{if view.history&2!=0 {command.kind=abi::FORWARD;}},
        Control::Reload=>{
            if unsafe {LAUNCH.is_none()} {navigate_address(console);return true;}
            command.kind=abi::RELOAD;
        },
        Control::NewTab=>{new_tab(console);return true;},
        Control::Downloads=>{if view.download_state==0 {match crate::storage::browser_downloads(console.current_user.0,console.current_session.0){
            Ok((entries,count))=>{crate::runtime::browser::downloads_presentation(entries,count);crate::runtime::browser::download_presentation(b"Recent saved files - all files in your Downloads folder",5);},
            Err(_)=>crate::runtime::browser::download_presentation(b"Downloads storage unavailable",3),
        }}else if view.download_state==5 {crate::runtime::browser::download_presentation(&[],0);}return true;},
        Control::Minimize=>console.minimize_desktop_app(),
        Control::Maximize=>console.toggle_window_maximized(5),
        Control::Close=>console.close_desktop_app(),
        Control::Content=>{crate::runtime::browser::focus_address(false);return false;},
        Control::Menu=>{
            crate::runtime::browser::settings_presentation(view.settings,!view.settings_open,0,false);
        },
        _=>return false,
    }
    if command.kind!=0 && enqueue(console,command) {
        crate::runtime::browser::focus_address(false);poll(console);
    }
    true
}

// ------------------------=
// FUNC: scroll
// DESC: Maps desktop wheel input to viewport-local Servo coordinates without entering the engine on the UI CPU.
// ------------------=
pub(super) fn scroll(console:&ConsoleRuntime,vertical:i8)->bool {
    let view=crate::runtime::browser::presentation();
    if view.permission!=0 {return true;}
    if view.chrome_menu!=0 {return true;}
    if view.settings_open {
        let (height,scale)=settings_dimensions(console);
        let area=infinity_browser_core::Viewport{x:0,y:0,width:viewport(console).map(|(w,_)|w).unwrap_or(760*scale),height};
        let limit=crate::ui::browser_settings::page_height(area,scale).saturating_sub(height);
        let next=(view.settings_scroll as i32-vertical as i32*32*scale as i32).clamp(0,limit as i32) as u32;
        crate::runtime::browser::settings_position(view.settings_focus,next);return true;
    }
    if view.welcome_open {
        let (height,scale)=settings_dimensions(console);
        let s=console.browser_window_state();
        let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
        let bounds=system.desktop_app_window_geometry(s.x,s.y,s.width,s.height,s.maximized).window;
        let l=infinity_browser_core::welcome::Layout::new(infinity_browser_core::Viewport{x:0,y:0,width:bounds.width,height},scale,0);
        let limit=crate::ui::browser_start::page_height(&l).saturating_sub(height);
        let next=(view.welcome_scroll as i32-vertical as i32*32*scale as i32).clamp(0,limit as i32) as u32;
        crate::runtime::browser::welcome_presentation(true,view.welcome_focus,next);return true;
    }
    if vertical==0 {return false;}
    let state=console.browser_window_state();
    let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1));
    let view=crate::runtime::browser::presentation();
    let Some(layout)=crate::ui::browser_start::chrome_layout(bounds.width,bounds.height,scale as u32).map(|l|l.with_favorites(view.settings.favorites).with_download_list(if view.download_state==5{view.downloads_count}else{0})) else{return false;};
    let x=(console.system.framebuffer_width as i64*i64::from(console.pointer_x)/1000) as i32-bounds.x;
    let y=(console.system.framebuffer_height as i64*i64::from(console.pointer_y)/1000) as i32-bounds.y;
    if view.download_state!=0 && layout.download_card.local(x,y).is_some(){return true;}
    let Some((x,y))=layout.content.local(x,y) else{return false;};
    let Some(command)=infinity_browser_core::shortcuts::wheel_command(vertical,
        crate::drivers::input::modifiers::held(),x as i32,y as i32) else{return false;};
    unsafe {
        let Some(launch)=(&*(&raw const LAUNCH)).as_ref() else{return false;};
        if launch.stage!=2 || launch.owner!=SecurityIdentity(console.current_session.0) {return false;}
        crate::runtime::browser::input_pressure(!(&mut *(&raw mut INPUT)).push_reserved(&[command],3));
    }
    poll(console);true
}

// ------------------------=
// FUNC: pointer
// DESC: Translates desktop pointer packets to web coordinates and preserves captured releases outside the page.
// ------------------=
pub(super) fn pointer(console:&ConsoleRuntime,buttons:u8,capture_only:bool)->bool {
    let captured=unsafe {(&*(&raw const POINTER)).captured()};
    if capture_only && !captured {return false;}
    let state=console.browser_window_state();
    if !state.visible {return false;}
    let system=SystemLayout::new(console.system.framebuffer_width,console.system.framebuffer_height);
    let bounds=system.desktop_app_window_geometry(state.x,state.y,state.width,state.height,state.maximized).window;
    let scale=system.scale().max(1).min((bounds.width as usize/760).max(1));
    let view=crate::runtime::browser::presentation();
    if view.settings_open || view.welcome_open || view.permission!=0 {return false;}
    let Some(layout)=crate::ui::browser_start::chrome_layout(bounds.width,bounds.height,scale as u32).map(|l|l.with_tab_count(view.tab_count).with_favorites(view.settings.favorites).with_download_list(if view.download_state==5{view.downloads_count}else{0})) else{return false;};
    let x=(console.system.framebuffer_width as i64*i64::from(console.pointer_x)/1000) as i32-bounds.x;
    let y=(console.system.framebuffer_height as i64*i64::from(console.pointer_y)/1000) as i32-bounds.y;
    let mut hover=(0,false);
    if view.chrome_menu!=0 {
        for index in 0..if view.chrome_menu==4 {view.tab_count}else{3} {if layout.menu_item(view.chrome_menu,index).is_some_and(|r|r.local(x,y).is_some()) {
            crate::runtime::browser::chrome_menu_presentation(view.chrome_menu,index);break;
        }}return false;
    }
    if view.find_open && (0..4).any(|i|layout.find_control(i).local(x,y).is_some()) {return false;}
    if !captured {for index in 0..view.tab_count {
        let Some((tab,close))=layout.tab(index,view.tab_count) else {continue;};
        if tab.local(x,y).is_some_and(|(x,y)|infinity_browser_core::tab_style::contains(tab.width,tab.height,x,y)) {
            hover=(view.tabs[index].id,close.local(x,y).is_some());break;
        }
    }}
    crate::runtime::browser::hover_tab(hover.0,hover.1);
    let favorite_hover=if !captured {(0..layout.favorite_slots()).find(|index|
        view.favorite_offset+index<view.favorite_count && layout.favorite_item(*index).is_some_and(|r|r.local(x,y).is_some()))}else{None};
    crate::runtime::browser::hover_favorite(favorite_hover.map(|i|view.favorite_offset+i).unwrap_or(usize::MAX));
    if !captured && layout.content.local(x,y).is_none() {return false;}
    if !captured && view.download_state!=0 && layout.download_card.local(x,y).is_some() {return false;}
    unsafe {
        let Some(launch)=(&*(&raw const LAUNCH)).as_ref() else{return false;};
        if launch.stage!=2 || launch.owner!=SecurityIdentity(console.current_session.0) {return false;}
        let accepted=(&mut *(&raw mut POINTER)).update(&mut *(&raw mut INPUT),
            x-layout.content.x,y-layout.content.y,buttons);
        crate::runtime::browser::input_pressure(!accepted);
    }
    if buttons&7!=0 {crate::runtime::browser::focus_address(false);}
    // The regular browser service tick drains INPUT; pointer packets need no service poll.
    true
}

// ------------------------=
// FUNC: poll
// DESC: Sends bounded ordered launch/resize/close commands, retaining them unchanged under backpressure.
// ------------------=
pub(super) fn poll(console:&ConsoleRuntime) {
    favorites_sync(console);
    unsafe{if CANCEL_ACK!=0 {
        let owner=SecurityIdentity(console.current_session.0);
        if crate::runtime::browser::take_download(owner).is_some(){crate::runtime::browser::discard_download();}
        if crate::runtime::browser::download_cancel_ack()>=CANCEL_ACK{CANCEL_ACK=0;crate::runtime::browser::download_presentation(&[],0);}
    }}
    if unsafe{IMAGE_AUTO_SAVE && DOWNLOAD.is_some()}{save_download(console,None);unsafe{IMAGE_AUTO_SAVE=false;}}
    unsafe {
        let slot=&mut *(&raw mut LAUNCH);
        let Some(launch)=slot.as_mut() else {return;};
        if !launch.error_logged && launch.owner==SecurityIdentity(console.current_session.0) {
            let (state, failure, generation, peak) = crate::runtime::browser::status();
            if state == 3 {
                launch.error_logged = true;
                let _ = crate::storage::app_errors::record(b"InfinityBrowser",super::certificate_time(console.system.firmware_runtime_services),
                    "execution",format_args!("Browser worker failure={failure} generation={generation} peak_bytes={peak}"));
            }
        }
        if launch.stage==2 && CANCEL_ACK==0 && DOWNLOAD.is_none() && launch.owner==SecurityIdentity(console.current_session.0) {
            if let Some(value)=crate::runtime::browser::take_download(launch.owner) {
                crate::runtime::browser::download_presentation(&value.name[..value.name_length],1);DOWNLOAD=Some(value);
            }
        }
        if launch.owner!=SecurityIdentity(console.current_session.0) {
            NEW_TABS=0;
            DOWNLOAD=None;IMAGE_AUTO_SAVE=false;crate::runtime::browser::discard_download();crate::runtime::browser::download_presentation(&[],0);launch.stage=3;
        }
        if matches!(launch.stage,1|2) {
            (&mut *(&raw mut INPUT)).drain(16,|command|crate::runtime::browser::submit(launch.owner,command).is_ok());
            if launch.stage==1 && !(&*(&raw const INPUT)).is_empty() {return;}
        }
        for _ in 0..2 {
            let mut command=abi::Command::empty();
            match launch.stage {
                0=>{command.kind=abi::OPEN;command.a=launch.size.0;command.b=launch.size.1;},
                1=>{command.kind=abi::NAVIGATE;command.length=launch.length as u32;
                    command.text[..launch.length].copy_from_slice(&launch.url[..launch.length]);},
                2=>{
                    if NEW_TABS>0 {
                        command.kind=abi::TAB_CREATE;
                        if crate::runtime::browser::submit(launch.owner,command).is_ok() {NEW_TABS-=1;}
                        return;
                    }
                    let Some(size)=viewport(console) else {return;};
                    if size==launch.size || !infinity_browser_core::startup::valid_viewport(size.0,size.1) {return;}
                    command.kind=abi::RESIZE;command.a=size.0;command.b=size.1;
                },
                _=>command.kind=abi::CLOSE,
            }
            if crate::runtime::browser::submit(launch.owner,command).is_err() {return;}
            match launch.stage {
                0|1=>launch.stage+=1,
                2=>{launch.size=(command.a,command.b);return;},
                _=>{*slot=None;return;},
            }
        }
    }
}
