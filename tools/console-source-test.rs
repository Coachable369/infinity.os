//! Production source resolution against native identities, documents and transactional object storage.
#![allow(dead_code)]
#[path="../kernel/runtime/mod.rs"] mod runtime;
#[path="../kernel/ui/mod.rs"] mod ui;
use std::{cell::{Cell,RefCell},rc::Rc};
use runtime::identity::StableId;
use ui::{text_editor::TextDocument,app_assistant::editor_compile_intent::{self,SourceLanguage}};

mod storage {
    pub mod editor_objects { pub type MemoryRevision = Option<(super::object::ObjectId,u32)>; }
    include!("storage.rs");
    use super::{Cell,Disk,RefCell};
    thread_local! {
        pub static STORE:RefCell<Option<object::ObjectStore<Disk>>>=const{RefCell::new(None)};
        pub static CHANGE_DURING_READ:Cell<bool>=const{Cell::new(false)};
        pub static CATALOG_READS:Cell<usize>=const{Cell::new(0)};
    }
    // ------------------------=
    // FUNC: with_store
    // DESC: Executes production ObjectStore operations on one isolated native disk.
    // ------------------=
    pub fn with_store<T>(action:impl FnOnce(&mut object::ObjectStore<Disk>)->Result<T,object::ObjectError>)->Result<T,object::ObjectError>{
        STORE.with(|store|action(store.borrow_mut().as_mut().unwrap()))
    }
    // ------------------------=
    // FUNC: object_inspect_path
    // DESC: Supplies actual persisted owner, size, object identity and current version to the resolver.
    // ------------------=
    pub fn object_inspect_path(path:&[u8])->Result<(object::ObjectMetadata,usize),object::ObjectError>{
        with_store(|store|{let id=store.resolve(path)?;Ok((store.metadata(id)?,0))})
    }
    // ------------------------=
    // FUNC: object_read_path
    // DESC: Reads the requested immutable version and optionally commits a competing version before the resolver revalidates it.
    // ------------------=
    pub fn object_read_path(path:&[u8],version:Option<u32>,out:&mut[u8])->Result<(object::ObjectId,usize),object::ObjectError>{
        with_store(|store|{
            let id=store.resolve(path)?;let length=store.read(id,version,out)?;
            if CHANGE_DURING_READ.with(|change|change.replace(false)){store.write(id,b"print('concurrent edit')\n")?;}
            Ok((id,length))
        })
    }
    // ------------------------=
    // FUNC: namespace_list_nth
    // DESC: Enumerates the real native Documents namespace without test-side name selection.
    // ------------------=
    pub fn namespace_list_nth(prefix:&[u8],index:usize)->Result<Option<object::NamespaceListResult>,object::ObjectError>{
        with_store(|store|Ok(store.namespace_list_nth(prefix,index)))
    }
    // ------------------------=
    // FUNC: generated_app_catalog
    // DESC: Supplies an empty native catalog so unregistered document discovery is exercised independently of registration.
    // ------------------=
    pub fn generated_app_catalog(owner:[u8;16],_: [u8;16],update:Option<&runtime::generated_apps::Registry>)->Result<runtime::generated_apps::Registry,object::ObjectError>{
        assert!(update.is_none());CATALOG_READS.with(|count|count.set(count.get()+1));
        Ok(runtime::generated_apps::Registry::new(owner))
    }
    use crate::runtime;
}

#[derive(Clone)]struct Disk(Rc<RefCell<Vec<[u8;512]>>>);
impl storage::BlockDevice for Disk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Exposes the finite native fixture disk capacity.
    // ------------------=
    fn block_count(&self)->u64{self.0.borrow().len()as u64}
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads existing fixture sectors through the real block-device interface.
    // ------------------=
    fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool{
        if let Some(bytes)=self.0.borrow().get(lba as usize){*out=*bytes;true}else{false}
    }
    // ------------------------=
    // FUNC: write_sector
    // DESC: Persists native transaction sectors without extending the fixture disk.
    // ------------------=
    fn write_sector(&mut self,lba:u64,bytes:&[u8;512])->bool{
        if let Some(out)=self.0.borrow_mut().get_mut(lba as usize){*out=*bytes;true}else{false}
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Publishes completed in-memory writes to subsequent native reads.
    // ------------------=
    fn flush(&mut self)->bool{true}
}

struct Output { remote: Option<()> }
#[path="../kernel/core/console_editor_tabs.rs"] mod tabs;
struct ConsoleRuntime {
    output: Output, editor_tab:usize, editor_tab_mask:u8,
    editor_memory_revision:storage::editor_objects::MemoryRevision, editor_tools:ui::editor_tools::Presentation,
    editor_selection_dragging:bool, editor_scroll_dragging:bool,
    current_user:StableId,current_session:StableId,editor_document:TextDocument,
    editor_document_path:[u8;95],editor_document_path_length:usize,
    editor_document_name:[u8;47],editor_document_name_length:usize,editor_scroll_row:usize,
    editor_minimized:bool,opened:usize,detected:usize,
}
#[path="../kernel/core/console_source.rs"] mod source;
impl ConsoleRuntime {
    // ------------------------=
    // FUNC: reset_editor_generation
    // DESC: The source-resolution fixture has no asynchronous model requests.
    // ------------------=
    fn reset_editor_generation(&mut self) {}

    // ------------------------=
    // FUNC: new
    // DESC: Creates an empty retained editor for one actual authenticated identity.
    // ------------------=
    fn new(user:StableId,session:StableId)->Self{
        Self{output:Output{remote:None}, editor_tab:0, editor_tab_mask:1, editor_memory_revision:None,
            editor_tools:ui::editor_tools::Presentation::new(),editor_selection_dragging:false,editor_scroll_dragging:false,current_user:user,current_session:session,editor_document:TextDocument::new(),
            editor_document_path:[0;95],editor_document_path_length:0,editor_document_name:[0;47],
            editor_document_name_length:0,editor_scroll_row:0,editor_minimized:true,opened:0,detected:0}
    }
    // ------------------------=
    // FUNC: registered_application
    // DESC: Rejects unexpected registered-app routing in this unregistered-source fixture.
    // ------------------=
    fn registered_application(&self,_:&[u8],_:bool)->Result<runtime::generated_apps::Entry,&'static[u8]>{
        panic!("The source-only fixture has no registered applications")
    }
    // ------------------------=
    // FUNC: detect_editor_language
    // DESC: Records successful resolver admission into the normal editor language refresh.
    // ------------------=
    fn detect_editor_language(&mut self){self.detected+=1;}
    // ------------------------=
    // FUNC: open_text_editor
    // DESC: Records the actual resolver's editor-open side effect without simulating a separate source-selection algorithm.
    // ------------------=
    fn open_text_editor(&mut self){self.opened+=1;self.editor_minimized=false;}
    // ------------------------=
    // FUNC: assistant_revision
    // DESC: Uses the production document and path fingerprint contract for semantic intent context validation.
    // ------------------=
    fn assistant_revision(&self)->u64{
        ui::app_assistant::fingerprint(self.editor_document.bytes(),self.editor_document.cursor(),self.editor_document.selection())
            ^ui::app_assistant::fingerprint(&self.editor_document_path[..self.editor_document_path_length],0,None)
    }
    // ------------------------=
    // FUNC: load
    // DESC: Opens exact persisted bytes and path through the production TextDocument for subsequent current-buffer tests.
    // ------------------=
    fn load(&mut self,path:&[u8]){
        let mut bytes=[0;ui::text_editor::DOCUMENT_CAPACITY];
        let(_,length)=storage::object_read_path(path,None,&mut bytes).unwrap();
        assert!(self.editor_document.open(&bytes[..length]));
        self.editor_document_path[..path.len()].copy_from_slice(path);self.editor_document_path_length=path.len();
        let name=runtime::object_navigation::namespace_basename(path);
        self.editor_document_name[..name.len()].copy_from_slice(name);self.editor_document_name_length=name.len();
        self.editor_minimized=true;self.opened=0;self.detected=0;
    }
    // ------------------------=
    // FUNC: request
    // DESC: Passes the real typed update parser's target into the production resolver and rejects implicit launch authority.
    // ------------------=
    fn request(&mut self,text:&[u8])->Result<(SourceLanguage,[u8;16],u32),&'static[u8]>{
        let update=editor_compile_intent::update(text).expect("Explicit update intent");
        assert!(!update.launch);self.resolve_assistant_update_source(update.target)
    }
}

#[derive(Debug,PartialEq,Eq)]
struct EditorState {path:Vec<u8>,name:Vec<u8>,bytes:Vec<u8>,saved:bool,cursor:usize,selection:Option<(usize,usize)>,scroll:usize,minimized:bool,opened:usize,detected:usize}
// ------------------------=
// FUNC: editor_state
// DESC: Captures observable editor state so rejected or current-buffer resolution cannot hide an overwrite or window transition.
// ------------------=
fn editor_state(console:&ConsoleRuntime)->EditorState{
    EditorState{path:console.editor_document_path[..console.editor_document_path_length].to_vec(),
        name:console.editor_document_name[..console.editor_document_name_length].to_vec(),bytes:console.editor_document.bytes().to_vec(),
        saved:console.editor_document.is_saved(),cursor:console.editor_document.cursor(),selection:console.editor_document.selection(),
        scroll:console.editor_scroll_row,minimized:console.editor_minimized,opened:console.opened,detected:console.detected}
}
// ------------------------=
// FUNC: rejected_without_editor_mutation
// DESC: Asserts denial and unchanged editor state without inspecting user-facing diagnostic text.
// ------------------=
fn rejected_without_editor_mutation(console:&mut ConsoleRuntime,request:&[u8]){
    let before=editor_state(console);assert!(console.request(request).is_err());assert_eq!(editor_state(console),before);
}
// ------------------------=
// FUNC: output_text
// DESC: Ignores runtime diagnostics while verification uses typed results and persisted bytes.
// ------------------=
fn output_text(_:&[u8]){}

// ------------------------=
// FUNC: semantic_context_fences
// DESC: Revalidates trusted semantic context against actual source identity, saved version, dirty edits, selection and authenticated session without model-supplied paths.
// ------------------=
fn semantic_context_fences(console:&mut ConsoleRuntime,other:StableId,other_session:StableId){
    let context=console.current_assistant_source_context().unwrap();
    assert!(console.validate_assistant_source_context(&context));
    assert_eq!(context.owner,console.current_user.0);assert_eq!(context.session,console.current_session.0);
    assert_eq!(&context.path[..context.path_len],&console.editor_document_path[..console.editor_document_path_length]);
    assert_eq!(context.revision,console.assistant_revision());
    console.editor_minimized=false;assert!(console.validate_assistant_source_context(&context));
    console.editor_minimized=true;assert!(console.validate_assistant_source_context(&context));
    let user=console.current_user;let session=console.current_session;
    console.current_user=other;console.current_session=other_session;
    assert!(!console.validate_assistant_source_context(&context));
    assert!(console.current_assistant_source_context().is_none());
    console.current_user=user;console.current_session=other_session;
    assert!(!console.validate_assistant_source_context(&context));
    console.current_session=session;
    for field in 0..5 {
        let mut forged=context;
        match field {0=>forged.owner=other.0,1=>forged.session=other_session.0,2=>forged.object=[0x91;16],
            3=>forged.version=forged.version.saturating_add(1),_=>forged.revision^=1}
        assert!(!console.validate_assistant_source_context(&forged));
    }
    let mut forged=context;forged.path[..context.path_len].fill(b'x');
    assert!(!console.validate_assistant_source_context(&forged));
    console.editor_document.set_cursor(console.editor_document.bytes().len());
    assert!(console.editor_document.replace_selection(b"# semantic dirty context\n"));
    assert!(!console.validate_assistant_source_context(&context));
    let dirty=console.current_assistant_source_context().unwrap();
    assert_eq!(dirty.object,context.object);assert_eq!(dirty.version,context.version);
    assert_ne!(dirty.revision,context.revision);assert!(console.validate_assistant_source_context(&dirty));
    console.editor_document.select(0,3);assert!(!console.validate_assistant_source_context(&dirty));
    console.load(&context.path[..context.path_len]);
    let current=console.current_assistant_source_context().unwrap();
    storage::CHANGE_DURING_READ.with(|change|change.set(true));
    assert!(!console.validate_assistant_source_context(&current));
    assert!(!storage::CHANGE_DURING_READ.with(Cell::get));
    assert!(console.current_assistant_source_context().is_none());
    console.load(&context.path[..context.path_len]);
}

// ------------------------=
// FUNC: main
// DESC: Exercises exact generic and named updates, retained dirty buffers, ambiguous source search, identity isolation and stale-version rejection.
// ------------------=
fn main(){
    use runtime::identity::*;use storage::object::*;
    const CALC:&[u8]=b"/home/default/documents/calculator-1.py";
    const SECOND:&[u8]=b"/home/default/documents/calculator-2.py";
    const CALENDAR:&[u8]=b"/home/default/documents/calendar.py";
    const C_SOURCE:&[u8]=b"/home/default/documents/native-calculator.c";
    const SECRET:&[u8]=b"/home/default/documents/secret.py";
    const EXACT:&[u8]=b"update the app. Add simple sign, cosine calculations.";
    const SAVED:&[u8]=b"def add(a,b): return a+b\n";
    runtime::initialize(false);
    let(admin,local,member,ordinary)=runtime::with_runtime(|runtime|{
        runtime.identity.begin_onboarding().unwrap();runtime.identity.create_machine(b"Source Test",0xaa64,1,1).unwrap();
        let admin=runtime.identity.create_user(b"admin",b"Administrator",2).unwrap();
        runtime.identity.create_password(admin.id,b"admin password",3).unwrap();runtime.identity.complete_onboarding().unwrap();
        let local=runtime.identity.create_session(admin.id,b"admin password",4).unwrap();
        let member=match runtime.identity.manage_accounts(local.id,AccountRequest::CreateUser{handle:b"member",display_name:b"Member",password:b"member password",now:5}).unwrap(){AccountResult::User(user)=>user,_=>panic!()};
        let ordinary=runtime.identity.create_session(member.id,b"member password",6).unwrap();(admin,local,member,ordinary)
    }).unwrap();
    let sectors=STORE_RELATIVE_LBA as usize+32768;
    let mut store=ObjectStore::format(Disk(Rc::new(RefCell::new(vec![[0;512];sectors]))),0,sectors as u64,[0x73;16]).unwrap();
    for(path,owner,bytes)in[(CALC,admin.id.0,SAVED),(SECOND,admin.id.0,b"print(2)\n"),(CALENDAR,admin.id.0,b"print('calendar')\n"),
        (C_SOURCE,admin.id.0,b"int main(void){return 0;}\n"),(SECRET,member.id.0,b"print('private')\n")]{
        store.create_owned_attached(b"source fixture",ObjectType::Text,Space::Personal,bytes,path,ObjectId(owner)).unwrap();
    }
    storage::STORE.with(|slot|*slot.borrow_mut()=Some(store));
    let generation=storage::with_store(|store|Ok(store.generation())).unwrap();
    let receipt=storage::object_inspect_path(CALC).unwrap().0;
    let mut console=ConsoleRuntime::new(admin.id,local.id);console.load(CALC);
    console.editor_document.set_cursor(console.editor_document.bytes().len());
    assert!(console.editor_document.replace_selection(b"# unsaved algebra\n"));
    console.editor_scroll_row=4;
    for request in [EXACT,b"Update the app. Add simple sine and cosine calculations.",b"Update the application. Add sine calculations.",
        b"Update my program. Add cosine calculations.",b"Update this app. Add trigonometry.",b"Update the calculator app. Add simple algebra."]{
        let before=editor_state(&console);
        assert_eq!(console.request(request),Ok((SourceLanguage::Python,receipt.object.id.0,receipt.current_version)));
        assert_eq!(editor_state(&console),before);
    }
    assert_eq!(storage::CATALOG_READS.with(Cell::get),0);
    assert!(console.editor_document.undo());assert_eq!(console.editor_document.bytes(),SAVED);
    assert!(console.editor_document.redo());
    let draft = console.editor_document.bytes().to_vec();
    let original = console.editor_tab;
    assert!(console.request(b"Update the calendar app. Add reminders.").is_ok());
    assert_ne!(console.editor_tab,original);
    console.switch_editor_tab(original);
    assert_eq!(console.editor_document.bytes(),draft);
    assert!(!console.editor_document.is_saved());
    assert_eq!(console.editor_scroll_row,4);
    rejected_without_editor_mutation(&mut console,b"Update the weather app. Add forecasts.");
    console.load(CALC);
    rejected_without_editor_mutation(&mut console,b"Update the weather app. Add forecasts.");
    let calendar=storage::object_inspect_path(CALENDAR).unwrap().0;
    assert_eq!(console.request(b"Update the calendar app. Add reminders."),Ok((SourceLanguage::Python,calendar.object.id.0,calendar.current_version)));
    assert_eq!(&console.editor_document_path[..console.editor_document_path_length],CALENDAR);
    assert_eq!(console.opened,1);assert!(!console.editor_minimized);

    console.clear_editor_tabs();
    console=ConsoleRuntime::new(admin.id,local.id);
    rejected_without_editor_mutation(&mut console,EXACT);
    rejected_without_editor_mutation(&mut console,b"Update the calculator app. Add cosine.");
    rejected_without_editor_mutation(&mut console,b"Update the secret app. Add logging.");
    rejected_without_editor_mutation(&mut console,b"Update /home/default/documents/secret.py. Add logging.");
    let second=storage::object_inspect_path(SECOND).unwrap().0;
    assert_eq!(console.request(b"Update /home/default/documents/calculator-2.py. Add cosine."),Ok((SourceLanguage::Python,second.object.id.0,second.current_version)));
    console.load(C_SOURCE);let native=storage::object_inspect_path(C_SOURCE).unwrap().0;
    assert_eq!(console.request(EXACT),Ok((SourceLanguage::C,native.object.id.0,native.current_version)));

    console.load(CALC);console.current_user=member.id;console.current_session=ordinary.id;
    rejected_without_editor_mutation(&mut console,EXACT);
    rejected_without_editor_mutation(&mut console,b"Update /home/default/documents/calculator-1.py. Add cosine.");
    console.load(SECRET);let secret=storage::object_inspect_path(SECRET).unwrap().0;
    assert_eq!(console.request(EXACT),Ok((SourceLanguage::Python,secret.object.id.0,secret.current_version)));
    console.current_session=local.id;rejected_without_editor_mutation(&mut console,EXACT);
    console.current_user=admin.id;console.current_session=StableId::zero();console.load(CALC);
    rejected_without_editor_mutation(&mut console,EXACT);
    console.current_session=local.id;
    assert_eq!(storage::with_store(|store|Ok(store.generation())).unwrap(),generation);

    semantic_context_fences(&mut console,member.id,ordinary.id);
    storage::with_store(|store|store.write(receipt.object.id,b"print('new saved version')\n")).unwrap();
    rejected_without_editor_mutation(&mut console,EXACT);
    console.load(CALC);let before=editor_state(&console);
    storage::CHANGE_DURING_READ.with(|change|change.set(true));
    assert!(console.request(EXACT).is_err());assert_eq!(editor_state(&console),before);
    assert!(!storage::CHANGE_DURING_READ.with(Cell::get));
    let active = console.editor_tab;
    let original = console.editor_document.bytes().to_vec();
    while console.editor_tab_mask.count_ones() < ui::text_editor::TAB_LIMIT as u32 { assert!(console.new_editor_tab()); }
    assert!(!console.new_editor_tab());
    console.switch_editor_tab(active);
    assert_eq!(console.editor_document.bytes(),original);
    console.clear_editor_tabs();
    console.load(CALC);runtime::with_runtime(|runtime|runtime.identity.lock_session(local.id,admin.id).unwrap());
    rejected_without_editor_mutation(&mut console,EXACT);
}
