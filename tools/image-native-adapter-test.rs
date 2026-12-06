#![allow(dead_code)]
//! Production image authorization/publication over real identities and ObjectStore; RGB is an explicit fixture.
#[path="../kernel/runtime/mod.rs"] mod runtime;
#[path="../kernel/ui/mod.rs"] mod ui;
#[path="../kernel/storage/spatial_path.rs"] mod spatial_path;
use runtime::ai::image_service::*;
#[path="../kernel/runtime/ai/image_service_native.rs"] mod adapter;
#[path="../kernel/core/console_image_delivery.rs"] mod delivery;
use std::{cell::RefCell,collections::BTreeMap,rc::Rc};
use storage::{BlockDevice,object::{self,ObjectStore,ObjectId,ObjectError,ObjectQueryRequest,Space,ObjectType}};

const SECTORS:u64=object::STORE_RELATIVE_LBA+32768;
#[derive(Clone)] struct Disk(Rc<RefCell<Sectors>>);
#[derive(Clone,Default)] struct Sectors {data:BTreeMap<u64,[u8;512]>,writes:usize,fail_after:Option<usize>}
impl BlockDevice for Disk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Supplies the bounded native ObjectStore sector geometry.
    // ------------------=
    fn block_count(&self)->u64 {SECTORS}
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads actual persisted sector bytes without synthesizing object metadata.
    // ------------------=
    fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool {if lba>=SECTORS{return false;}*out=self.0.borrow().data.get(&lba).copied().unwrap_or([0;512]);true}
    // ------------------------=
    // FUNC: write_sector
    // DESC: Injects failures at the device boundary after a precise number of successful native writes.
    // ------------------=
    fn write_sector(&mut self,lba:u64,bytes:&[u8;512])->bool {
        let mut sectors=self.0.borrow_mut();if lba>=SECTORS||sectors.fail_after.is_some_and(|n|sectors.writes>=n){return false;}
        sectors.data.insert(lba,*bytes);sectors.writes+=1;true
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Acknowledges the in-memory sector device while cold mounts discard all ObjectStore state.
    // ------------------=
    fn flush(&mut self)->bool {true}
}
thread_local! {static STORE:RefCell<Option<ObjectStore<Disk>>>=const{RefCell::new(None)};}
mod storage {
    include!("storage.rs");
    // ------------------------=
    // FUNC: with_store
    // DESC: Replaces only native device discovery with a serialized real ObjectStore instance.
    // ------------------=
    pub fn with_store<R>(read:impl FnOnce(&mut object::ObjectStore<super::Disk>)->R)->R {super::STORE.with(|slot|read(slot.borrow_mut().as_mut().unwrap()))}
    // ------------------------=
    // FUNC: provision_user_home
    // DESC: Mirrors the native adapter using actual identity display data and owned home materialization.
    // ------------------=
    pub fn provision_user_home(owner:[u8;16])->Result<object::user_home::Path,object::ObjectError> {
        let name=crate::runtime::with_runtime(|r|r.identity.user(crate::runtime::identity::StableId(owner)).map(|u|u.display_name))
            .flatten().ok_or(object::ObjectError::Unauthorized)?;
        with_store(|store|store.ensure_user_home(object::ObjectId(owner),name.as_bytes()))
    }
    // ------------------------=
    // FUNC: object_inspect_path
    // DESC: Resolves and inspects persisted namespace objects through the production store.
    // ------------------=
    pub fn object_inspect_path(path:&[u8])->Result<(object::ObjectMetadata,usize),object::ObjectError> {with_store(|store|store.inspect(store.resolve(path)?))}
    // ------------------------=
    // FUNC: object_save_download
    // DESC: Invokes the production capability policy and atomic Blob/MIME/namespace transaction.
    // ------------------=
    pub fn object_save_download<P:object::ObjectCapabilityPolicy>(request:object::DownloadCreateRequest<'_>,policy:&P)->Result<object::ObjectRef,object::ObjectError> {
        with_store(|store|object::ObjectService::new(store,policy).create_download(request))
    }
}
// ------------------------=
// FUNC: output_text
// DESC: Ignores runtime diagnostics; assertions inspect typed outcomes and persisted bytes.
// ------------------=
fn output_text(_:&[u8]){}
struct Engine {id:u64,phase:EnginePhase,releases:usize}
impl Backend for Engine {
    // ------------------------=
    // FUNC: start
    // DESC: Admits an explicitly synthetic RGB fixture without claiming model inference.
    // ------------------=
    fn start(&mut self,request:EngineRequest<'_>)->Result<(),Error>{self.id=request.id;self.phase=EnginePhase::Queued;Ok(())}
    // ------------------------=
    // FUNC: poll
    // DESC: Returns only the fixture stage selected by the behavioral case.
    // ------------------=
    fn poll(&mut self)->EngineSnapshot{EngineSnapshot{id:self.id,phase:self.phase,step:4,total_steps:4,peak_bytes:12,error:None}}
    // ------------------------=
    // FUNC: cancel
    // DESC: Models an acknowledged cancellation without entering persistence.
    // ------------------=
    fn cancel(&mut self,_:u64){self.phase=EnginePhase::Cancelled;}
    // ------------------------=
    // FUNC: output
    // DESC: Supplies known RGB channel bytes for native BMP serialization and remount comparison.
    // ------------------=
    fn output<R>(&mut self,id:u64,read:impl FnOnce(Image<'_>)->R)->Option<R>{(id==self.id).then(||read(Image{width:2,height:2,bytes:&[255,0,0,0,255,0,0,0,255,255,255,255]}))}
    // ------------------------=
    // FUNC: release
    // DESC: Counts terminal retirement to ensure failed publication releases its fixture once.
    // ------------------=
    fn release(&mut self,id:u64){assert_eq!(id,self.id);self.releases+=1;}
}
// ------------------------=
// FUNC: count_objects
// DESC: Counts actual live personal records to detect partially published Blob or MIME objects.
// ------------------=
fn count_objects()->usize {storage::with_store(|store|(0..).take_while(|i|store.query_nth(ObjectQueryRequest{kind:None,space:Some(Space::Personal),include_tombstones:false},*i).is_some()).count())}
// ------------------------=
// FUNC: assert_documents_location
// DESC: Resolves the artifact through its owner's real Documents namespace rather than accepting a path-prefix match.
// ------------------=
fn assert_documents_location(artifact:Artifact,owner:[u8;16]) {
    let directory=storage::provision_user_home(owner).unwrap().child(b"documents").unwrap();
    let name=artifact.path().rsplit(|byte|*byte==b'/').next().unwrap();
    let expected=directory.child(name).unwrap();
    assert_eq!(artifact.path(),expected.as_bytes());
    storage::with_store(|store|{
        let parent=store.resolve(directory.as_bytes()).unwrap();
        let metadata=store.metadata(parent).unwrap();
        assert_eq!(metadata.owner.0,owner);
        assert!(metadata.kind==ObjectType::NamespaceNode&&metadata.space==Space::Personal);
        assert_eq!(store.resolve(expected.as_bytes()).unwrap().0,artifact.object);
    });
}
// ------------------------=
// FUNC: assert_artifact
// DESC: Verifies actual owner/version, encoded pixels and related MIME metadata after independent mounts.
// ------------------=
fn assert_artifact(artifact:Artifact,owner:[u8;16]) {
    assert_documents_location(artifact,owner);
    storage::with_store(|store|{
        let id=store.resolve(artifact.path()).unwrap();assert_eq!(id.0,artifact.object);
        let meta=store.metadata(id).unwrap();assert_eq!(meta.owner.0,owner);assert_eq!(meta.current_version,artifact.version);
        assert!(meta.kind==ObjectType::Blob&&meta.space==Space::Personal);
        let mut actual=[0;70];assert_eq!(store.read(id,Some(artifact.version),&mut actual),Ok(70));
        let mut expected=[0;70];assert_eq!(encode_bmp(Image{width:2,height:2,bytes:&[255,0,0,0,255,0,0,0,255,255,255,255]},&mut expected),Ok(70));assert_eq!(actual,expected);
        let relation=store.relationship_nth(id,0).unwrap();assert!(relation.kind==object::RelationshipType::References);
        let mime=store.metadata(relation.target.id).unwrap();assert_eq!(mime.owner.0,owner);assert!(mime.kind==ObjectType::Metadata);
        let mut bytes=[0;16];let n=store.read(relation.target.id,None,&mut bytes).unwrap();assert_eq!(&bytes[..n],b"image/bmp");
    });
}
// ------------------------=
// FUNC: assert_full_artifact
// DESC: Verifies the complete production-size PNG/BMP bytes, immutable version and owned MIME relationship through the real store.
// ------------------=
fn assert_full_artifact(artifact:Artifact,owner:[u8;16],expected:&[u8],format:Format) {
    assert_documents_location(artifact,owner);
    assert!(artifact.path().ends_with(format.extension()));
    storage::with_store(|store|{let id=store.resolve(artifact.path()).unwrap();assert_eq!(id.0,artifact.object);
        let metadata=store.metadata(id).unwrap();assert_eq!((metadata.owner.0,metadata.current_version,metadata.logical_size),(owner,artifact.version,expected.len() as u32));
        assert!(metadata.kind==ObjectType::Blob&&metadata.space==Space::Personal);
        let mut actual=vec![0;expected.len()];assert_eq!(store.read(id,Some(artifact.version),&mut actual),Ok(expected.len()));assert_eq!(actual,expected);
        let mime=store.relationship_nth(id,0).unwrap();assert!(mime.kind==object::RelationshipType::References);
        let metadata=store.metadata(mime.target.id).unwrap();assert_eq!(metadata.owner.0,owner);assert!(metadata.kind==ObjectType::Metadata);
        let mut bytes=[0;16];let n=store.read(mime.target.id,None,&mut bytes).unwrap();assert_eq!(&bytes[..n],format.mime());});
}
// ------------------------=
// FUNC: assert_output_routing
// DESC: Exercises the pinned production route and real terminal sink after focus loss, with mismatched request/session and revoked sink cases.
// ------------------=
fn assert_output_routing(actor:Actor) {
    use ui::command_terminal as terminal;
    terminal::mutate(|state|{*state=terminal::State::new();state.owner=actor.session;state.authorized=true;state.input[0]=0x78;state.input_length=1;state.cursor=1;});
    let route=delivery::Route{actor,correlation:42,terminal:true};
    assert_eq!(route.terminal(actor,42),Some(true));assert_eq!(route.terminal(actor,43),None);
    assert_eq!(route.terminal(Actor{session:[9;16],..actor},42),None);
    let before=terminal::inspect(|state|state.count);
    {let _capture=terminal::Capture::new(route.terminal(actor,42).unwrap_or(false));terminal::output(&[0x31,0x32,0x33]);}
    assert_eq!(terminal::inspect(|state|state.count),before+1);assert!(!terminal::inspect(|state|state.capture));
    terminal::inspect(|state|{assert_eq!(state.length(state.first),3);for(column,byte)in[0x31,0x32,0x33].into_iter().enumerate(){assert_eq!(state.byte(terminal::Position{row:state.first,column}),byte);}assert_eq!((state.input[0],state.input_length,state.cursor),(0x78,1,1));});
    {let _capture=terminal::Capture::new(route.terminal(actor,43).unwrap_or(false));terminal::output(&[4,5,6]);}
    assert_eq!(terminal::inspect(|state|state.count),before+1);
    terminal::mutate(|state|state.authorized=false);
    {let _capture=terminal::Capture::new(route.terminal(actor,42).unwrap_or(false));terminal::output(&[7,8,9]);}
    assert_eq!(terminal::inspect(|state|state.count),before+1);
}
// ------------------------=
// FUNC: assert_admission_receipts
// DESC: Exercises actual rejected submits and typed BSP receipts without starting workers, publishing jobs or interpreting rendered errors.
// ------------------=
fn assert_admission_receipts(actor:Actor) {
    let request=Request{format:Format::Bmp,actor,origin:Origin::Console,correlation:41,prompt:b"An image admission fixture",seed:1,width:1024,height:1024,deadline_ns:u64::MAX};
    let initial=unsafe{core::ptr::addr_of!(adapter::INFINITY_IMAGE_ADMISSION_SNAPSHOT).read_volatile()};
    let denied_actor=Actor{owner:[9;16],..actor};
    assert_eq!(adapter::submit(Request{actor:denied_actor,..request}),Err(Error::Denied));
    let denied=unsafe{core::ptr::addr_of!(adapter::INFINITY_IMAGE_ADMISSION_SNAPSHOT).read_volatile()};
    assert_eq!(&denied[..2],&[0x494d4741444d3031,1]);assert_eq!(denied[2],initial[2]+2);
    assert_eq!(denied[2],denied[23]);assert_eq!(denied[2]&1,0);assert_eq!(denied[3],41);
    assert_eq!(&denied[4..8],&[2,2,1,0]);assert_eq!(denied[12]&56,0);
    assert_eq!(denied[8],u64::from_le_bytes(denied_actor.owner[..8].try_into().unwrap()));
    assert_eq!(denied[9],u64::from_le_bytes(denied_actor.owner[8..].try_into().unwrap()));
    assert_eq!(&denied[13..16],&[0,0,0]);
    // This host fixture has no native image engine; availability fails before CPU admission.
    assert!(!runtime::ai::image_generation::backend::available());
    assert_eq!(adapter::submit(Request{correlation:42,..request}),Err(Error::Unavailable));
    let unavailable=unsafe{core::ptr::addr_of!(adapter::INFINITY_IMAGE_ADMISSION_SNAPSHOT).read_volatile()};
    assert_eq!(unavailable[2],denied[2]+2);assert_eq!(unavailable[2],unavailable[23]);assert_eq!(unavailable[2]&1,0);
    assert_eq!(unavailable[3],42);assert_eq!(&unavailable[4..8],&[2,2,4,0]);assert_eq!(unavailable[12]&59,0);
    assert_eq!(&unavailable[8..12],&[u64::from_le_bytes(actor.owner[..8].try_into().unwrap()),u64::from_le_bytes(actor.owner[8..].try_into().unwrap()),
        u64::from_le_bytes(actor.session[..8].try_into().unwrap()),u64::from_le_bytes(actor.session[8..].try_into().unwrap())]);
    assert_eq!(&unavailable[13..16],&[0,0,0]);assert_eq!(adapter::status(actor),Err(Error::NotFound));
    let job=unsafe{core::ptr::addr_of!(adapter::INFINITY_IMAGE_SERVICE_SNAPSHOT).read_volatile()};
    assert_eq!(job[3],0);assert_eq!(job[10],0);
}
// ------------------------=
// FUNC: run
// DESC: Exercises exact session grants, SSH revocation, atomic save failures and cold remount through the production image adapter.
// ------------------=
fn run() {
    use runtime::identity::*;
    runtime::initialize(false);
    let (user,local,other,remote,key)=runtime::with_runtime(|r|{
        r.identity.begin_onboarding().unwrap();r.identity.create_machine(b"Image adapter",0xaa64,1,1).unwrap();
        let user=r.identity.create_user(b"artist",b"Image Artist",2).unwrap();r.identity.create_password(user.id,b"adapter password",3).unwrap();r.identity.complete_onboarding().unwrap();
        let local=r.identity.create_session(user.id,b"adapter password",4).unwrap();let other=r.identity.create_session(user.id,b"adapter password",5).unwrap();
        let key=ed25519_dalek::SigningKey::from_bytes(&[7;32]).verifying_key().to_bytes();r.identity.manage_ssh_key_durable(local.id,user.id,key,false,6,|_|Ok(())).unwrap();
        let remote=r.identity.create_ssh_session(user.id,key,7).unwrap();(user,local,other,remote,key)
    }).unwrap();
    let actor=Actor{owner:user.id.0,session:local.id.0};let access=adapter::NativeAccess;assert!(access.allowed(actor));
    assert_admission_receipts(actor);
    assert_output_routing(actor);
    assert!(!access.allowed(Actor{owner:[9;16],session:local.id.0}));assert!(!access.allowed(Actor{owner:user.id.0,session:[8;16]}));
    runtime::with_runtime(|r|r.identity.update_ai_chat_preferences(user.id,user.id,false,0).unwrap());assert!(!access.allowed(actor));
    runtime::with_runtime(|r|r.identity.update_ai_chat_preferences(user.id,user.id,true,0).unwrap());
    let remote_actor=Actor{owner:user.id.0,session:remote.id.0};assert!(access.allowed(remote_actor));
    runtime::with_runtime(|r|r.identity.manage_ssh_key_durable(local.id,user.id,key,true,8,|_|Ok(())).unwrap());assert!(!access.allowed(remote_actor));
    let disk=Disk(Rc::new(RefCell::new(Sectors::default())));let store=ObjectStore::format(disk.clone(),0,SECTORS,[0x51;16]).unwrap();STORE.with(|s|*s.borrow_mut()=Some(store));
    let directory=storage::provision_user_home(actor.owner).unwrap().child(b"documents").unwrap();let before=count_objects();
    let request=Request{format:Format::Bmp,actor,origin:Origin::Widget,correlation:10,prompt:b"A red pixel fixture",seed:1,width:2,height:2,deadline_ns:u64::MAX};
    let mut manager=Manager::new();let mut engine=Engine{id:0,phase:EnginePhase::Queued,releases:0};let mut store=adapter::NativeStore;
    let id=manager.submit(request,&mut engine,&access).unwrap();
    assert_eq!(manager.status(Actor{owner:actor.owner,session:other.id.0},&access),Err(Error::NotFound));
    assert_eq!(manager.cancel(Actor{owner:actor.owner,session:other.id.0},id,&mut engine,&access),Err(Error::NotFound));
    engine.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut store,&access);assert_eq!(manager.status(actor,&access).unwrap().phase,Phase::Saving);assert_eq!(count_objects(),before);
    manager.poll(&mut engine,&mut store,&access);let completed=manager.status(actor,&access).unwrap();assert_eq!(completed.phase,Phase::Complete);
    let artifact=completed.artifact.unwrap();assert!(artifact.path().starts_with(directory.as_bytes()));assert_eq!(count_objects(),before+2);assert_eq!(engine.releases,1);assert_artifact(artifact,actor.owner);
    let full_rgb:Vec<u8>=(0..1024*1024*3).map(|index|((index*17+index/3072)%251)as u8).collect();
    let mut expected=vec![0;3_145_782];assert_eq!(encode_bmp(Image{width:1024,height:1024,bytes:&full_rgb},&mut expected),Ok(expected.len()));
    let full=store.save(Snapshot{width:1024,height:1024,id:completed.id+100,..completed},Image{width:1024,height:1024,bytes:&full_rgb}).unwrap();
    assert_eq!((full.width,full.height),(1024,1024));assert_full_artifact(full,actor.owner,&expected,Format::Bmp);
    let mut png_bytes=vec![0;encoding::MAX_ENCODED_BYTES];
    let png_length=Format::Png.encode(Image{width:1024,height:1024,bytes:&full_rgb},&mut png_bytes).unwrap();png_bytes.truncate(png_length);
    let png=store.save(Snapshot{format:Format::Png,width:1024,height:1024,id:completed.id+101,..completed},Image{width:1024,height:1024,bytes:&full_rgb}).unwrap();
    assert_full_artifact(png,actor.owner,&png_bytes,Format::Png);
    let second_actor=runtime::with_runtime(|r|{
        let user=r.identity.create_user(b"second-artist",b"Second Artist",9).unwrap();
        r.identity.create_password(user.id,b"second password",10).unwrap();
        let session=r.identity.create_session(user.id,b"second password",11).unwrap();
        Actor{owner:user.id.0,session:session.id.0}
    }).unwrap();
    let second=store.save(Snapshot{actor:second_actor,origin:Origin::Console,..completed},
        Image{width:2,height:2,bytes:&[255,0,0,0,255,0,0,0,255,255,255,255]}).unwrap();
    assert_ne!(second.object,artifact.object);assert_ne!(second.path(),artifact.path());
    assert_artifact(second,second_actor.owner);
    STORE.with(|s|*s.borrow_mut()=Some(ObjectStore::mount(disk.clone(),0).unwrap()));assert_full_artifact(full,actor.owner,&expected,Format::Bmp);assert_artifact(artifact,actor.owner);assert_artifact(second,second_actor.owner);
    assert_full_artifact(png,actor.owner,&png_bytes,Format::Png);
    let baseline=disk.0.borrow().data.clone();let committed_count=count_objects();
    for fail_after in [0,1,10] {
        let failure_disk=Disk(Rc::new(RefCell::new(Sectors{data:baseline.clone(),writes:0,fail_after:None})));
        STORE.with(|s|*s.borrow_mut()=Some(ObjectStore::mount(failure_disk.clone(),0).unwrap()));failure_disk.0.borrow_mut().fail_after=Some(fail_after);
        manager.submit(request,&mut engine,&access).unwrap();engine.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut store,&access);manager.poll(&mut engine,&mut store,&access);
        let failed=manager.status(actor,&access).unwrap();assert_eq!(failed.phase,Phase::Failed);assert_eq!(failed.error,Some(Error::Storage));assert!(failed.artifact.is_none());assert_eq!(count_objects(),committed_count);
        failure_disk.0.borrow_mut().fail_after=None;STORE.with(|s|*s.borrow_mut()=Some(ObjectStore::mount(failure_disk,0).unwrap()));assert_eq!(count_objects(),committed_count);assert_artifact(artifact,actor.owner);
    }
    let generation=storage::with_store(|s|s.generation());manager.submit(request,&mut engine,&access).unwrap();engine.phase=EnginePhase::Ready;manager.poll(&mut engine,&mut store,&access);
    runtime::with_runtime(|r|r.identity.lock_session(local.id,user.id).unwrap());manager.poll(&mut engine,&mut store,&access);manager.poll(&mut engine,&mut store,&access);
    assert_eq!(manager.status(actor,&access),Err(Error::Denied));assert_eq!(storage::with_store(|s|s.generation()),generation);assert_eq!(count_objects(),committed_count);
    assert_eq!(store.save(completed,Image{width:1,height:1,bytes:&[0;3]}),Err(Error::Denied));assert_artifact(artifact,actor.owner);
}
// ------------------------=
// FUNC: main
// DESC: Runs the serial real-store adapter fixture on the same bounded enlarged stack used by existing native-storage host tests.
// ------------------=
fn main(){std::thread::Builder::new().stack_size(16*1024*1024).spawn(run).unwrap().join().unwrap();println!("image native adapter: PASS");}
