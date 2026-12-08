//! One boot-reserved coding weight window and arena, shared by verified models.
//! The active service is dropped and its workers joined before either region is reused.
use super::*;
use sha2::{Digest,Sha256};
#[no_mangle]
pub static mut INFINITY_CODING_MODEL_SNAPSHOT:[u64;10]=[0x494e46434f443031,1,0,0,0,0,0,0,0,0];
#[derive(Clone,Copy,PartialEq,Eq)]
enum Kind { Fast, Quality }
impl Kind {
    // ------------------------=
    // FUNC: length
    // DESC: Returns the immutable pinned artifact length for a coding slot.
    // ------------------=
    fn length(self)->usize {match self {Self::Fast=>4_683_073_536,Self::Quality=>7_206_168_928}}
    // ------------------------=
    // FUNC: id
    // DESC: Keeps the selected coding engine's registry identity explicit.
    // ------------------=
    fn id(self)->ModelId {match self {Self::Fast=>chat::CODER_MODEL_ID,Self::Quality=>chat::BONSAI_MODEL_ID}}
    // ------------------------=
    // FUNC: slot
    // DESC: Restricts on-demand reads to fixed installed coding payloads.
    // ------------------=
    fn slot(self)->u8 {match self {Self::Fast=>6,Self::Quality=>3}}
}
struct Loading {kind:Kind,reader:crate::storage::coding_payload::Reader,offset:usize,hash:Sha256,started:Option<u64>}
pub(super) struct Bank {
    bytes:usize,capacity:usize,arena:usize,arena_len:usize,
    current:Option<Kind>,loading:Option<Loading>,failed:Option<Kind>,selection:Kind,
}
impl AiRuntime {
    // ------------------------=
    // FUNC: load_coding_bank
    // DESC: Transfers exclusive boot memory ownership to the coding bank and admits its initial pinned model without borrowing Hermes or speech memory.
    // ------------------=
    pub fn load_coding_bank(&mut self,bytes:&'static mut[u8],arena:&'static mut[u8])->bool {
        if self.coding.is_some() || self.coding_bank.is_some() || bytes.len()!=7_206_168_928 || arena.len()<1280*1024*1024 {return false;}
        let fast=qwen::gguf::Model::parse(bytes).ok().and_then(|model|model.metadata(b"general.architecture").ok())
            .is_some_and(|(kind,mut value)|kind==8 && value.string().is_ok_and(|name|name==b"qwen2"));
        let kind=if fast {Kind::Fast}else{Kind::Quality};
        let bank=Bank{bytes:bytes.as_mut_ptr()as usize,capacity:bytes.len(),arena:arena.as_mut_ptr()as usize,
            arena_len:arena.len(),current:None,loading:None,failed:None,selection:kind};
        let service=if fast {qwen::service::Service::load_coder(&bytes[..kind.length()],arena)}
            else {qwen::service::Service::load_bonsai(bytes,arena)};
        self.coding_bank=Some(bank);
        match service {Ok(service)=>self.publish_coding_service(kind,service),Err(_)=>{self.coding_bank.as_mut().unwrap().failed=Some(kind);false}}
    }
    // ------------------------=
    // FUNC: publish_coding_service
    // DESC: Publishes readiness only after complete artifact verification and native engine admission.
    // ------------------=
    fn publish_coding_service(&mut self,kind:Kind,service:qwen::service::Service)->bool {
        let descriptor=ModelDescriptor{id:kind.id(),version:1,provider:model::LOCAL_PROVIDER_ID,
            adapter:RuntimeAdapter::InfinityNative,capabilities:CAP_CODING,size:kind.length()as u64,
            requirements:ModelRequirements{memory_bytes:service.allocated_bytes as u64,backend:BackendClass::Cpu,minimum_backend_version:1},
            trust:TrustState::SystemVerified,object_ref:[0;16],install_state:InstallState::Loaded,
            install_class:InstallClass::SystemOptional,checksum:if kind==Kind::Fast {0xf7879250}else{0x16dc0739},private_data_eligible:true};
        if self.models.register(descriptor).is_err(){return false;}
        self.coding=Some(service);
        if let Some(bank)=self.coding_bank.as_mut(){bank.current=Some(kind);bank.failed=None;}
        true
    }
    // ------------------------=
    // FUNC: poll_coding_bank
    // DESC: Loads a selected model in bounded native disk/hash slices, never replacing an active generation or touching another inference lease.
    // ------------------=
    pub(super) fn poll_coding_bank(&mut self)->bool {
        let changed=self.advance_coding_bank();
        let bank=self.coding_bank.as_ref();
        let loading=bank.and_then(|bank|bank.loading.as_ref());
        let current=self.coding.as_ref().map_or(0,|service|if service.is_coder(){chat::CODER_MODEL_ID}else{chat::BONSAI_MODEL_ID});
        unsafe {
            let out=core::ptr::addr_of_mut!(INFINITY_CODING_MODEL_SNAPSHOT).cast::<u64>();
            let sequence=out.add(2).read_volatile().wrapping_add(2)&!1;out.add(2).write_volatile(sequence|1);
            for (index,value) in [current as u64,loading.map_or(0,|load|load.kind.id() as u64),loading.map_or(0,|load|load.offset as u64),
                loading.map_or(0,|load|load.kind.length()as u64),bank.and_then(|bank|bank.failed).map_or(0,Kind::id) as u64].into_iter().enumerate(){out.add(index+3).write_volatile(value);}
            core::sync::atomic::fence(core::sync::atomic::Ordering::Release);out.add(9).write_volatile(sequence);out.add(2).write_volatile(sequence);
        }
        changed
    }
    // ------------------------=
    // FUNC: advance_coding_bank
    // DESC: Advances an idle coding-model switch with exclusive memory ownership and a finite deadline.
    // ------------------=
    fn advance_coding_bank(&mut self)->bool {
        let wanted=if self.chat.selected_model()==chat::BONSAI_MODEL_ID {Kind::Quality}else{Kind::Fast};
        let Some(bank)=self.coding_bank.as_mut()else{return false;};
        if bank.selection!=wanted {bank.selection=wanted;bank.failed=None;}
        if bank.loading.is_none() {
            if bank.current==Some(wanted) || bank.failed==Some(wanted) || self.app_owner.is_some()
                || self.application_agent.is_some() || self.intelligence_goal.is_some() || self.execution.busy()
                || self.qwen.as_ref().is_some_and(|s|s.busy()) || self.coding.as_ref().is_some_and(|s|s.busy()) {return false;}
            let Ok(reader)=crate::storage::open_coding_payload(wanted.slot(),wanted.length()as u64) else {bank.failed=Some(wanted);return true;};
            if let Some(hermes)=self.qwen.as_mut(){hermes.pause_idle_prefix();}
            // All coding and Hermes matrix readers have now joined. Only this
            // owner can recover the raw boot regions after dropping the service.
            drop(self.coding.take());
            if let Some(old)=bank.current.take(){let _=self.models.unload(old.id());}
            bank.loading=Some(Loading{kind:wanted,reader,offset:0,hash:Sha256::new(),started:crate::ui::performance::monotonic_ns()});
        }
        if self.qwen.as_ref().is_some_and(|service|service.busy()){return false;}
        let loading=bank.loading.as_mut().unwrap();
        if loading.started.zip(crate::ui::performance::monotonic_ns()).is_some_and(|(a,b)|b.saturating_sub(a)>300_000_000_000) {
            bank.failed=Some(loading.kind);bank.loading=None;return true;
        }
        let mut budget=qwen::pump::PumpBudget::new(crate::ui::performance::monotonic_ns());
        let old_percent=loading.offset*100/loading.kind.length();
        for _ in 0..16 {
            if loading.offset==loading.kind.length() || !budget.next(crate::ui::performance::monotonic_ns()){break;}
            let count=(loading.kind.length()-loading.offset).min(65536);
            if loading.offset+count>bank.capacity {bank.failed=Some(loading.kind);bank.loading=None;return true;}
            // SAFETY: no coding service exists while loading. This single owner
            // mutates only its reserved weight window; Hermes has distinct pages.
            let out=unsafe{core::slice::from_raw_parts_mut((bank.bytes+loading.offset)as *mut u8,count)};
            if crate::storage::read_coding_payload(&mut loading.reader,out).is_err(){bank.failed=Some(loading.kind);bank.loading=None;return true;}
            loading.hash.update(&*out);loading.offset+=count;
        }
        if loading.offset<loading.kind.length(){return loading.offset*100/loading.kind.length()!=old_percent;}
        // Engine construction/reset may drain the shared LLM matrix queue, so
        // wait for an idle Hermes lease and park only its optional prefix work.
        if self.qwen.as_ref().is_some_and(|s|s.busy()) || self.app_owner.is_some(){return false;}
        if let Some(hermes)=self.qwen.as_mut(){hermes.pause_idle_prefix();}
        let loading=bank.loading.take().unwrap();let kind=loading.kind;let digest:[u8;32]=loading.hash.finalize().into();
        // SAFETY: the complete image was hashed in order as it was read into
        // this exclusive window. It cannot be mutated until the new service
        // has been dropped and all its workers joined on a subsequent switch.
        let service=unsafe{qwen::service::Service::load_verified_coding(
            core::slice::from_raw_parts(bank.bytes as *const u8,kind.length()),
            core::slice::from_raw_parts_mut(bank.arena as *mut u8,bank.arena_len),kind==Kind::Fast,digest)};
        match service {Ok(service)=>{self.publish_coding_service(kind,service);},Err(_)=>{self.coding_bank.as_mut().unwrap().failed=Some(kind);}}
        true
    }
    // ------------------------=
    // FUNC: coding_load_progress
    // DESC: Exposes actual bytes loaded for status without advertising an incomplete model as ready.
    // ------------------=
    pub fn coding_load_progress(&self)->Option<(ModelId,usize,usize)> {
        self.coding_bank.as_ref()?.loading.as_ref().map(|load|(load.kind.id(),load.offset,load.kind.length()))
    }
}

// ------------------------=
// FUNC: coding_status_label
// DESC: Formats the published model status without re-entering or mutably borrowing the runtime during painting.
// ------------------=
pub fn coding_status_label(selected:ModelId,out:&mut[u8])->usize {
    if !matches!(selected,chat::CODER_MODEL_ID|chat::BONSAI_MODEL_ID){return 0;}
    let mut state=[0u64;10];
    unsafe {let source=core::ptr::addr_of!(INFINITY_CODING_MODEL_SNAPSHOT).cast::<u64>();
        for (index,value) in state.iter_mut().enumerate(){*value=source.add(index).read_volatile();}}
    if state[2]!=state[9] || state[2]&1!=0{return 0;}
    let name=if selected==chat::CODER_MODEL_ID {"Qwen Coder"}else{"Bonsai 27B"};
    let selected=selected as u64;let mut writer=ProgressMessage{bytes:out,length:0};use core::fmt::Write;
    if state[4]==selected && state[6]!=0 {
        let _=write!(&mut writer,"{}: loading {}%",name,state[5]*100/state[6]);
    }else if state[7]==selected {
        let _=write!(&mut writer,"{}: load failed",name);
    }else if state[3]!=0 && state[3]!=selected {
        let _=write!(&mut writer,"{}: waiting for task",name);
    }
    writer.length
}
