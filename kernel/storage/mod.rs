#[cfg(target_arch = "x86_64")]
mod ata;
#[cfg(feature = "installer")]
mod component_manifest;
#[cfg(feature = "installer")]
mod format;
#[cfg(feature = "installer")]
mod install_identity;
pub mod layout;
pub mod payload;
pub(crate) mod coding_payload;

// ------------------------=
// FUNC: open_coding_payload
// DESC: Opens a pinned coding shard stream on the mounted native installation disk.
// ------------------=
pub(crate) fn open_coding_payload(slot:u8,length:u64)->Result<coding_payload::Reader,object::ObjectError> {
    #[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    {with_store(|store|store.open_coding_payload(slot,length))}
    #[cfg(not(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64"))))]
    {let _=(slot,length);Err(object::ObjectError::SpaceUnavailable)}
}
// ------------------------=
// FUNC: read_coding_payload
// DESC: Performs one bounded read through the same native disk owner without exposing raw storage authority.
// ------------------=
pub(crate) fn read_coding_payload(reader:&mut coding_payload::Reader,out:&mut[u8])->Result<(),object::ObjectError> {
    #[cfg(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
    {with_store(|store|store.read_coding_payload(reader,out))}
    #[cfg(not(all(target_os="none",any(target_arch="aarch64",target_arch="x86_64"))))]
    {let _=(reader,out);Err(object::ObjectError::SpaceUnavailable)}
}
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
pub(crate) mod app_errors;
pub mod object;
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
// ------------------------=
// FUNC: append_fabric_log
// DESC: Commits a complete Fabric event using the bounded system journal writer.
// ------------------=
pub(crate) fn append_fabric_log(entry: &[u8]) -> Result<(), object::ObjectError> {
    with_store(|store| store.append_app_error(b"/Logs/fabric.log", entry))
}
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
pub(crate) mod ssh;
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
pub(crate) mod bluetooth;
mod hermes_memory_store;
pub(crate) mod aikit_memory;
pub(crate) mod editor_objects;
mod interactive_device;
use crate::runtime::ai::hermes_profile;
pub(crate) mod fabric;
pub(crate) mod fabric_pool_metadata;
pub(crate) mod fabric_pool_metadata_service;
pub(crate) mod fabric_pool_repair;
pub mod organization;
pub(crate) mod spatial_state;
#[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
pub(crate) mod launcher_preferences;
#[cfg(target_arch = "aarch64")]
mod uefi;

// ------------------------=
// FUNC: initialize_installation_identity
// DESC: Retains installation-only uniqueness during early boot independently of persistent networking identity; installed-only kernels retain no extra seed.
// ------------------=
pub fn initialize_installation_identity(entropy: &[u8; 32], valid: bool) {
    #[cfg(feature = "installer")]
    install_identity::initialize(entropy, valid);
    #[cfg(not(feature = "installer"))]
    let _ = (entropy, valid);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StorageDevice {
    pub identity: &'static [u8],
    pub model: [u8; 40],
    pub model_length: usize,
    pub blocks: u64,
    pub logical_block_size: u32,
    pub physical_block_size: u32,
    pub removable: bool,
    pub bus: &'static [u8],
    pub has_gpt: bool,
}

impl StorageDevice {
    // ------------------------=
    // FUNC: capacity_mib
    // DESC: Calculates and returns capacity mib.
    // ------------------=
    pub fn capacity_mib(&self) -> u64 {
        self.blocks.saturating_mul(self.logical_block_size as u64) / (1024 * 1024)
    }

    // ------------------------=
    // FUNC: model
    // DESC: Implements the model operation.
    // ------------------=
    pub fn model(&self) -> &[u8] {
        &self.model[..self.model_length]
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CurrentLayout {
    Empty,
    Gpt,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StorageStrategy {
    EntireDisk,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StorageProfile {
    SharedDynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateTimeConfiguration {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub time_zone_id: u16,
    pub utc_offset_minutes: i16,
}

impl DateTimeConfiguration {
    // ------------------------=
    // FUNC: utc_default
    // DESC: Supplies a valid UTC fallback when firmware does not expose a usable wall clock.
    // ------------------=
    pub const fn utc_default() -> Self {
        Self {
            year: 2026,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            time_zone_id: 6,
            utc_offset_minutes: 0,
        }
    }

    // ------------------------=
    // FUNC: is_valid
    // DESC: Validates the bounded calendar and UTC-offset fields stored by the installer.
    // ------------------=
    pub fn is_valid(&self) -> bool {
        (2020..=2199).contains(&self.year)
            && (1..=12).contains(&self.month)
            && self.day >= 1
            && self.day <= days_in_month(self.year, self.month)
            && self.hour <= 23
            && self.minute <= 59
            && self.second <= 59
            && self.time_zone_id >= 1
            && (-14 * 60..=14 * 60).contains(&self.utc_offset_minutes)
    }
}

// ------------------------=
// FUNC: days_in_month
// DESC: Returns the Gregorian day count for a validated year and month.
// ------------------=
pub const fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DestructiveConsequence {
    EraseEntireDevice,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PoolPlan {
    pub uuid: [u8; 16],
    pub member_count: u32,
    pub total_blocks: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SpacePlan {
    pub uuid: [u8; 16],
    pub name: &'static [u8],
    pub kind: u32,
    pub policy: u32,
    pub minimum_blocks: u64,
    pub quota_blocks: u64,
    pub state: u32,
    pub content_lba: u64,
    pub content_bytes: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct StorageProvisioningPlan {
    pub target: StorageDevice,
    pub current_layout: CurrentLayout,
    pub strategy: StorageStrategy,
    pub profile: StorageProfile,
    pub date_time: DateTimeConfiguration,
    pub consequence: DestructiveConsequence,
    pub destructive: bool,
    pub requires_efi_region: bool,
    pub alignment_blocks: u64,
    pub container_format_version: u32,
    pub disk_uuid: [u8; 16],
    pub esp_uuid: [u8; 16],
    pub container_uuid: [u8; 16],
    pub pool: PoolPlan,
    pub spaces: [SpacePlan; 4],
    pub esp_first_lba: u64,
    pub esp_last_lba: u64,
    pub container_first_lba: u64,
    pub container_last_lba: u64,
    pub kernel_lba: u64,
    pub expected_pool_blocks: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StorageError {
    NoDevice,
    InvalidPlan,
    InsufficientCapacity,
    Arithmetic,
    WriteGpt,
    WriteBootRegion,
    WriteContainer,
    WriteKernel,
    VerifyGpt,
    VerifyBootEnvironment,
    VerifyContainer,
    VerifyPool,
    VerifySpaces,
    VerifyKernel,
    WriteSystemGeneration,
    VerifySystemGeneration,
    VerifySystemManifest,
    VerifySystemComponents,
    ActivateGeneration,
    InstallationEntropyUnavailable,
}

pub struct StorageManager;

impl StorageManager {
    // ------------------------=
    // FUNC: discover
    // DESC: Implements the discover operation.
    // ------------------=
    pub fn discover() -> Option<StorageDevice> {
        #[cfg(all(target_arch = "x86_64", feature = "installer"))]
        {
            ata::discover()
        }
        #[cfg(all(target_arch = "aarch64", feature = "installer"))]
        {
            uefi::discover()
        }
        #[cfg(not(any(
            all(target_arch = "x86_64", feature = "installer"),
            all(target_arch = "aarch64", feature = "installer")
        )))]
        {
            None
        }
    }

    // ------------------------=
    // FUNC: plan_entire_disk
    // DESC: Implements the plan entire disk operation.
    // ------------------=
    pub fn plan_entire_disk(
        device: StorageDevice,
        profile: StorageProfile,
        date_time: DateTimeConfiguration,
    ) -> Result<StorageProvisioningPlan, StorageError> {
        #[cfg(feature = "installer")]
        {
            format::plan_entire_disk(device, profile, date_time)
        }
        #[cfg(not(feature = "installer"))]
        {
            let _ = (device, profile, date_time);
            Err(StorageError::NoDevice)
        }
    }

    // ------------------------=
    // FUNC: provision
    // DESC: Implements the provision operation.
    // ------------------=
    pub fn provision(plan: &StorageProvisioningPlan) -> Result<(), StorageError> {
        let mut ignore_progress = |_percent: u8, _label: &[u8]| {};
        Self::provision_with_progress(plan, &mut ignore_progress)
    }

    // ------------------------=
    // FUNC: provision_with_progress
    // DESC: Provisions a target while reporting only successfully reached installation checkpoints.
    // ------------------=
    pub fn provision_with_progress<F>(
        plan: &StorageProvisioningPlan,
        progress: &mut F,
    ) -> Result<(), StorageError>
    where
        F: FnMut(u8, &[u8]),
    {
        Self::provision_interactive(plan, progress, &mut || {})
    }

    // ------------------------=
    // FUNC: provision_interactive
    // DESC: Preserves exact destructive-plan checks and native writes while yielding bounded input-only work between disk operations.
    // ------------------=
    pub fn provision_interactive<F: FnMut(u8, &[u8]), H: FnMut()>(
        plan: &StorageProvisioningPlan, progress: &mut F, heartbeat: &mut H,
    ) -> Result<(), StorageError> {
        #[cfg(all(target_arch = "x86_64", feature = "installer"))]
        {
            let mut device = ata::AtaDevice::open().ok_or(StorageError::NoDevice)?;
            format::provision(&mut interactive_device::InteractiveDevice { device: &mut device, service: heartbeat, sectors: 0 }, plan, progress)
        }
        #[cfg(all(target_arch = "aarch64", feature = "installer"))]
        {
            let mut device = uefi::UefiBlockDevice::open().ok_or(StorageError::NoDevice)?;
            format::provision(&mut interactive_device::InteractiveDevice { device: &mut device, service: heartbeat, sectors: 0 }, plan, progress)
        }
        #[cfg(not(any(
            all(target_arch = "x86_64", feature = "installer"),
            all(target_arch = "aarch64", feature = "installer")
        )))]
        {
            let _ = (plan, progress, heartbeat);
            Err(StorageError::NoDevice)
        }
    }
}

#[cfg(target_arch = "x86_64")]
type NativeObjectStore = object::ObjectStore<ata::AtaDevice>;
#[cfg(target_arch = "aarch64")]
type NativeObjectStore = object::ObjectStore<uefi::UefiBlockDevice>;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
static mut OBJECT_STORE: Option<NativeObjectStore> = None;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
static mut REPLICA_SERVICE: Option<fabric::service::ReplicaService> = None;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
static mut METADATA_SERVICE: fabric_pool_metadata_service::Service = fabric_pool_metadata_service::Service::new();
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
static mut REPAIR_SERVICE: fabric_pool_repair::Service = fabric_pool_repair::Service::new();

// ------------------------=
// FUNC: initialize_object_store
// DESC: Initializes initialize object store state.
// ------------------=
pub fn initialize_object_store() {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        let device = {
            #[cfg(target_arch = "x86_64")]
            {
                ata::AtaDevice::open()
            }
            #[cfg(target_arch = "aarch64")]
            {
                uefi::UefiBlockDevice::open()
            }
        };
        let Some(mut device) = device else {
            return;
        };
        let Ok((container, _, container_id)) = object::find_container(&mut device) else {
            return;
        };
        let disk_identity = object::device_identity(&mut device);
        match object::ObjectStore::mount(device, container) {
            Ok(mut store) => unsafe {
                if store.recover_editor_documents().is_err() {
                    crate::output_text(b"[storage] legacy Documents recovery incomplete; original references retained\n");
                }
                if store.ensure_prompt_context().is_err() {
                    crate::output_text(b"[storage] AI prompt preferences could not be provisioned\n");
                }
                if store.ensure_ai_instruction_mapping().is_err() {
                    crate::output_text(b"[storage] AI instruction mapping migration incomplete; existing data retained\n");
                }
                crate::output_text(b"[storage] container valid\n[storage] pool online\n");
                crate::output_text(
                    b"[object] committed generation loaded\n[object] object index online\n",
                );
                crate::output_text(
                    b"[namespace] namespace online\n[storage] Infinity Object Store online.\n",
                );
                REPLICA_SERVICE = fabric::service::ReplicaService::mount(&mut store,
                    crate::runtime::fabric::resources::ResourceId(container_id), 1).ok();
                if let Some(service) = REPLICA_SERVICE.as_mut() { service.attach_device_identity(disk_identity); }
                OBJECT_STORE = Some(store);
                if REPLICA_SERVICE.is_some() {
                    crate::runtime::register_storage_backend(execute_replica_request);
                    crate::runtime::storage_coordinator::register(execute_pool_coordinator);
                    METADATA_SERVICE = fabric_pool_metadata_service::Service::new();
                    crate::runtime::storage_metadata::register(execute_pool_metadata);
                    REPAIR_SERVICE = fabric_pool_repair::Service::new();
                    crate::runtime::storage_metadata_repair::register(execute_pool_repair);
                }
            },
            Err(_) => {
                crate::output_text(b"[storage] object store unavailable; disk was not modified\n")
            }
        }
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: execute_pool_coordinator
// DESC: Keeps native disk borrowing bounded to one service-authorized coordinator transition without reentering the runtime lock.
// ------------------=
fn execute_pool_coordinator(request: crate::runtime::storage_coordinator::NativeRequest)
    -> Result<crate::runtime::storage_coordinator::NativeReply, crate::runtime::iop::remote::RemoteError> {
    use crate::runtime::iop::remote::RemoteError;
    with_store(|store| Ok(unsafe { REPLICA_SERVICE.as_mut().ok_or(RemoteError::ServiceUnavailable)
        .and_then(|service| service.coordinator_operation(store, request)) }))
        .map_err(|_| RemoteError::ServiceUnavailable)?
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: execute_pool_metadata
// DESC: Borrows native storage for one bounded authenticated metadata transition outside the runtime lock.
// ------------------=
fn execute_pool_metadata(request:crate::runtime::storage_metadata::NativeRequest)->Result<crate::runtime::storage_metadata::NativeReply,crate::runtime::iop::remote::RemoteError>{
    with_store(|store|Ok(unsafe{METADATA_SERVICE.execute(store,request)})).map_err(|_|crate::runtime::iop::remote::RemoteError::ServiceUnavailable)?
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: execute_pool_repair
// DESC: Borrows native services for one explicit signed repair operation without acquiring a second runtime lock.
// ------------------=
fn execute_pool_repair(request:crate::runtime::storage_metadata_repair::NativeRequest)->Result<crate::runtime::storage_metadata_repair::NativeReply,crate::runtime::iop::remote::RemoteError>{
    use crate::runtime::iop::remote::RemoteError;
    with_store(|store|Ok(unsafe{REPLICA_SERVICE.as_mut().ok_or(RemoteError::ServiceUnavailable).and_then(|replica|REPAIR_SERVICE.execute(store,replica,request))})).map_err(|_|RemoteError::ServiceUnavailable)?
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: execute_replica_request
// DESC: Executes one authenticated request against mounted native state and emits a notice only for a committed generation change.
// ------------------=
fn execute_replica_request(request: crate::runtime::iop::remote::AuthenticatedStorageRequest)
    -> Result<(crate::runtime::iop::storage_protocol::StorageOperationV1,
        Option<crate::runtime::iop::storage_protocol::StorageCommit>), crate::runtime::iop::remote::RemoteError> {
    use crate::runtime::iop::{remote::RemoteError, storage_protocol::StorageCommit};
    with_store(|store| {
        let before = store.generation();
        let response = unsafe { REPLICA_SERVICE.as_mut().ok_or(RemoteError::ServiceUnavailable)
            .and_then(|service| service.execute(store, request)) };
        Ok(response.map(|response| {
            let transitions=crate::runtime::iop::storage_protocol::mutation_transitions(request.payload.operation,&response);
            let observable_commit = store.generation() != before && transitions!=0;
            let notice = observable_commit.then_some(StorageCommit {
                event: match request.payload.operation {
                    crate::runtime::iop::storage_protocol::Operation::ObjectCreate | crate::runtime::iop::storage_protocol::Operation::ObjectUpdate
                        | crate::runtime::iop::storage_protocol::Operation::ObjectCopy
                        | crate::runtime::iop::storage_protocol::Operation::PoolUploadCommit
                        | crate::runtime::iop::storage_protocol::Operation::ObjectDelete => crate::runtime::iop::storage_protocol::EVENT_OBJECT_CHANGED,
                    crate::runtime::iop::storage_protocol::Operation::ObjectSetPolicy => crate::runtime::iop::storage_protocol::EVENT_POLICY_CHANGED,
                    _ => crate::runtime::iop::storage_protocol::EVENT_REPLICA_CHANGED,
                },
                object: if matches!(request.payload.operation, crate::runtime::iop::storage_protocol::Operation::ObjectCreate
                    | crate::runtime::iop::storage_protocol::Operation::ObjectCopy)
                    || (request.payload.operation == crate::runtime::iop::storage_protocol::Operation::PoolUploadCommit && response.value == 1) {
                    response.data[..16].try_into().unwrap()
                } else { request.payload.object }, generation: store.generation(), copied: response.offset,
                state: if matches!(request.payload.operation, crate::runtime::iop::storage_protocol::Operation::ObjectCreate
                    | crate::runtime::iop::storage_protocol::Operation::ObjectSetPolicy
                    | crate::runtime::iop::storage_protocol::Operation::ObjectCopy
                    | crate::runtime::iop::storage_protocol::Operation::ObjectUpdate) { response.data[49] } else { response.data[0] },
                correlation: request.correlation, causation: request.request_id,
                transitions,
            });
            (response, notice)
        }))
    }).map_err(|_| RemoteError::ServiceUnavailable)?
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
// ------------------------=
// FUNC: with_store
// DESC: Implements the with store operation.
// ------------------=
fn with_store<T>(
    f: impl FnOnce(&mut NativeObjectStore) -> Result<T, object::ObjectError>,
) -> Result<T, object::ObjectError> {
    unsafe {
        OBJECT_STORE
            .as_mut()
            .ok_or(object::ObjectError::SpaceUnavailable)
            .and_then(f)
    }
}

// ------------------------=
// FUNC: installed_date_time_configuration
// DESC: Exposes the validated installed date-and-time settings to system services without revealing Object Store internals.
// ------------------=
pub fn installed_date_time_configuration() -> Option<DateTimeConfiguration> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| Ok(store.date_time_configuration()))
            .ok()
            .flatten()
    }
    #[cfg(target_arch = "x86")]
    {
        None
    }
}

// ------------------------=
// FUNC: installed_clock_settings
// DESC: Loads the same persisted system clock projection on live and freshly installed boot paths.
// ------------------=
pub fn installed_clock_settings() -> Option<crate::runtime::ai::clock::Settings> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            let configuration = store.date_time_configuration().ok_or(object::ObjectError::NotFound)?;
            let correction_seconds = store.clock_correction().ok_or(object::ObjectError::InvalidObject)?;
            Ok(crate::runtime::ai::clock::Settings { offset_minutes: configuration.utc_offset_minutes, correction_seconds })
        }).ok()
    }
    #[cfg(target_arch = "x86")]
    { None }
}

// ------------------------=
// FUNC: update_system_clock
// DESC: Rechecks the initiating active Settings capability before committing a durable system-wide clock change.
// ------------------=
pub fn update_system_clock(owner: [u8; 16], session: [u8; 16], configuration: DateTimeConfiguration,
    correction_seconds: i64) -> bool {
    use crate::runtime::identity::{SessionState, SESSION_SETTINGS_UPDATE_ALLOWED};
    let authorized = crate::runtime::with_runtime(|runtime| {
        (0..crate::runtime::identity::MAX_SESSIONS).filter_map(|i| runtime.identity.session_nth(i)).any(|active|
            active.id.0 == session && active.user.0 == owner && active.state == SessionState::Active
                && active.capabilities & SESSION_SETTINGS_UPDATE_ALLOWED != 0)
    }).unwrap_or(false);
    if !authorized { return false; }
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.update_clock_configuration(configuration, correction_seconds)).is_ok() }
    #[cfg(target_arch = "x86")]
    { let _ = (configuration, correction_seconds); false }
}

// ------------------------=
// FUNC: object_query_nth
// DESC: Returns one member of a typed native Object.Query result without rendering text.
// ------------------=
pub fn object_query_nth(
    kind: Option<object::ObjectType>,
    space: Option<object::Space>,
    index: usize,
) -> Result<Option<object::ObjectQueryResult>, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            Ok(store.query_nth(
                object::ObjectQueryRequest {
                    kind,
                    space,
                    include_tombstones: false,
                },
                index,
            ))
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (kind, space, index);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: organization_create
// DESC: Creates a first-class Project or Collection object and one optional namespace projection.
// ------------------=
pub fn organization_create(
    kind: object::ObjectType,
    name: &[u8],
) -> Result<object::ObjectId, object::ObjectError> {
    if !matches!(
        kind,
        object::ObjectType::Project | object::ObjectType::Collection
    ) {
        return Err(object::ObjectError::InvalidObject);
    }
    let base = if kind == object::ObjectType::Project {
        b"/projects/".as_slice()
    } else {
        b"/collections/".as_slice()
    };
    let mut path = [0u8; 95];
    if name.is_empty() || base.len() + name.len() > path.len() {
        return Err(object::ObjectError::InvalidPath);
    }
    path[..base.len()].copy_from_slice(base);
    path[base.len()..base.len() + name.len()].copy_from_slice(name);
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            store.create_attached(
                name,
                kind,
                object::Space::Personal,
                b"",
                &path[..base.len() + name.len()],
            )
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: organization_inspect
// DESC: Resolves a Project or Collection namespace projection to stable typed metadata.
// ------------------=
pub fn organization_inspect(
    kind: object::ObjectType,
    name: &[u8],
) -> Result<object::ObjectMetadata, object::ObjectError> {
    let base = if kind == object::ObjectType::Project {
        b"/projects/".as_slice()
    } else if kind == object::ObjectType::Collection {
        b"/collections/".as_slice()
    } else {
        return Err(object::ObjectError::InvalidObject);
    };
    let mut path = [0u8; 95];
    if name.is_empty() || base.len() + name.len() > path.len() {
        return Err(object::ObjectError::InvalidPath);
    }
    path[..base.len()].copy_from_slice(base);
    path[base.len()..base.len() + name.len()].copy_from_slice(name);
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            let id = store.resolve(&path[..base.len() + name.len()])?;
            let metadata = store.metadata(id)?;
            if metadata.kind != kind {
                return Err(object::ObjectError::InvalidObject);
            }
            Ok(metadata)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}
#[cfg(target_arch = "x86")]
// ------------------------=
// FUNC: with_store
// DESC: Implements the with store operation.
// ------------------=
fn with_store<T>(
    _f: impl FnOnce(&mut ()) -> Result<T, object::ObjectError>,
) -> Result<T, object::ObjectError> {
    Err(object::ObjectError::SpaceUnavailable)
}

// ------------------------=
// FUNC: object_create_note
// DESC: Implements the object create note operation.
// ------------------=
pub fn object_create_note(
    name: &[u8],
    content: &[u8],
) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            s.create(
                name,
                object::ObjectType::Text,
                object::Space::Personal,
                content,
            )
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (name, content);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_create_owned_note_at
// DESC: Persists a new user-owned text object and its namespace binding atomically without replacing an existing object.
// ------------------=
pub fn object_create_owned_note_at(name:&[u8],content:&[u8],path:&[u8],owner:object::ObjectId)
    ->Result<object::ObjectId,object::ObjectError> {
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|store.create_owned_attached(name,object::ObjectType::Text,object::Space::Personal,content,path,owner))}
    #[cfg(target_arch="x86")]
    {let _=(name,content,path,owner);Err(object::ObjectError::SpaceUnavailable)}
}
// ------------------------=
// FUNC: object_create_note_at
// DESC: Implements the object create note at operation.
// ------------------=
pub fn object_create_note_at(
    name: &[u8],
    content: &[u8],
    path: &[u8],
) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            s.create_attached(
                name,
                object::ObjectType::Text,
                object::Space::Personal,
                content,
                path,
            )
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (name, content, path);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_save_download
// DESC: Commits one native download through the capability-checked object service, never a host filesystem.
// ------------------=
pub fn object_save_download<P:object::ObjectCapabilityPolicy>(request:object::DownloadCreateRequest<'_>,policy:&P)
    ->Result<object::ObjectRef,object::ObjectError> {
    #[cfg(any(target_arch="x86_64",target_arch="aarch64"))]
    {with_store(|store|object::ObjectService::new(store,policy).create_download(request))}
    #[cfg(target_arch="x86")]
    {let _=(request,policy);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: browser_downloads
// DESC: Lists only committed downloads owned by the exact authenticated profile, including after reboot.
// ------------------=
pub(crate) fn browser_downloads(owner:[u8;16],session:[u8;16])->Result<([infinity_browser_core::download::Receipt;8],usize),object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;
    let directory=provision_user_home(owner)?.child(b"downloads").ok_or(object::ObjectError::InvalidPath)?;
    with_store(|store|{let mut entries=[infinity_browser_core::download::Receipt::EMPTY;8];let mut count=0;
        for index in 0..object::NAMESPACE_CAPACITY {if let Some((path,id))=store.namespace_entry(index){
            let Some(name)=path.strip_prefix(directory.as_bytes()).and_then(|tail|tail.strip_prefix(b"/")) else{continue;};
            if name.is_empty() || name.contains(&b'/'){continue;}
            let metadata=store.metadata(id)?;
            if metadata.owner!=object::ObjectId(owner) || metadata.kind!=object::ObjectType::Blob {continue;}
            let mut entry=infinity_browser_core::download::Receipt::EMPTY;entry.length=name.len().min(63);entry.name[..entry.length].copy_from_slice(&name[..entry.length]);entry.bytes=store.current_size(id)?;
            entries.copy_within(0..7,1);entries[0]=entry;count=(count+1).min(8);
        }}Ok((entries,count))})
}
// ------------------------=
// FUNC: object_write_path
// DESC: Implements the object write path operation.
// ------------------=
pub fn object_write_path(path: &[u8], content: &[u8]) -> Result<u32, object::ObjectError> {
    if path == crate::runtime::ai::mapping::PATH
        && crate::runtime::ai::mapping::validate(content).is_err() {
        return Err(object::ObjectError::CorruptContent);
    }
    if path == crate::runtime::ai::mapping::REGISTRY_PATH && crate::runtime::ai::mapping::validate_registry(content).is_err() {
        return Err(object::ObjectError::CorruptContent);
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            s.write(id, content)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (path, content);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_read_path
// DESC: Implements the object read path operation.
// ------------------=
pub fn object_read_path(
    path: &[u8],
    version: Option<u32>,
    out: &mut [u8],
) -> Result<(object::ObjectId, usize), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            let n = s.read(id, version, out)?;
            Ok((id, n))
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (path, version, out);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: editor_read_path
// DESC: Revalidates the active identity/session before opening ordinary text or owner-private JSON in the native editor.
// ------------------=
pub(crate) fn editor_read_path(owner: [u8; 16], session: [u8; 16], path: &[u8], out: &mut [u8])
    -> Result<(usize, editor_objects::MemoryRevision), object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    { with_store(|store| editor_objects::load(store, object::ObjectId(owner), path, out)) }
    #[cfg(target_arch="x86")]
    { let _ = (path, out); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: editor_write_path
// DESC: Saves editor text with live session authorization, mapping validation, and owner/version checks for private memory.
// ------------------=
pub(crate) fn editor_write_path(owner: [u8; 16], session: [u8; 16], path: &[u8], content: &[u8],
    expected: editor_objects::MemoryRevision) -> Result<editor_objects::MemoryRevision, object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    if path == crate::runtime::ai::mapping::PATH && crate::runtime::ai::mapping::validate(content).is_err() {
        return Err(object::ObjectError::CorruptContent);
    }
    if path == crate::runtime::ai::mapping::REGISTRY_PATH && crate::runtime::ai::mapping::validate_registry(content).is_err() {
        return Err(object::ObjectError::CorruptContent);
    }
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    { with_store(|store| editor_objects::save(store, object::ObjectId(owner), path, content, expected)) }
    #[cfg(target_arch="x86")]
    { let _ = (path, content, expected); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: ai_instruction_mapping_load
// DESC: Reads the current editable AI instruction map from authoritative installed System Space.
// ------------------=
pub fn ai_instruction_mapping_load(out:&mut [u8])->Result<usize,object::ObjectError>{
    object_read_path(crate::runtime::ai::mapping::PATH,None,out).map(|(_,length)|length)
}

// ------------------------=
// FUNC: ai_instruction_mapping_commit
// DESC: Validates and transactionally versions an edited AI mapping before it can affect voice or chat dispatch.
// ------------------=
pub fn ai_instruction_mapping_commit(content:&[u8])->Result<u32,object::ObjectError>{
    crate::runtime::ai::mapping::validate(content).map_err(|_|object::ObjectError::CorruptContent)?;
    checkpoint_state(crate::runtime::ai::mapping::PATH,content)
}

// ------------------------=
// FUNC: intelligence_state_path
// DESC: Derives an owner-scoped native System Space path for durable IntelligenceKit checkpoints.
// ------------------=
fn intelligence_state_path(owner:[u8;16])->[u8;56]{
    let mut path=[0u8;56];path[..24].copy_from_slice(b"/system/intelligence/v1/");
    for(i,byte)in owner.iter().enumerate(){path[24+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[25+i*2]=b"0123456789abcdef"[(byte&15)as usize];}path
}

// ------------------------=
// FUNC: weather_location
// DESC: Reads or commits only the active account's bounded weather preference.
// ------------------=
pub(crate) fn weather_location(owner:[u8;16],session:[u8;16],save:Option<&[u8]>,out:&mut[u8])->Result<usize,object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;
    let mut path=intelligence_state_path(owner);path[..24].copy_from_slice(b"/system/weather/city/v1/");
    if let Some(b)=save{
        if b.is_empty()||b.len()>120{return Err(object::ObjectError::CorruptContent)}
        #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
        return with_store(|store|match store.resolve(&path){Ok(id)=>store.replace_state(id,b).map(|_|b.len()),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>store.create_attached(b"@weather-city",object::ObjectType::Metadata,object::Space::System,b,&path).map(|_|b.len()),Err(e)=>Err(e)});
    }
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|s|{let id=s.resolve(&path)?;s.read_weather_location(id,out)})}
    #[cfg(target_arch="x86")]
    {let _=(path,out);Err(object::ObjectError::SpaceUnavailable)}
}
// ------------------------=
// FUNC: intelligence_state_load
// DESC: Loads the initiating owner's latest versioned IntelligenceKit checkpoint after active-session validation.
// ------------------=
pub fn intelligence_state_load(owner:[u8;16],session:[u8;16],out:&mut[u8])->Result<usize,object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;object_read_path(&intelligence_state_path(owner),None,out).map(|(_,length)|length)
}

// ------------------------=
// FUNC: intelligence_state_commit
// DESC: Creates or versions an owner-scoped IntelligenceKit checkpoint without granting the restored plan new authority.
// ------------------=
pub fn intelligence_state_commit(owner:[u8;16],session:[u8;16],content:&[u8])->Result<u32,object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;if content.len()<32||&content[..4]!=b"IKIT"||content[16..32]!=owner{return Err(object::ObjectError::CorruptContent);}let path=intelligence_state_path(owner);
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|match store.resolve(&path){Ok(id)=>store.replace_state(id,content),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>store.create_attached(b"@intelligence-state",object::ObjectType::Metadata,object::Space::System,content,&path).map(|_|1),Err(error)=>Err(error)})}
    #[cfg(target_arch="x86")]
    {let _=(path,content);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: identity_state_load
// DESC: Loads the native identity object without exposing filesystem semantics.
// ------------------=
pub fn identity_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        with_store(|store| {
            let id = store.resolve(b"/system/identity/state")?;
            store.read_identity_state(id, out)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = out;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: identity_state_commit
// DESC: Transactionally commits the next version of authoritative identity state.
// ------------------=
pub fn identity_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    account_state_commit(content, None)
}

// ------------------------=
// FUNC: account_state_commit
// DESC: Atomically saves account administration and optional new personal folders without a nested runtime lookup.
// ------------------=
pub(crate) fn account_state_commit(
    content: &[u8],
    new_home: Option<([u8; 16], &[u8])>,
) -> Result<u32, object::ObjectError> {
    account_state_commit_enrolled(content, new_home, None)
}

// ------------------------=
// FUNC: account_state_commit_enrolled
// DESC: Includes generated owner key files in the same storage commit as account identity and home creation.
// ------------------=
pub(crate) fn account_state_commit_enrolled(content: &[u8], new_home: Option<([u8; 16], &[u8])>,
    ssh_files: Option<(&[u8], &[u8])>) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        with_store(|store| store.checkpoint_identity_enrolled(
            content, new_home.map(|(owner, name)| (object::ObjectId(owner), name)), ssh_files,
        ))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (content, new_home, ssh_files);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: face_identity_path
// DESC: Creates a fixed account-scoped vault path without accepting user-controlled path segments.
// ------------------=
fn face_identity_path(owner:[u8;16])->[u8;54] {
    let mut path=[0;54];path[..22].copy_from_slice(b"/system/identity/face/");
    for (i,byte) in owner.iter().enumerate() {
        path[22+i*2]=b"0123456789abcdef"[(byte>>4) as usize];
        path[23+i*2]=b"0123456789abcdef"[(byte&15) as usize];
    }
    path
}

// ------------------------=
// FUNC: face_identity_commit
// DESC: Atomically saves only an authenticated encrypted enrollment record in native system storage, replacing bounded prior state.
// ------------------=
pub(crate) fn face_identity_commit(owner:[u8;16],content:&[u8])->Result<u32,object::ObjectError> {
    if content.len()!=crate::runtime::face_vault::BYTES || &content[..8]!=b"INFFACE1" || content[8..24]!=owner {
        return Err(object::ObjectError::CorruptContent);
    }
    let path=face_identity_path(owner);
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|match store.resolve(&path) {
        Ok(id)=>store.replace_state(id,content),
        Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>store.create_attached(
            b"@face-identity",object::ObjectType::Metadata,object::Space::System,content,&path).map(|_|1),
        Err(error)=>Err(error),
    })}
    #[cfg(target_arch="x86")]
    {let _=path;Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: face_identity_load
// DESC: Reads the encrypted native enrollment for authenticated readback or authorized profile inspection.
// ------------------=
pub(crate) fn face_identity_load(owner:[u8;16],out:&mut[u8])->Result<usize,object::ObjectError> {
    object_read_path(&face_identity_path(owner),None,out).map(|(_,length)|length)
}

// ------------------------=
// FUNC: voice_identity_path
// DESC: Constructs an account-scoped private speaker-vault path without user-provided path segments.
// ------------------=
fn voice_identity_path(owner:[u8;16])->[u8;55] {
    let mut path=[0;55];path[..23].copy_from_slice(b"/system/identity/voice/");
    for (i,byte) in owner.iter().enumerate(){path[23+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[24+i*2]=b"0123456789abcdef"[(byte&15)as usize];}
    path
}
// ------------------------=
// FUNC: voice_identity_commit
// DESC: Atomically persists an encrypted speaker record in live or installed native system storage.
// ------------------=
pub(crate) fn voice_identity_commit(owner:[u8;16],content:&[u8])->Result<u32,object::ObjectError>{
    if content.len()!=crate::runtime::voice_identity_vault::BYTES||&content[..8]!=b"INFVOICE"||content[8..24]!=owner{return Err(object::ObjectError::CorruptContent);}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|match store.resolve(&voice_identity_path(owner)){
        Ok(id)=>store.replace_state(id,content),
        Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>store.create_attached(b"@voice-identity",object::ObjectType::Metadata,object::Space::System,content,&voice_identity_path(owner)).map(|_|1),
        Err(error)=>Err(error),
    })}
    #[cfg(target_arch="x86")]
    {Err(object::ObjectError::SpaceUnavailable)}
}
// ------------------------=
// FUNC: voice_identity_load
// DESC: Reads only the selected account's encrypted speaker enrollment.
// ------------------=
pub(crate) fn voice_identity_load(owner:[u8;16],out:&mut[u8])->Result<usize,object::ObjectError>{
    object_read_path(&voice_identity_path(owner),None,out).map(|(_,n)|n)
}

// ------------------------=
// FUNC: checkpoint_state
// DESC: Saves mutable system state with bounded copy-on-write history and durable commit barriers.
// ------------------=
fn checkpoint_state(path: &[u8], content: &[u8]) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.checkpoint(path, content)) }
    #[cfg(target_arch = "x86")]
    { let _ = (path, content); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: automation_state_load
// DESC: Reads the shared daemon and task catalog from the mounted live or installed Object Store.
// ------------------=
pub(crate) fn automation_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.read_automation(out)) }
    #[cfg(target_arch = "x86")]
    { let _ = out; Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: automation_state_commit
// DESC: Validates and atomically checkpoints native job state after controller authorization or worker lifecycle admission.
// ------------------=
pub(crate) fn automation_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    crate::runtime::automation::Catalog::decode(content).map_err(|_| object::ObjectError::CorruptContent)?;
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.checkpoint_automation(content)) }
    #[cfg(target_arch = "x86")]
    { Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: python_packages_load
// DESC: Loads only the active profile's package archive without granting generic system-object access.
// ------------------=
pub(crate) fn python_packages_load(owner: [u8; 16], session: [u8; 16], out: &mut [u8])
    -> Result<(Option<object::PythonPackageRevision>, usize), object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    { with_store(|store| store.read_python_packages(object::ObjectId(owner), out)) }
    #[cfg(target_arch = "x86")]
    { let _ = out; Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: python_packages_save
// DESC: Rechecks the exact active owner/session and publishes a successful package transaction with an optimistic version fence.
// ------------------=
pub(crate) fn python_packages_save(owner: [u8; 16], session: [u8; 16],
    expected: Option<object::PythonPackageRevision>, content: &[u8])
    -> Result<object::PythonPackageRevision, object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    { with_store(|store| store.save_python_packages(object::ObjectId(owner), expected, content)) }
    #[cfg(target_arch = "x86")]
    { let _ = (expected, content); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: python_library_catalog
// DESC: Discovers only the active profile's committed import roots, rechecking session authority before even a revision-cache hit.
// ------------------=
pub(crate) fn python_library_catalog(owner: [u8; 16], session: [u8; 16],
    cached: Option<(object::PythonPackageRevision, object::PythonLibraryCatalog)>)
    -> Result<(Option<object::PythonPackageRevision>, object::PythonLibraryCatalog), object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    { with_store(|store| store.read_python_library_catalog(object::ObjectId(owner), cached)) }
    #[cfg(target_arch = "x86")]
    { let _ = cached; Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: python_data_load
// DESC: Loads only the authenticated profile's exact source-scoped application checkpoint.
// ------------------=
pub(crate) fn python_data_load(owner: [u8; 16], session: [u8; 16], source: [u8; 16], source_version: u32,
    out: &mut [u8]) -> Result<(Option<object::PythonDataRevision>, usize), object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    { with_store(|store| store.read_python_data(object::ObjectId(owner), object::ObjectId(source), source_version, out)) }
    #[cfg(target_arch = "x86")]
    { let _ = (source, source_version, out); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: python_data_save
// DESC: Rechecks live profile and stable source authority before an atomic application-data checkpoint.
// ------------------=
pub(crate) fn python_data_save(owner: [u8; 16], session: [u8; 16], source: [u8; 16], source_version: u32,
    expected: Option<object::PythonDataRevision>, content: &[u8]) -> Result<object::PythonDataRevision, object::ObjectError> {
    let _ = browser_favorites_path(owner, session)?;
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    { with_store(|store| store.save_python_data(object::ObjectId(owner), object::ObjectId(source), source_version, expected, content)) }
    #[cfg(target_arch = "x86")]
    { let _ = (source, source_version, expected, content); Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: font_preferences
// DESC: Loads or commits a session-bound font registry through durable native object checkpoints.
// ------------------=
pub(crate) fn font_preferences(owner:[u8;16], session:[u8;16], save:Option<crate::runtime::font_preferences::Preferences>)
    -> Result<crate::runtime::font_preferences::Preferences,object::ObjectError> {
    use crate::runtime::font_preferences::Preferences;
    // Reuse the exact active-session authorization; derive a distinct namespace.
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;46]; path[..14].copy_from_slice(b"/system/fonts/");
    for (i,byte) in owner.iter().enumerate() {
        path[14+i*2]=b"0123456789abcdef"[(byte>>4) as usize];
        path[15+i*2]=b"0123456789abcdef"[(byte&15) as usize];
    }
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store| {
        let id=match store.resolve(&path) {
            Ok(id)=>Some(id),
            Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,
            Err(e)=>return Err(e),
        };
        let value=if let Some(id)=id {
            let mut bytes=[0;crate::runtime::font_preferences::BYTES];
            let len=store.read_font_preferences(id,&mut bytes)?;
            Preferences::decode(&bytes[..len]).map_err(|_|object::ObjectError::CorruptContent)?
        }else{Preferences::new()};
        if let Some(next)=save {
            if let Some(id)=id {store.replace_state(id,&next.encode())?;}
            else {store.create_attached(b"@font-preferences",object::ObjectType::Metadata,object::Space::System,&next.encode(),&path)?;}
            Ok(next)
        }else{Ok(value)}
    })}
    #[cfg(target_arch = "x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: hermes_memory
// DESC: Loads, seeds, or edits the exact owner-bound JSON object transactionally; corrupt files are never replaced.
// ------------------=
pub(crate) fn hermes_memory(owner:[u8;16],session:[u8;16],name:&[u8],wake:&[u8],edit:Option<(&[u8],&[u8])>)
    ->Result<crate::runtime::ai::hermes_profile::Document,object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;
    let identity_name=crate::runtime::with_runtime(|runtime|runtime.identity.user(crate::runtime::identity::StableId(owner)).map(|u|u.display_name))
        .flatten().ok_or(object::ObjectError::Unauthorized)?;
    let name=if name.is_empty(){identity_name.as_bytes()}else{name};
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|hermes_memory_store::load_or_edit(store,owner,name,wake,edit))}
    #[cfg(target_arch="x86")]
    {let _=(name,wake,edit);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: provision_user_home
// DESC: Materializes a known identity's personal folders without treating its display name as an access grant.
// ------------------=
pub(crate) fn provision_user_home(owner:[u8;16])->Result<object::user_home::Path,object::ObjectError>{
    let name=crate::runtime::with_runtime(|runtime|runtime.identity.user(crate::runtime::identity::StableId(owner)).map(|u|u.display_name))
        .flatten().ok_or(object::ObjectError::Unauthorized)?;
    with_store(|store|store.ensure_user_home(object::ObjectId(owner),name.as_bytes()))
}

// ------------------------=
// FUNC: wallpaper_preference
// DESC: Persists an authenticated owner's image reference; source ownership is rechecked on every login.
// ------------------=
pub(crate) fn wallpaper_preference(owner:[u8;16],session:[u8;16],save:Option<&[u8]>)->Result<([u8;96],usize),object::ObjectError>{
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;50];path[..18].copy_from_slice(b"/system/wallpaper/");
    for(i,b)in owner.iter().enumerate(){path[18+i*2]=b"0123456789abcdef"[(b>>4)as usize];path[19+i*2]=b"0123456789abcdef"[(b&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path){Ok(id)=>Some(id),Err(object::ObjectError::NotFound|object::ObjectError::NamespaceNotFound)=>None,Err(e)=>return Err(e)};
        let mut bytes=[0u8;100];bytes[..4].copy_from_slice(b"IWP1");
        let n=if let Some(value)=save{
            if value.len()>96||!value.starts_with(b"/"){return Err(object::ObjectError::CorruptContent);}
            bytes[4..4+value.len()].copy_from_slice(value);
            if let Some(id)=id{store.replace_state(id,&bytes[..4+value.len()])?;}else{store.create_attached(b"@wallpaper",object::ObjectType::Metadata,object::Space::System,&bytes[..4+value.len()],&path)?;}
            4+value.len()
        }else if let Some(id)=id{store.read_wallpaper_preference(id,&mut bytes)?}else{return Err(object::ObjectError::NotFound);};
        if n<5||n>100||&bytes[..4]!=b"IWP1"||bytes[4]!=b'/'{return Err(object::ObjectError::CorruptContent);}
        let mut value=[0u8;96];value[..n-4].copy_from_slice(&bytes[4..n]);Ok((value,n-4))
    })}
    #[cfg(target_arch="x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: editor_preferences
// DESC: Commits versioned editor appearance in an authenticated private native object, with bounded version history.
// ------------------=
pub(crate) fn editor_preferences(owner:[u8;16],session:[u8;16],save:Option<crate::ui::editor_tools::preferences::Preferences>)->Result<crate::ui::editor_tools::preferences::Preferences,object::ObjectError> {
    use crate::ui::editor_tools::preferences::Preferences;
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;47];path[..15].copy_from_slice(b"/system/editor/");
    for(i,byte)in owner.iter().enumerate(){path[15+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[16+i*2]=b"0123456789abcdef"[(byte&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path){Ok(id)=>Some(id),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,Err(e)=>return Err(e)};
        if let Some(p)=save {
            Preferences::decode(&p.encode()).ok_or(object::ObjectError::CorruptContent)?;
            if let Some(id)=id {store.replace_state(id,&p.encode())?;}else{store.create_attached(b"@editor-preferences",object::ObjectType::Metadata,object::Space::System,&p.encode(),&path)?;}
            Ok(p)
        }else if let Some(id)=id {let mut b=[0;8];let n=store.read_editor_preferences(id,&mut b)?;Preferences::decode(&b[..n]).ok_or(object::ObjectError::CorruptContent)}else{Ok(Preferences::new())}
    })}
    #[cfg(target_arch="x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: generated_app_catalog
// DESC: Reads or commits the active user's versioned generated-app references without persisting authority.
// ------------------=
pub(crate) fn generated_app_catalog(owner:[u8;16],session:[u8;16],save:Option<&crate::runtime::generated_apps::Registry>)->Result<crate::runtime::generated_apps::Registry,object::ObjectError>{
    use crate::runtime::generated_apps::{Registry,BYTES};
    let _=browser_favorites_path(owner,session)?;
    let prefix=b"/system/generated-apps/";let mut path=[0u8;55];path[..prefix.len()].copy_from_slice(prefix);
    for(i,byte)in owner.iter().enumerate(){path[prefix.len()+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[prefix.len()+i*2+1]=b"0123456789abcdef"[(byte&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path[..prefix.len()+32]){Ok(id)=>Some(id),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,Err(e)=>return Err(e)};
        let mut bytes=[0;BYTES];
        if let Some(registry)=save {
            if registry.owner!=owner{return Err(object::ObjectError::Unauthorized);}
            registry.encode(&mut bytes).map_err(|_|object::ObjectError::CorruptContent)?;
            Registry::decode(owner,&bytes).map_err(|_|object::ObjectError::CorruptContent)?;
            if let Some(id)=id{store.replace_state(id,&bytes)?;}else{store.create_attached(b"@generated-apps",object::ObjectType::Metadata,object::Space::System,&bytes,&path[..prefix.len()+32])?;}Ok(*registry)
        }else if let Some(id)=id{let n=store.read_generated_apps(id,&mut bytes)?;Registry::decode(owner,&bytes[..n]).map_err(|_|object::ObjectError::CorruptContent)}else{Ok(Registry::new(owner))}
    })}
    #[cfg(target_arch="x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: editor_terminal_preferences
// DESC: Persists dock layout as a session-authorized private System object without storing terminal text.
// ------------------=
pub(crate) fn editor_terminal_preferences(owner:[u8;16],session:[u8;16],save:Option<crate::ui::editor_chrome::terminal::Preferences>)->Result<crate::ui::editor_chrome::terminal::Preferences,object::ObjectError> {
    use crate::ui::editor_chrome::terminal::Preferences;
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;49];path[..17].copy_from_slice(b"/system/terminal/");
    for(i,byte)in owner.iter().enumerate(){path[17+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[18+i*2]=b"0123456789abcdef"[(byte&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path){Ok(id)=>Some(id),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,Err(e)=>return Err(e)};
        if let Some(p)=save {Preferences::decode(&p.encode()).ok_or(object::ObjectError::CorruptContent)?;
            if let Some(id)=id{store.replace_state(id,&p.encode())?;}else{store.create_attached(b"@editor-preferences",object::ObjectType::Metadata,object::Space::System,&p.encode(),&path)?;}Ok(p)
        }else if let Some(id)=id{let mut b=[0;8];let n=store.read_editor_preferences(id,&mut b)?;Preferences::decode(&b[..n]).ok_or(object::ObjectError::CorruptContent)}else{Ok(Preferences::new())}
    })}
    #[cfg(target_arch = "x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: file_association_preferences
// DESC: Loads or atomically commits authenticated per-user default application associations in native System Space.
// ------------------=
pub(crate) fn file_association_preferences(owner:[u8;16],session:[u8;16],save:Option<&[u8]>,out:&mut [u8])
    ->Result<usize,object::ObjectError> {
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;53];path[..21].copy_from_slice(b"/system/associations/");
    for(i,byte)in owner.iter().enumerate(){path[21+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[22+i*2]=b"0123456789abcdef"[(byte&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path){Ok(id)=>Some(id),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,Err(e)=>return Err(e)};
        if let Some(bytes)=save {
            if bytes.len()!=crate::runtime::application_association::ASSOCIATION_STATE_BYTES{return Err(object::ObjectError::InvalidObject);}
            if let Some(id)=id{store.replace_state(id,bytes)?;}else{store.create_attached(b"@file-associations",object::ObjectType::Metadata,object::Space::System,bytes,&path)?;}
            if out.len()<bytes.len(){return Err(object::ObjectError::InsufficientCapacity);}out[..bytes.len()].copy_from_slice(bytes);Ok(bytes.len())
        }else if let Some(id)=id{store.read(id,None,out)}else{Err(object::ObjectError::NamespaceNotFound)}
    })}
    #[cfg(target_arch="x86")]
    {let _=(path,save,out);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: browser_favorites_save
// DESC: Commits a validated browser-owned per-profile object through native atomic checkpoint storage.
// ------------------=
pub(crate) fn browser_favorites_save(owner:[u8;16],session:[u8;16],content:&[u8])->Result<(),object::ObjectError> {
    let path=browser_favorites_path(owner,session)?;
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|match store.resolve(&path) {
        Ok(id)=>{let mut previous=[0;infinity_browser_core::favorites::BYTES];store.read_browser_favorites(id,&mut previous)?;
            store.checkpoint(&path,content).map(|_|())},
        Err(object::ObjectError::NamespaceNotFound)=>store.create_attached(b"@browser-favorites",object::ObjectType::Metadata,
            object::Space::System,content,&path).map(|_|()),
        Err(error)=>Err(error),
    })}
    #[cfg(target_arch="x86")]
    {let _=(path,content);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: browser_favorites_path
// DESC: Requires the precise live profile/session pair at each private object-store operation.
// ------------------=
fn browser_favorites_path(owner:[u8;16],session:[u8;16])->Result<[u8;57],object::ObjectError> {
    let active=crate::runtime::with_runtime(|runtime|runtime.identity.console_session_authorized(
        crate::runtime::identity::StableId(session),crate::runtime::identity::StableId(owner))).unwrap_or(false);
    if !active || owner==[0;16] {return Err(object::ObjectError::Unauthorized);}
    Ok(infinity_browser_core::favorites::owner_path(owner))
}
// ------------------------=
// FUNC: browser_favorites_load
// DESC: Reads a profile's private Metadata object without granting generic object or file access.
// ------------------=
pub(crate) fn browser_favorites_load(owner:[u8;16],session:[u8;16],out:&mut [u8])->Result<usize,object::ObjectError> {
    let path=browser_favorites_path(owner,session)?;
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store| {let id=store.resolve(&path)?;store.read_browser_favorites(id,out)})}
    #[cfg(target_arch="x86")]
    {let _=(path,out);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: browser_settings
// DESC: Loads or atomically commits private profile preferences through native installed object storage.
// ------------------=
pub(crate) fn browser_settings(owner:[u8;16],session:[u8;16],save:Option<&[u8]>,out:&mut [u8])->Result<usize,object::ObjectError> {
    let mut bytes=[0;infinity_browser_core::favorites::BYTES];
    let mut state=match browser_favorites_load(owner,session,&mut bytes) {
        Ok(n)=>infinity_browser_core::favorites::Favorites::decode(&bytes[..n]).map_err(|_|object::ObjectError::CorruptContent)?,
        Err(object::ObjectError::NamespaceNotFound)=>infinity_browser_core::favorites::Favorites::new(),Err(e)=>return Err(e),
    };
    if let Some(bytes)=save {
        let value=infinity_browser_core::settings::Settings::decode(bytes).ok_or(object::ObjectError::CorruptContent)?;
        state.set_preferences(value.search,value.favorites).map_err(|_|object::ObjectError::InsufficientCapacity)?;
        browser_favorites_save(owner,session,state.bytes())?;
    }
    if out.len()<6 {return Err(object::ObjectError::InsufficientCapacity);}
    let (search,favorites)=state.preferences();
    out[..6].copy_from_slice(&infinity_browser_core::settings::Settings{search,favorites}.bytes());Ok(6)
}

// ------------------------=
// FUNC: network_state_load
// DESC: Loads authoritative typed networking state from System Space.
// ------------------=
pub fn network_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    object_read_path(b"/system/network/state", None, out).map(|(_, length)| length)
}

// ------------------------=
// FUNC: network_state_commit
// DESC: Transactionally commits a new native networking-state object version.
// ------------------=
pub fn network_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    checkpoint_state(b"/system/network/state", content)
}

// ------------------------=
// FUNC: node_state_load
// DESC: Loads authoritative cryptographic node identity, trust, and mesh state from System Space.
// ------------------=
pub fn node_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    object_read_path(b"/system/security/nodes/state", None, out).map(|(_, length)| length)
}

// ------------------------=
// FUNC: node_state_commit
// DESC: Transactionally commits the typed node trust object as a new native object version.
// ------------------=
pub fn node_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            let id = store.resolve(b"/system/security/nodes/state")?;
            store.replace_state(id, content)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = content;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: fabric_provider_state_load
// DESC: Reads durable Fabric provider limits and request replay fences from the mounted installed store.
// ------------------=
pub(crate) fn fabric_provider_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.read_fabric_provider(out)) }
    #[cfg(target_arch = "x86")]
    { let _ = out; Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: fabric_provider_state_commit
// DESC: Atomically persists provider authority before an admission or management action takes effect.
// ------------------=
pub(crate) fn fabric_provider_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    { with_store(|store| store.checkpoint_fabric_provider(content)) }
    #[cfg(target_arch = "x86")]
    { let _ = content; Err(object::ObjectError::SpaceUnavailable) }
}

// ------------------------=
// FUNC: compute_state_load
// DESC: Loads authoritative distributed task and audit state from installed System Space.
// ------------------=
pub fn compute_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    let mut combined = [0u8; 16 + crate::runtime::compute::COMPUTE_STATE_BYTES];
    let (_, length) = object_read_path(b"/system/runtime", None, &mut combined)?;
    if length != combined.len() || out.len() < crate::runtime::compute::COMPUTE_STATE_BYTES { return Err(object::ObjectError::CorruptMetadata); }
    out[..crate::runtime::compute::COMPUTE_STATE_BYTES].copy_from_slice(&combined[16..]);
    Ok(crate::runtime::compute::COMPUTE_STATE_BYTES)
}

// ------------------------=
// FUNC: compute_state_commit
// DESC: Transactionally replaces the versioned distributed task and audit object.
// ------------------=
pub fn compute_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            let id = store.resolve(b"/system/runtime")?;
            if content.len() != crate::runtime::compute::COMPUTE_STATE_BYTES { return Err(object::ObjectError::InvalidObject); }
            let mut combined = [0u8; 16 + crate::runtime::compute::COMPUTE_STATE_BYTES];
            let length = store.read(id, None, &mut combined)?;
            if length != combined.len() || &combined[..7] != b"INFRUN1" { return Err(object::ObjectError::CorruptMetadata); }
            combined[16..].copy_from_slice(content);
            store.replace_state(id, &combined)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = content;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: shell_profile_state_load
// DESC: Loads versioned declarative Shell Profile objects from authoritative System Space.
// ------------------=
pub fn shell_profile_state_load(out: &mut [u8]) -> Result<usize, object::ObjectError> {
    object_read_path(b"/system/settings/shell/profiles", None, out).map(|(_, length)| length)
}

// ------------------------=
// FUNC: shell_profile_state_commit
// DESC: Commits declarative Shell Profile state without dotfiles or executable startup code.
// ------------------=
pub fn shell_profile_state_commit(content: &[u8]) -> Result<u32, object::ObjectError> {
    checkpoint_state(b"/system/settings/shell/profiles", content)
}
// ------------------------=
// FUNC: namespace_attach
// DESC: Implements the namespace attach operation.
// ------------------=
pub fn namespace_attach(path: &[u8], id: object::ObjectId) -> Result<(), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.attach(path, id))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (path, id);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: namespace_link
// DESC: Implements the namespace link operation.
// ------------------=
pub fn namespace_link(from: &[u8], to: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(from)?;
            s.attach(to, id)?;
            Ok(id)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (from, to);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: namespace_resolve
// DESC: Resolves a human namespace projection to its stable native Object ID.
// ------------------=
pub fn namespace_resolve(path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.resolve(path))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: namespace_ensure_link
// DESC: Idempotently persists another human namespace reference to an existing object.
// ------------------=
pub fn namespace_ensure_link(
    from: &[u8],
    to: &[u8],
) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(from)?;
            match s.resolve(to) {
                Ok(existing) if existing == id => Ok(id),
                Ok(_) => Err(object::ObjectError::NameConflict),
                Err(object::ObjectError::NamespaceNotFound) => {
                    s.attach(to, id)?;
                    Ok(id)
                }
                Err(error) => Err(error),
            }
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (from, to);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: namespace_move
// DESC: Implements the namespace move operation.
// ------------------=
pub fn namespace_move(from: &[u8], to: &[u8]) -> Result<(), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.move_entry(from, to))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (from, to);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: namespace_create
// DESC: Creates a first-class Namespace Object and its human reference atomically.
// ------------------=
pub fn namespace_create(path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    let name = path.rsplit(|byte| *byte == b'/').next().unwrap_or(&[]);
    if name.is_empty() {
        return Err(object::ObjectError::InvalidPath);
    }
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            store.create_attached(
                name,
                object::ObjectType::NamespaceNode,
                object::Space::Personal,
                b"",
                path,
            )
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: namespace_delete
// DESC: Deletes only an empty non-protected Namespace and rejects implicit recursion.
// ------------------=
pub fn namespace_delete(path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| store.delete_namespace(path))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: object_copy_path
// DESC: Creates a new logical Object identity while preserving source content and metadata.
// ------------------=
pub fn object_copy_path(
    source: &[u8],
    destination: &[u8],
) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| store.copy_path_attached(source, destination))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (source, destination);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: object_destroy_explicit
// DESC: Dispatches an explicit capability-confirmed underlying Object destruction request.
// ------------------=
pub fn object_destroy_explicit(
    reference: &[u8],
    authorized: bool,
) -> Result<(), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| {
            let id = store.resolve(reference)?;
            store.destroy_explicit(id, authorized)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (reference, authorized);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: personal_trash_prefix
// DESC: Finds the user-home prefix of a personal trash reference without accepting unrelated paths.
// ------------------=
fn personal_trash_prefix(path:&[u8])->Option<usize>{
    if !path.starts_with(b"/home/"){return None;}
    let split=path[6..].iter().position(|b|*b==b'/')?+6;
    path[split..].starts_with(b"/trash/").then_some(split)
}

// ------------------------=
// FUNC: trash_move
// DESC: Moves a selected Namespace reference beneath Trash while preserving ObjectId and original path.
// ------------------=
pub fn trash_move(path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    if path.starts_with(b"/trash/") || path == b"/trash" || path.len() + 6 > 95 {
        return Err(object::ObjectError::InvalidPath);
    }
    let id = namespace_resolve(path)?;
    let mut trash_path = [0u8; 95];
    let split=if path.starts_with(b"/home/"){path[6..].iter().position(|b|*b==b'/').map(|i|i+6)}else{None};
    let length=if let Some(split)=split {
        if path[split..].starts_with(b"/trash/"){return Err(object::ObjectError::InvalidPath);}
        trash_path[..split].copy_from_slice(&path[..split]);
        trash_path[split..split+6].copy_from_slice(b"/trash");
        trash_path[split+6..path.len()+6].copy_from_slice(&path[split..]);path.len()+6
    }else{trash_path[..6].copy_from_slice(b"/trash");trash_path[6..6+path.len()].copy_from_slice(path);path.len()+6};
    namespace_move(path, &trash_path[..length])?;
    Ok(id)
}

// ------------------------=
// FUNC: trash_restore
// DESC: Restores a Trash Namespace reference to its exact original human path.
// ------------------=
pub fn trash_restore(trash_path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    let mut buffer=[0u8;95];
    let original=if trash_path.starts_with(b"/trash/"){&trash_path[6..]}else{
        let split=personal_trash_prefix(trash_path).ok_or(object::ObjectError::InvalidPath)?;
        buffer[..split].copy_from_slice(&trash_path[..split]);
        buffer[split..trash_path.len()-6].copy_from_slice(&trash_path[split+6..]);
        &buffer[..trash_path.len()-6]
    };
    let id = namespace_resolve(trash_path)?;
    namespace_move(trash_path, original)?;
    Ok(id)
}

// ------------------------=
// FUNC: trash_delete
// DESC: Permanently deletes one Trash entry through the selected reference lifecycle.
// ------------------=
pub fn trash_delete(trash_path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    if !trash_path.starts_with(b"/trash/") && personal_trash_prefix(trash_path).is_none() {
        return Err(object::ObjectError::InvalidPath);
    }
    object_remove_path(trash_path)
}

// ------------------------=
// FUNC: trash_empty_personal
// DESC: Empties only the authenticated caller's personal trash namespace, never another user's entries.
// ------------------=
pub(crate) fn trash_empty_personal(owner:[u8;16])->Result<usize,object::ObjectError>{
    let path=provision_user_home(owner)?.child(b"trash").ok_or(object::ObjectError::InvalidPath)?;
    let mut removed=0;
    loop {
        let mut candidate=None;
        for index in 0..object::PUBLIC_NAMESPACE_CAPACITY {
            let Some(entry)=namespace_list_nth(path.as_bytes(),index)?else{break;};
            if entry.path_len as usize>path.as_bytes().len()
                && entry.path[path.as_bytes().len()]==b'/' {candidate=Some(entry);break;}
        }
        let Some(entry)=candidate else{return Ok(removed);};
        let (metadata,_)=object_inspect_path(&entry.path[..entry.path_len as usize])?;
        if metadata.owner.0!=owner{return Err(object::ObjectError::Unauthorized);}
        object_remove_path(&entry.path[..entry.path_len as usize])?;removed+=1;
    }
}

// ------------------------=
// FUNC: trash_empty
// DESC: Permanently removes all visible Trash references with bounded repeated enumeration.
// ------------------=
pub fn trash_empty() -> Result<usize, object::ObjectError> {
    let mut removed = 0usize;
    loop {
        let Some(entry) = namespace_list_nth(b"/trash", 0)? else {
            return Ok(removed);
        };
        object_remove_path(&entry.path[..entry.path_len as usize])?;
        removed += 1;
    }
}

// ------------------------=
// FUNC: object_reference_nth
// DESC: Returns one Namespace reference attached to a stable Object identity.
// ------------------=
pub fn object_reference_nth(id: object::ObjectId, index: usize, out: &mut [u8]) -> Option<usize> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    unsafe {
        let store = OBJECT_STORE.as_ref()?;
        let path = store.namespace_ref_nth(id, index)?;
        let length = path.len().min(out.len());
        out[..length].copy_from_slice(&path[..length]);
        Some(length)
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (id, index, out);
        None
    }
}
// ------------------------=
// FUNC: namespace_detach
// DESC: Implements the namespace detach operation.
// ------------------=
pub fn namespace_detach(path: &[u8]) -> Result<(), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.detach(path))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_history
// DESC: Implements the object history operation.
// ------------------=
pub fn object_history(path: &[u8]) -> Result<(object::ObjectId, usize, u32), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            Ok((id, s.history_count(id), s.current_version(id)?))
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_history_version
// DESC: Implements the object history version operation.
// ------------------=
pub fn object_history_version(
    path: &[u8],
    index: usize,
) -> Result<(u32, bool), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            s.history_version_nth(id, index)
                .ok_or(object::ObjectError::InvalidVersion)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (path, index);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_inspect_path
// DESC: Implements the object inspect path operation.
// ------------------=
pub fn object_inspect_path(
    path: &[u8],
) -> Result<(object::ObjectMetadata, usize), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            s.inspect(id)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_restore
// DESC: Implements the object restore operation.
// ------------------=
pub fn object_restore(path: &[u8], version: u32) -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            let id = s.resolve(path)?;
            s.restore(id, version)
        })
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (path, version);
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_remove_path
// DESC: Implements the object remove path operation.
// ------------------=
pub fn object_remove_path(path: &[u8]) -> Result<object::ObjectId, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.remove_path(path))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = path;
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: visit_partitions
// DESC: Enumerates the mounted system disk's GPT without reopening or modifying it.
// ------------------=
pub fn visit_partitions(visit: impl FnMut(&[u8],u64,u64,bool)) -> Result<u64,object::ObjectError> {
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    { with_store(|s|s.visit_partitions(visit)) }
    #[cfg(target_arch="x86")]
    { let _=visit; Err(object::ObjectError::SpaceUnavailable) }
}
// ------------------------=
// FUNC: visit_partition_files
// DESC: Lists files on the selected foreign partition without exposing mutation APIs.
// ------------------=
pub fn visit_partition_files(first:u64,bytes:u64,file:impl FnMut(&[u8],u64))->Result<(),object::ObjectError>{
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    { with_store(|s|s.visit_partition_files(first,bytes,file)) }
    #[cfg(target_arch="x86")]
    { let _=(first,bytes,file);Err(object::ObjectError::SpaceUnavailable) }
}
// ------------------------=
// FUNC: storage_usage
// DESC: Implements the storage usage operation.
// ------------------=
pub fn storage_usage() -> Result<(u32, u32, u64), object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| Ok((s.usage_blocks(), s.total_blocks(), s.generation())))
    }
    #[cfg(target_arch = "x86")]
    {
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: storage_usage_by_space
// DESC: Implements the storage usage by space operation.
// ------------------=
pub fn storage_usage_by_space() -> Result<[u32; 4], object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| {
            Ok([
                s.usage_by_space(object::Space::System),
                s.usage_by_space(object::Space::Personal),
                s.usage_by_space(object::Space::Applications),
                s.usage_by_space(object::Space::Recovery),
            ])
        })
    }
    #[cfg(target_arch = "x86")]
    {
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: object_collect
// DESC: Implements the object collect operation.
// ------------------=
pub fn object_collect() -> Result<u32, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|s| s.collect())
    }
    #[cfg(target_arch = "x86")]
    {
        Err(object::ObjectError::SpaceUnavailable)
    }
}
// ------------------------=
// FUNC: namespace_entry
// DESC: Implements the namespace entry operation.
// ------------------=
pub fn namespace_entry(index: usize, out: &mut [u8]) -> Option<(usize, object::ObjectId)> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    unsafe {
        let store = OBJECT_STORE.as_ref()?;
        let (path, id) = store.namespace_entry(index)?;
        let n = path.len().min(out.len());
        out[..n].copy_from_slice(&path[..n]);
        Some((n, id))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (index, out);
        None
    }
}

// ------------------------=
// FUNC: namespace_list_nth
// DESC: Returns one typed namespace projection below a prefix for native object pickers.
// ------------------=
pub fn namespace_list_nth(
    prefix: &[u8],
    index: usize,
) -> Result<Option<object::NamespaceListResult>, object::ObjectError> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    {
        with_store(|store| Ok(store.namespace_list_nth(prefix, index)))
    }
    #[cfg(target_arch = "x86")]
    {
        let _ = (prefix, index);
        Err(object::ObjectError::SpaceUnavailable)
    }
}

// ------------------------=
// FUNC: navigator_lists_entry
// DESC: Projects entries stored under their original relative paths into the personal Trash list.
// ------------------=
fn navigator_lists_entry(parent: &[u8], path: &[u8]) -> bool {
    if crate::runtime::object_navigation::is_personal_trash(parent) {
        return path.strip_prefix(parent).is_some_and(|rest| rest.starts_with(b"/"));
    }
    crate::runtime::object_navigation::is_immediate_namespace_child(parent,path)
}
// ------------------------=
// FUNC: namespace_child_nth
// DESC: Returns one direct child projection without leaking deeper descendants into a navigator view.
// ------------------=
pub fn namespace_child_nth(
    parent: &[u8],
    requested: usize,
) -> Result<Option<object::NamespaceListResult>, object::ObjectError> {
    let mut visible = 0usize;
    for source_index in 0..256usize {
        let Some(entry) = namespace_list_nth(parent, source_index)? else {
            break;
        };
        let path = &entry.path[..entry.path_len as usize];
        if navigator_lists_entry(parent, path) {
            if visible == requested {
                return Ok(Some(entry));
            }
            visible += 1;
        }
    }
    Ok(None)
}

// ------------------------=
// FUNC: namespace_child_count
// DESC: Counts direct children for native collection views and their status regions.
// ------------------=
pub fn namespace_child_count(parent: &[u8]) -> Result<usize, object::ObjectError> {
    let mut count = 0usize;
    for source_index in 0..256usize {
        let Some(entry) = namespace_list_nth(parent, source_index)? else {
            break;
        };
        if navigator_lists_entry(
            parent,
            &entry.path[..entry.path_len as usize],
        ) {
            count += 1;
        }
    }
    Ok(count)
}

// ------------------------=
// FUNC: namespace_child_nth_sorted
// DESC: Returns one direct child in deterministic case-insensitive name order without heap allocation.
// ------------------=
pub fn namespace_child_nth_sorted(
    parent: &[u8],
    requested: usize,
    descending: bool,
) -> Result<Option<object::NamespaceListResult>, object::ObjectError> {
    let mut previous: Option<object::NamespaceListResult> = None;
    for _ in 0..=requested {
        let mut best: Option<object::NamespaceListResult> = None;
        for source_index in 0..256usize {
            let Some(candidate) = namespace_list_nth(parent, source_index)? else {
                break;
            };
            let candidate_path = &candidate.path[..candidate.path_len as usize];
            if !navigator_lists_entry(
                parent,
                candidate_path,
            ) {
                continue;
            }
            if let Some(prior) = previous {
                let prior_path = &prior.path[..prior.path_len as usize];
                let ordering = namespace_name_order(candidate_path, prior_path);
                if (!descending && ordering != core::cmp::Ordering::Greater)
                    || (descending && ordering != core::cmp::Ordering::Less)
                {
                    continue;
                }
            }
            let replace = best
                .map(|current| {
                    let current_path = &current.path[..current.path_len as usize];
                    let ordering = namespace_name_order(candidate_path, current_path);
                    if descending {
                        ordering == core::cmp::Ordering::Greater
                    } else {
                        ordering == core::cmp::Ordering::Less
                    }
                })
                .unwrap_or(true);
            if replace {
                best = Some(candidate);
            }
        }
        let Some(next) = best else {
            return Ok(None);
        };
        previous = Some(next);
    }
    Ok(previous)
}

// ------------------------=
// FUNC: namespace_child_sorted_index
// DESC: Computes one known child's sorted row in a single bounded scan rather than repeatedly sorting prefixes.
// ------------------=
pub fn namespace_child_sorted_index(parent: &[u8], path: &[u8], descending: bool) -> Result<Option<usize>, object::ObjectError> {
    let mut rank = 0;
    let mut found = false;
    for index in 0..256 {
        let Some(entry) = namespace_list_nth(parent, index)? else { break; };
        let candidate = &entry.path[..entry.path_len as usize];
        if !navigator_lists_entry(parent, candidate) { continue; }
        if candidate == path { found = true; continue; }
        let ordering = namespace_name_order(candidate, path);
        if ordering == if descending { core::cmp::Ordering::Greater } else { core::cmp::Ordering::Less } { rank += 1; }
    }
    Ok(found.then_some(rank))
}

// ------------------------=
// FUNC: namespace_name_order
// DESC: Compares final NamespaceRef components using stable ASCII case folding.
// ------------------=
fn namespace_name_order(left: &[u8], right: &[u8]) -> core::cmp::Ordering {
    let path_order = left.cmp(right);
    let left = crate::runtime::object_navigation::namespace_basename(left);
    let right = crate::runtime::object_navigation::namespace_basename(right);
    for index in 0..left.len().min(right.len()) {
        let a = left[index].to_ascii_lowercase();
        let b = right[index].to_ascii_lowercase();
        match a.cmp(&b) {
            core::cmp::Ordering::Equal => {}
            ordering => return ordering,
        }
    }
    left.len().cmp(&right.len()).then(path_order)
}

// ------------------------=
// FUNC: local_ai_model_object_refs
// DESC: Resolves all installed native model identities for Model Registry binding.
// ------------------=
pub fn local_ai_model_object_refs() -> Option<[[u8; 16]; 3]> {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    unsafe {
        let store = OBJECT_STORE.as_ref()?;
        let conversation_pack = store.resolve(b"/system/ai/bootstrap").ok()?.0;
        Some([
            store.resolve(b"/system/models/local-intent-v1").ok()?.0,
            conversation_pack,
            conversation_pack,
        ])
    }
    #[cfg(target_arch = "x86")]
    {
        None
    }
}

pub trait BlockDevice {
    // ------------------------=
    // FUNC: read_blocks
    // DESC: Reads a bounded sector-aligned span; drivers may override with bulk I/O.
    // ------------------=
    fn read_blocks(&mut self, lba:u64, bytes:&mut [u8])->bool {
        if bytes.len()%512!=0 { return false; }
        for (i,chunk) in bytes.chunks_exact_mut(512).enumerate() { if !self.read_sector(lba+i as u64,chunk.try_into().unwrap()) { return false; } }
        true
    }
    // ------------------------=
    // FUNC: write_blocks
    // DESC: Writes a bounded sector-aligned span; drivers may override with bulk I/O.
    // ------------------=
    fn write_blocks(&mut self, lba:u64, bytes:&[u8])->bool {
        if bytes.len()%512!=0 { return false; }
        for (i,chunk) in bytes.chunks_exact(512).enumerate() { if !self.write_sector(lba+i as u64,chunk.try_into().unwrap()) { return false; } }
        true
    }
    // ------------------------=
    // FUNC: block_count
    // DESC: Implements the block count operation.
    // ------------------=
    fn block_count(&self) -> u64;
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads read sector data.
    // ------------------=
    fn read_sector(&mut self, lba: u64, sector: &mut [u8; 512]) -> bool;
    // ------------------------=
    // FUNC: write_sector
    // DESC: Writes or updates write sector data.
    // ------------------=
    fn write_sector(&mut self, lba: u64, sector: &[u8; 512]) -> bool;
    // ------------------------=
    // FUNC: flush
    // DESC: Implements the flush operation.
    // ------------------=
    fn flush(&mut self) -> bool;
}

impl<T: BlockDevice + ?Sized> BlockDevice for &mut T {
    // ------------------------=
    // FUNC: read_blocks
    // DESC: Preserves driver bulk reads through borrowed block devices.
    // ------------------=
    fn read_blocks(&mut self,lba:u64,bytes:&mut [u8])->bool { (**self).read_blocks(lba,bytes) }
    // ------------------------=
    // FUNC: write_blocks
    // DESC: Preserves driver bulk writes through borrowed block devices.
    // ------------------=
    fn write_blocks(&mut self,lba:u64,bytes:&[u8])->bool { (**self).write_blocks(lba,bytes) }
    // ------------------------=
    // FUNC: block_count
    // DESC: Implements the block count operation.
    // ------------------=
    fn block_count(&self) -> u64 {
        (**self).block_count()
    }
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads read sector data.
    // ------------------=
    fn read_sector(&mut self, lba: u64, sector: &mut [u8; 512]) -> bool {
        (**self).read_sector(lba, sector)
    }
    // ------------------------=
    // FUNC: write_sector
    // DESC: Writes or updates write sector data.
    // ------------------=
    fn write_sector(&mut self, lba: u64, sector: &[u8; 512]) -> bool {
        (**self).write_sector(lba, sector)
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Implements the flush operation.
    // ------------------=
    fn flush(&mut self) -> bool {
        (**self).flush()
    }
}

// ------------------------=
// FUNC: command_terminal_preferences
// DESC: Stores isolated authenticated Command Window settings independently from editor dock settings.
// ------------------=
pub(crate) fn command_terminal_preferences(owner:[u8;16],session:[u8;16],save:Option<[u8;16]>)->Result<[u8;16],object::ObjectError> {
    let _=browser_favorites_path(owner,session)?;
    let mut path=[0u8;48];path[..16].copy_from_slice(b"/system/command/");
    for(i,byte)in owner.iter().enumerate(){path[16+i*2]=b"0123456789abcdef"[(byte>>4)as usize];path[17+i*2]=b"0123456789abcdef"[(byte&15)as usize];}
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|{
        let id=match store.resolve(&path){Ok(id)=>Some(id),Err(object::ObjectError::NamespaceNotFound|object::ObjectError::NotFound)=>None,Err(e)=>return Err(e)};
        if let Some(p)=save {
            if let Some(id)=id{store.replace_state(id,&p)?;}else{store.create_attached(b"@editor-preferences",object::ObjectType::Metadata,object::Space::System,&p,&path)?;}Ok(p)
        }else if let Some(id)=id{let mut b=[0;16];let n=store.read_editor_preferences(id,&mut b)?;if n==16{Ok(b)}else{Err(object::ObjectError::CorruptContent)}}else{Err(object::ObjectError::NotFound)}
    })}
    #[cfg(target_arch = "x86")]
    {let _=(path,save);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: navigator_location
// DESC: Resolves or updates one owner-scoped sidebar mapping after validating the active session and destination.
// ------------------=
pub(crate) fn navigator_location(owner:[u8;16],session:[u8;16],index:usize,save:Option<&[u8]>)
    ->Result<crate::runtime::object_navigation::ByteText<96>,object::ObjectError> {
    use crate::runtime::object_navigation::ByteText;
    let _=browser_favorites_path(owner,session)?;
    if index>=9 && index!=11{return Err(object::ObjectError::InvalidPath);}
    let home=provision_user_home(owner)?;
    with_store(|store|store.sidebar_location(object::ObjectId(owner),home,index,save))
        .and_then(|p|ByteText::new(p.as_bytes()).map_err(|_|object::ObjectError::InvalidPath))
}

// ------------------------=
// FUNC: audio_pipeline_log_commit
// DESC: Writes one bounded diagnostic page through the native store on live and installed systems, with bounded checkpoint history.
// ------------------=
pub(crate) fn audio_pipeline_log_commit(slot:u8,content:&[u8])->Result<u32,object::ObjectError> {
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    {with_store(|store|store.audio_pipeline_log_commit(slot,content))}
    #[cfg(target_arch="x86")]
    {let _=(slot,content);Err(object::ObjectError::SpaceUnavailable)}
}

// ------------------------=
// FUNC: aikit_memory_authorized
// DESC: Checks the current owner/session pair through IdentitySystem before every private memory operation.
// ------------------=
pub(crate) fn aikit_memory_authorized(owner:[u8;16],session:[u8;16])->bool {browser_favorites_path(owner,session).is_ok()}
// ------------------------=
// FUNC: aikit_memory_checkpoint
// DESC: Shares native durable memory between AIKit clients while enforcing identity outside model instructions.
// ------------------=
pub(crate) fn aikit_memory_checkpoint(owner:[u8;16],session:[u8;16],save:Option<&crate::runtime::ai::persistent_memory::Memory>,out:&mut[u8])->Result<usize,object::ObjectError>{
    if !aikit_memory_authorized(owner,session){return Err(object::ObjectError::Unauthorized);}
    with_store(|store|aikit_memory::checkpoint(store,owner,save,out))
}

// ------------------------=
// FUNC: biometric_enrollments_present
// DESC: Checks for both private enrollment records without decoding templates; authentication still validates each vault and proof.
// ------------------=
pub(crate) fn biometric_enrollments_present(owner: [u8;16]) -> bool {
    #[cfg(any(target_arch="aarch64",target_arch="x86_64"))]
    { with_store(|store| Ok(store.resolve(&face_identity_path(owner)).is_ok()
        && store.resolve(&voice_identity_path(owner)).is_ok())).unwrap_or(false) }
    #[cfg(target_arch="x86")]
    { let _ = owner; false }
}
