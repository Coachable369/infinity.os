//! InfinityOS native object store. All encodings are explicit little-endian;
//! no Rust layout is ever written to persistent media.

use super::organization;
#[path = "fabric_provider_state.rs"]
pub(crate) mod fabric_provider_state;
#[path = "../runtime/automation.rs"]
mod automation_catalog;
#[path = "sdk_package.rs"]
mod sdk_package;
#[path="user_home.rs"]
pub mod user_home;
use super::{BlockDevice, DateTimeConfiguration};
#[path = "object_bundle.rs"]
mod bundle;
#[path = "object_extents.rs"]
mod extents;
#[path = "object_metadata_mutation.rs"]
mod metadata_mutation;
#[path = "object_pool_stream.rs"]
mod pool_stream;
#[path = "object_reserved_pair.rs"]
mod reserved_pair;
#[path = "object_python_packages.rs"]
mod python_packages;
#[path = "object_clock.rs"]
mod clock_configuration;
#[path = "object_ssh.rs"]
mod ssh_private;
#[path = "object_sidebar.rs"]
mod sidebar;
pub(crate) use ssh_private::SSH_SERVICE_OWNER;
pub use python_packages::{PythonPackageRevision, PythonDataRevision, PythonLibraryCatalog,
    format_python_library_context, PYTHON_LIBRARY_CONTEXT_BYTES};

#[path = "../runtime/ai/generation.rs"]
mod ai_generation_asset;
#[path = "../ai_model_asset.rs"]
mod ai_model_asset;

pub const ALLOCATION_BLOCK_SECTORS: u64 = 8; // 4 KiB independent of media sectors
                                             // The first 48 MiB of the Infinity Container is reserved for the installed
                                             // kernel and future boot-critical growth. Native object metadata begins after
                                             // that explicit boundary rather than relying on the current kernel size.
pub use super::layout::STORE_RELATIVE_LBA;
pub const ROOT_A: u64 = 0;
pub const ROOT_B: u64 = 1;
pub const BANK_A: u64 = 8;
pub const BANK_B: u64 = 40;
const CONTENT: u64 = 80;
// Historical name retained for layout consumers: this is the number of 4 KiB
// allocation blocks consumed by bootstrap content, not the object count.
pub const BOOTSTRAP_CONTENT_OBJECTS: u64 = 20;
pub const PROMPT_CONTEXT_PATH: &[u8] = b"/System/custom-instructions.json";
pub const DEFAULT_PROMPT_CONTEXT: &[u8] = include_bytes!("../../system/ai/custom-instructions.json");
const AI_INSTRUCTION_MAPPING: &[u8] = include_bytes!("../../system/ai/instruction-mappings.json");
const AI_SERVICE_REGISTRY: &[u8] = include_bytes!("../../system/ai/service-registry.json");
// Format 11 expands allocated metadata banks without relocating content.
// Format 10 retains its exact 32/16/32-sector geometry until the next commit.
const OBJECT_TABLE_SECTORS: usize = 128;
const OBJECTS_PER_SECTOR: usize = 4;
const MAX_OBJECTS: usize = OBJECT_TABLE_SECTORS * OBJECTS_PER_SECTOR;
pub const MAX_VERSIONS: usize = 1024;
pub const NAMESPACE_CAPACITY: usize = 512;
pub const PUBLIC_NAMESPACE_CAPACITY: usize = NAMESPACE_CAPACITY + sdk_package::ENTRIES.len();
const MAX_ENTRIES: usize = NAMESPACE_CAPACITY;
const MAX_RELATIONSHIPS: usize = 16;
const MAX_PATH: usize = 95;
pub const DOCUMENTS_PATH: &[u8] = b"/home/default/documents";
pub const LEGACY_DOCUMENTS_PATH: &[u8] = b"/personal/documents";
const MAX_COMPONENT: usize = 63;
pub const MAX_CONTENT: usize = 16 * 1024;
pub const MAX_DOWNLOAD_CONTENT: usize = 4 * 1024 * 1024;
const LEGACY_ALLOCATION_BYTES: usize = 1968;
const ALLOCATION_BYTES: usize = 64 * 1024;
const ALLOCATION_SECTOR_BYTES: usize = 492;
const INLINE_ALLOCATION_SECTORS: usize = 4;
const ALLOCATION_SECTORS: usize =
    (ALLOCATION_BYTES + ALLOCATION_SECTOR_BYTES - 1) / ALLOCATION_SECTOR_BYTES;
const LEGACY_ALLOCATION_BLOCKS: usize = LEGACY_ALLOCATION_BYTES * 8;
const ALLOCATION_EXTENSION_A: u64 =
    CONTENT + LEGACY_ALLOCATION_BLOCKS as u64 * ALLOCATION_BLOCK_SECTORS;
const ALLOCATION_EXTENSION_B: u64 =
    ALLOCATION_EXTENSION_A + (ALLOCATION_SECTORS - INLINE_ALLOCATION_SECTORS) as u64;
pub const FORMAT_VERSION: u32 = 11;
const VERSION_TABLE_SECTORS: usize = MAX_VERSIONS / 8;
const NAMESPACE_TABLE_SECTORS: usize = MAX_ENTRIES / 4;
const TABLE_BANK_SECTORS: u64 = (OBJECT_TABLE_SECTORS + VERSION_TABLE_SECTORS + NAMESPACE_TABLE_SECTORS) as u64;
const TABLE_BLOCKS: u16 = (2 * TABLE_BANK_SECTORS / ALLOCATION_BLOCK_SECTORS) as u16;
const V10_TABLE_BANK_SECTORS: u64 = 80;
const V10_TABLE_BLOCKS: u16 = 20;
const _: () = assert!(2 * TABLE_BANK_SECTORS % ALLOCATION_BLOCK_SECTORS == 0);
// New namespace sectors must stay within the blocks already reserved in v6/v7.
const _: () = assert!((2 * (ALLOCATION_SECTORS - INLINE_ALLOCATION_SECTORS)).div_ceil(8) * 8
    >= 2 * (ALLOCATION_SECTORS - INLINE_ALLOCATION_SECTORS) + 4);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub struct ObjectId(pub [u8; 16]);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ObjectRef {
    pub id: ObjectId,
}
#[derive(Clone, Copy)]
pub struct ObjectCreateRequest<'a> {
    pub name: &'a [u8],
    pub kind: ObjectType,
    pub space: Space,
    pub content: &'a [u8],
}
pub struct DownloadCreateRequest<'a> {
    pub name: &'a [u8],
    pub content: &'a [u8],
    pub path: &'a [u8],
    pub media_type: &'a [u8],
    pub owner: ObjectId,
}
#[derive(Clone, Copy)]
pub struct ObjectReadRequest {
    pub object: ObjectRef,
    pub version: Option<u32>,
    pub offset: u32,
    pub length: u32,
}
#[derive(Clone, Copy)]
pub struct ObjectReadResult {
    pub object: ObjectRef,
    pub version: u32,
    pub logical_size: u32,
    pub content_crc: u32,
}
#[derive(Clone, Copy)]
pub struct ObjectUpdateRequest<'a> {
    pub object: ObjectRef,
    pub content: &'a [u8],
}
#[derive(Clone, Copy)]
pub struct ObjectHistoryRequest {
    pub object: ObjectRef,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ObjectHistoryResult {
    pub object: ObjectRef,
    pub versions: u32,
    pub current_version: u32,
}
#[derive(Clone, Copy)]
pub struct ObjectDeleteRequest {
    pub object: ObjectRef,
}
#[derive(Clone, Copy)]
pub struct NamespaceResolveRequest<'a> {
    pub path: &'a [u8],
}
#[derive(Clone, Copy)]
pub struct NamespaceAttachRequest<'a> {
    pub path: &'a [u8],
    pub object: ObjectRef,
}
#[derive(Clone, Copy)]
pub struct NamespaceDetachRequest<'a> {
    pub path: &'a [u8],
}
#[derive(Clone, Copy)]
pub struct NamespaceMoveRequest<'a> {
    pub from: &'a [u8],
    pub to: &'a [u8],
}
#[derive(Clone, Copy)]
pub struct NamespaceListRequest<'a> {
    pub prefix: &'a [u8],
    pub index: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NamespaceListResult {
    pub path: [u8; MAX_PATH],
    pub path_len: u8,
    pub object: ObjectRef,
}
#[derive(Clone, Copy)]
pub struct ObjectQueryRequest {
    pub kind: Option<ObjectType>,
    pub space: Option<Space>,
    pub include_tombstones: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ObjectQueryResult {
    pub object: ObjectRef,
    pub kind: ObjectType,
    pub space: Space,
    pub display_name: [u8; 47],
    pub display_name_length: u8,
    pub current_version: u32,
    pub logical_size: u32,
}
#[derive(Clone, Copy)]
pub struct ObjectMetadataUpdateRequest<'a> {
    pub object: ObjectRef,
    pub owner: ObjectId,
    pub content_type: ContentType,
    pub tags: &'a [u8],
    pub flags: u32,
}
#[derive(Clone, Copy)]
pub struct RelationshipAttachRequest {
    pub source: ObjectRef,
    pub kind: RelationshipType,
    pub target: ObjectRef,
    pub flags: u32,
}
#[derive(Clone, Copy)]
pub struct RelationshipDetachRequest {
    pub source: ObjectRef,
    pub kind: RelationshipType,
    pub target: ObjectRef,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RelationshipResult {
    pub source: ObjectRef,
    pub kind: RelationshipType,
    pub target: ObjectRef,
    pub flags: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SpaceUsage {
    pub space: Space,
    pub allocated_blocks: u32,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ObjectMetadata {
    pub object: ObjectRef,
    pub kind: ObjectType,
    pub space: Space,
    pub owner: ObjectId,
    pub content_type: ContentType,
    pub flags: u32,
    pub current_version: u32,
    pub logical_size: u32,
    pub created: u64,
    pub modified: u64,
    pub tags: [u8; 8],
    pub tags_len: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContentType {
    Binary = 1,
    Utf8Text = 2,
    Namespace = 3,
    System = 4,
    Application = 5,
    Metadata = 6,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelationshipType {
    MemberOf = 1,
    DerivedFrom = 2,
    References = 3,
    GeneratedBy = 4,
    BelongsToProject = 5,
    ContainedBy = 6,
    RelatedTo = 7,
    VersionOf = 8,
    OwnedBy = 9,
    SharedWith = 10,
    Favorite = 11,
    Pinned = 12,
}

/// Authorization is deliberately ahead of the service. Callers must cross
/// this typed boundary even while the milestone policy remains permissive.
pub trait ObjectCapabilityPolicy {
    // ------------------------=
    // FUNC: authorize
    // DESC: Implements the authorize operation.
    // ------------------=
    fn authorize(&self, operation: ObjectOperation, object: Option<ObjectRef>) -> bool;
}
#[derive(Clone, Copy)]
pub enum ObjectOperation {
    Create,
    Read,
    Update,
    Query,
    Delete,
    History,
    NamespaceResolve,
    NamespaceList,
    NamespaceAttach,
    NamespaceDetach,
    NamespaceMove,
    RelationshipAttach,
    RelationshipDetach,
    RelationshipQuery,
    Collect,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectType {
    Blob = 1,
    Text = 2,
    NamespaceNode = 3,
    SystemComponent = 4,
    ApplicationData = 5,
    Metadata = 6,
    Collection = 7,
    Project = 8,
    Model = 9,
    IdentityData = 10,
    DeviceData = 11,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Space {
    System = 1,
    Personal = 2,
    Applications = 3,
    Recovery = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectError {
    NotFound,
    NamespaceNotFound,
    NameConflict,
    InvalidObject,
    InvalidPath,
    InsufficientCapacity,
    CorruptMetadata,
    CorruptContent,
    UnsupportedFormat,
    TransactionFailed,
    ChecksumMismatch,
    InvalidVersion,
    SpaceUnavailable,
    Busy,
    Unauthorized,
    CommitUncertain,
}

#[derive(Clone, Copy)]
struct ObjectRecord {
    used: bool,
    tombstone: bool,
    id: ObjectId,
    kind: u8,
    space: u8,
    current_version: u32,
    created: u64,
    modified: u64,
    name_len: u8,
    name: [u8; 47],
    owner: ObjectId,
    flags: u32,
    content_type: u16,
    tags_len: u8,
    tags: [u8; 8],
}
impl Default for ObjectRecord {
    // ------------------------=
    // FUNC: default
    // DESC: Returns the default initialized value.
    // ------------------=
    fn default() -> Self {
        Self {
            used: false,
            tombstone: false,
            id: ObjectId::default(),
            kind: 0,
            space: 0,
            current_version: 0,
            created: 0,
            modified: 0,
            name_len: 0,
            name: [0; 47],
            owner: ObjectId([0; 16]),
            flags: 0,
            content_type: 0,
            tags_len: 0,
            tags: [0; 8],
        }
    }
}

#[derive(Clone, Copy, Default)]
struct VersionRecord {
    used: bool,
    storage_role: u8,
    object: ObjectId,
    number: u32,
    extent: u32,
    blocks: u16,
    size: u32,
    content_crc: u32,
    parent: u32,
    generation: u64,
}

#[derive(Clone, Copy)]
struct NamespaceRecord {
    used: bool,
    target: ObjectId,
    path_len: u8,
    path: [u8; MAX_PATH],
}
impl Default for NamespaceRecord {
    // ------------------------=
    // FUNC: default
    // DESC: Returns the default initialized value.
    // ------------------=
    fn default() -> Self {
        Self {
            used: false,
            target: ObjectId::default(),
            path_len: 0,
            path: [0; MAX_PATH],
        }
    }
}

#[derive(Clone, Copy, Default)]
struct RelationshipRecord {
    used: bool,
    source: ObjectId,
    target: ObjectId,
    kind: u16,
    flags: u32,
    created: u64,
}

#[derive(Clone, Copy)]
struct State {
    generation: u64,
    next_identity: u64,
    total_blocks: u32,
    table_extent: u32,
    table_blocks: u16,
    retired_table_extent: u32,
    retired_table_blocks: u16,
    allocation: [u8; ALLOCATION_BYTES],
    objects: [ObjectRecord; MAX_OBJECTS],
    versions: [VersionRecord; MAX_VERSIONS],
    entries: [NamespaceRecord; MAX_ENTRIES],
    relationships: [RelationshipRecord; MAX_RELATIONSHIPS],
}

impl State {
    // ------------------------=
    // FUNC: empty
    // DESC: Implements the empty operation.
    // ------------------=
    const fn empty(total_blocks: u32) -> Self {
        Self {
            generation: 0,
            next_identity: 1,
            total_blocks,
            table_extent: u32::MAX,
            table_blocks: 0,
            retired_table_extent: u32::MAX,
            retired_table_blocks: 0,
            allocation: [0; ALLOCATION_BYTES],
            objects: [ObjectRecord {
                used: false,
                tombstone: false,
                id: ObjectId([0; 16]),
                kind: 0,
                space: 0,
                current_version: 0,
                created: 0,
                modified: 0,
                name_len: 0,
                name: [0; 47],
                owner: ObjectId([0; 16]),
                flags: 0,
                content_type: 0,
                tags_len: 0,
                tags: [0; 8],
            }; MAX_OBJECTS],
            versions: [VersionRecord {
                storage_role: 0,
                used: false,
                object: ObjectId([0; 16]),
                number: 0,
                extent: 0,
                blocks: 0,
                size: 0,
                content_crc: 0,
                parent: 0,
                generation: 0,
            }; MAX_VERSIONS],
            entries: [NamespaceRecord {
                used: false,
                target: ObjectId([0; 16]),
                path_len: 0,
                path: [0; MAX_PATH],
            }; MAX_ENTRIES],
            relationships: [RelationshipRecord {
                used: false,
                source: ObjectId([0; 16]),
                target: ObjectId([0; 16]),
                kind: 0,
                flags: 0,
                created: 0,
            }; MAX_RELATIONSHIPS],
        }
    }
}

pub struct ObjectStore<D: BlockDevice> {
    device: D,
    store_lba: u64,
    state: State,
    mounted_root: u8,
    in_transaction: bool,
    commit_uncertain: bool,
    protected_allocation: [u8; ALLOCATION_BYTES],
    metadata_mutation_permit: Option<ObjectId>,
}

#[path="disk_directory.rs"] mod disk_directory;

impl<D: BlockDevice> ObjectStore<D> {
    // ------------------------=
    // FUNC: visit_partition_files
    // DESC: Reads foreign FAT file sizes strictly inside a previously inspected partition.
    // ------------------=
    pub fn visit_partition_files(&mut self,first:u64,bytes:u64,file:impl FnMut(&[u8],u64))->Result<(),ObjectError> {
        disk_directory::visit(&mut self.device,first,bytes,file)
    }
    // ------------------------=
    // FUNC: open_coding_payload
    // DESC: Validates the installed GPT before opening a fixed-slot model in the installer's ESP.
    // ------------------=
    #[cfg(target_os="none")]
    pub(crate) fn open_coding_payload(&mut self,slot:u8,length:u64)->Result<super::coding_payload::Reader,ObjectError> {
        // Validate the complete GPT before selecting its unique EFI partition.
        // Private installed fixtures and migrated installations may relocate it.
        self.visit_partitions(|_,_,_,_|{})?;
        let mut sector=[0;512];
        if !self.device.read_sector(1,&mut sector){return Err(ObjectError::SpaceUnavailable);}
        let table=get64(&sector,72);let count=get32(&sector,80)as usize;let mut esp=None;
        for index in 0..count {
            if index%4==0 && !self.device.read_sector(table+(index/4)as u64,&mut sector){return Err(ObjectError::SpaceUnavailable);}
            let entry=&sector[index%4*128..index%4*128+128];
            if entry[..16]!=[0x28,0x73,0x2a,0xc1,0x1f,0xf8,0xd2,0x11,0xba,0x4b,0x00,0xa0,0xc9,0x3e,0xc9,0x3b]{continue;}
            if esp.is_some(){return Err(ObjectError::CorruptMetadata);}
            let first=get64(entry,32);let last=get64(entry,40);esp=Some((first,(last-first+1)*512));
        }
        let (first,bytes)=esp.ok_or(ObjectError::NotFound)?;
        super::coding_payload::Reader::open(&mut self.device,first,bytes,slot,length)
            .map_err(|_|ObjectError::CorruptMetadata)
    }
    // ------------------------=
    // FUNC: read_coding_payload
    // DESC: Reads one model range while retaining the mounted device's exclusive storage ownership.
    // ------------------=
    #[cfg(target_os="none")]
    pub(crate) fn read_coding_payload(&mut self,reader:&mut super::coding_payload::Reader,out:&mut[u8])->Result<(),ObjectError> {
        reader.read(&mut self.device,out).map_err(|_|ObjectError::CorruptMetadata)
    }
    // ------------------------=
    // FUNC: visit_partitions
    // DESC: Reads bounded GPT extents from the mounted device without issuing writes.
    // ------------------=
    pub fn visit_partitions(&mut self, mut visit:impl FnMut(&[u8],u64,u64,bool)) -> Result<u64,ObjectError> {
        let device=&mut self.device;
        let blocks=device.block_count();
        if device_identity(device).is_none() { return Err(ObjectError::CorruptMetadata); }
        let mut sector=[0;512];
        if !device.read_sector(1,&mut sector) {return Err(ObjectError::SpaceUnavailable);}
        let start=get64(&sector,72);
        let count=get32(&sector,80) as usize;
        let expected_crc=get32(&sector,88);
        let mut table_crc=0xffff_ffff;
        if count==0 || count>128 || get32(&sector,84)!=128 || start.checked_add(count.div_ceil(4) as u64).is_none_or(|end|end>blocks) {
            return Err(ObjectError::UnsupportedFormat);
        }
        for i in 0..count {
            if i%4==0 {
                if !device.read_sector(start+(i/4)as u64,&mut sector){return Err(ObjectError::CorruptMetadata);}
                table_crc=crc32_extend(table_crc,&sector[..(count-i).min(4)*128]);
            }
            let offset=i%4*128;
            let entry=&sector[offset..offset+128];
            if entry[..16]==[0;16] {continue;}
            let first=get64(entry,32); let last=get64(entry,40);
            if first==0 || last<first || last>=blocks {return Err(ObjectError::CorruptMetadata);}
            let mut name=[0;36];let mut n=0;
            for pair in entry[56..128].chunks_exact(2) {
                let unit=u16::from_le_bytes([pair[0],pair[1]]);
                if unit==0 {break;} name[n]=if (32..127).contains(&unit){unit as u8}else{b'?'}; n+=1;
            }
            let container=entry[..16]==[0x69,0x66,0x6e,0x49,0x69,0x6e,0x79,0x74,0x53,0x54,0x4f,0x52,0x41,0x47,0x45,0x31];
            visit(if n==0 {b"Unnamed partition"}else{&name[..n]},first,(last-first+1).saturating_mul(512),container);
        }
        if !table_crc!=expected_crc {return Err(ObjectError::ChecksumMismatch);}
        Ok(blocks.saturating_mul(512))
    }
    // ------------------------=
    // FUNC: format
    // DESC: Implements the format operation.
    // ------------------=
    pub fn format(
        device: D,
        container_lba: u64,
        container_blocks: u64,
        seed: [u8; 16],
    ) -> Result<Self, ObjectError> {
        Self::format_with_progress(
            device,
            container_lba,
            container_blocks,
            seed,
            &mut |_, _| {},
        )
    }

    // ------------------------=
    // FUNC: format_with_progress
    // DESC: Creates the durable object store while reporting the actual bootstrap component currently being installed.
    // ------------------=
    pub fn format_with_progress<F: FnMut(u8, &[u8])>(
        device: D,
        container_lba: u64,
        container_blocks: u64,
        seed: [u8; 16],
        progress: &mut F,
    ) -> Result<Self, ObjectError> {
        Self::format_with_progress_at(
            device,
            container_lba,
            container_blocks,
            seed,
            STORE_RELATIVE_LBA,
            progress,
        )
    }

    // ------------------------=
    // FUNC: format_with_progress_at
    // DESC: Formats at a validated kernel-safe location while preserving existing store placement contracts.
    // ------------------=
    pub fn format_with_progress_at<F: FnMut(u8, &[u8])>(
        device: D,
        container_lba: u64,
        container_blocks: u64,
        seed: [u8; 16],
        offset: u64,
        progress: &mut F,
    ) -> Result<Self, ObjectError> {
        if offset != STORE_RELATIVE_LBA
            && offset != super::layout::LARGE_STORE_RELATIVE_LBA
            && offset != super::layout::BROWSER_STORE_RELATIVE_LBA
            && offset != super::layout::EXTENDED_STORE_RELATIVE_LBA
        {
            return Err(ObjectError::InsufficientCapacity);
        }
        let available = container_blocks
            .checked_sub(offset + CONTENT)
            .ok_or(ObjectError::InsufficientCapacity)?
            / ALLOCATION_BLOCK_SECTORS;
        let mut state = State::empty(available.min((ALLOCATION_BYTES * 8) as u64) as u32);
        reserve_allocator_metadata(&mut state)?;
        let mut store = Self {
            device,
            store_lba: container_lba
                .checked_add(offset)
                .ok_or(ObjectError::InsufficientCapacity)?,
            state,
            mounted_root: 0,
            in_transaction: false,
            commit_uncertain: false,
            protected_allocation: [0; ALLOCATION_BYTES],
            metadata_mutation_permit: None,
        };
        store.state.next_identity =
            u64::from_le_bytes(seed[..8].try_into().unwrap_or([1; 8])).max(1);
        store.initialize_namespace(progress)?;
        progress(66, b"COMMITTING OBJECT STORE AND BOOTSTRAP CONFIGURATION");
        store.commit()?;
        Ok(store)
    }

    // ------------------------=
    // FUNC: mount
    // DESC: Implements the mount operation.
    // ------------------=
    pub fn mount(mut device: D, container_lba: u64) -> Result<Self, ObjectError> {
        let mut unsupported = false;
        for offset in [
            STORE_RELATIVE_LBA,
            super::layout::LEGACY_STORE_RELATIVE_LBA,
            super::layout::LARGE_STORE_RELATIVE_LBA,
            super::layout::BROWSER_STORE_RELATIVE_LBA,
            super::layout::EXTENDED_STORE_RELATIVE_LBA,
        ] {
            let store_lba = container_lba
                .checked_add(offset)
                .ok_or(ObjectError::CorruptMetadata)?;
            let first = read_root(&mut device, store_lba, ROOT_A);
            let second = read_root(&mut device, store_lba, ROOT_B);
            unsupported |= matches!(first, Err(ObjectError::UnsupportedFormat))
                || matches!(second, Err(ObjectError::UnsupportedFormat));
            let first = first.unwrap_or(None);
            let second = second.unwrap_or(None);
            let mut candidates = [(first, 0u8), (second, 1u8)];
            if candidates[1].0.map(|x| x.0).unwrap_or(0) > candidates[0].0.map(|x| x.0).unwrap_or(0)
            {
                candidates.swap(0, 1);
            }
            for (root, slot) in candidates {
                if let Some((generation, bank)) = root {
                    if let Ok(state) = read_bank(&mut device, store_lba, bank, generation) {
                        return Ok(Self {
                            device,
                            store_lba,
                            state,
                            mounted_root: slot,
                            in_transaction: false,
                            commit_uncertain: false,
                            protected_allocation: [0; ALLOCATION_BYTES],
                            metadata_mutation_permit: None,
                        });
                    }
                }
            }
        }
        if unsupported {
            Err(ObjectError::UnsupportedFormat)
        } else {
            Err(ObjectError::CorruptMetadata)
        }
    }

    // ------------------------=
    // FUNC: initialize_namespace
    // DESC: Initializes initialize namespace state.
    // ------------------=
    fn initialize_namespace<F: FnMut(u8, &[u8])>(
        &mut self,
        progress: &mut F,
    ) -> Result<(), ObjectError> {
        progress(56, b"CREATING SYSTEM AND PERSONAL NAMESPACES");
        let paths: [&[u8]; 15] = [
            b"/",
            b"/home",
            b"/home/default",
            DOCUMENTS_PATH,
            b"/home/default/pictures",
            b"/home/default/media",
            b"/home/default/projects",
            b"/home/default/downloads",
            b"/home/default/archive",
            b"/apps",
            b"/shared",
            b"/devices",
            b"/system",
            b"/projects",
            b"/trash",
        ];
        for path in paths {
            let name = path.rsplit(|c| *c == b'/').next().unwrap_or(b"root");
            let space =
                if path == b"/" || path == b"/system" || path == b"/trash" || path == b"/devices" {
                    Space::System
                } else if path == b"/apps" {
                    Space::Applications
                } else {
                    Space::Personal
                };
            let id = self.create_record(name, ObjectType::NamespaceNode, space)?;
            self.attach_record(path, id)?;
        }
        let system = self.create_record(
            b"installed-kernel",
            ObjectType::SystemComponent,
            Space::System,
        )?;
        self.write_record(system, b"Milestone 3A boot-region compatibility")?;
        let recovery =
            self.create_record(b"recovery-state", ObjectType::Metadata, Space::Recovery)?;
        self.write_record(recovery, b"native object-store recovery metadata")?;
        // Versioned native binary bootstrap objects. These are deliberately
        // small enough to load before the human namespace/service database.
        progress(57, b"INSTALLING RUNTIME AND SERVICE REGISTRY");
        let runtime =
            self.create_record(b"runtime-core", ObjectType::SystemComponent, Space::System)?;
        let mut runtime_state = [0u8; 4096];
        runtime_state[..16].copy_from_slice(&[
            b'I', b'N', b'F', b'R', b'U', b'N', b'1', 0, 1, 0, 0, 0, 1, 0, 0, 0,
        ]);
        runtime_state[16..].copy_from_slice(&compute_bootstrap_state());
        self.write_record(runtime, &runtime_state)?;
        self.attach_record(b"/system/runtime", runtime)?;
        let registry =
            self.create_record(b"service-registry", ObjectType::Metadata, Space::System)?;
        let mut service_registry = [0u8; 160];
        service_registry[..8].copy_from_slice(b"INFSVC1\0");
        service_registry[8..10].copy_from_slice(&1u16.to_le_bytes());
        service_registry[10..12].copy_from_slice(&35u16.to_le_bytes());
        for id in 1..=35u32 {
            let at = 12 + (id as usize - 1) * 4;
            service_registry[at..at + 4].copy_from_slice(&id.to_le_bytes());
        }
        self.write_record(registry, &service_registry)?;
        self.attach_record(b"/system/service-registry", registry)?;
        progress(59, b"INSTALLING CAPABILITY AND SECURITY POLICY");
        let policy =
            self.create_record(b"capability-policy", ObjectType::Metadata, Space::System)?;
        // INFCAP1, schema v1, deny-ambient, followed by the first durable
        // security Record: System.ServiceInstalled for the bootstrap registry.
        self.write_record(
            policy,
            &[
                b'I', b'N', b'F', b'C', b'A', b'P', b'1', 0, 1, 0, 1, 0, b'R', b'E', b'C', b'1', 1,
                0, 0, 0, 1, 0, 0, 0,
            ],
        )?;
        self.attach_record(b"/system/capability-policy", policy)?;
        progress(60, b"INSTALLING LOCAL AI MODEL REGISTRY AND BOOTSTRAP");
        let model = self.create_record(
            b"local-intent-v1",
            ObjectType::SystemComponent,
            Space::System,
        )?;
        self.write_record(model, &ai_model_asset::model_object_bytes())?;
        self.attach_record(b"/system/models/local-intent-v1", model)?;
        let ai_service =
            self.create_record(b"ai-bootstrap", ObjectType::SystemComponent, Space::System)?;
        let dialogue = ai_service;
        let creative = ai_service;
        let mut ai_bootstrap = [0u8; 96 + ai_generation_asset::CONVERSATION_MODEL_OBJECT_BYTES * 2];
        ai_bootstrap[..8].copy_from_slice(b"INFAI1\0\0");
        ai_bootstrap[8..12].copy_from_slice(&2u32.to_le_bytes());
        ai_bootstrap[12..16].copy_from_slice(&3u32.to_le_bytes());
        ai_bootstrap[16..32].copy_from_slice(&model.0);
        ai_bootstrap[32..36].copy_from_slice(&ai_model_asset::LOCAL_INTENT_MODEL_ID.to_le_bytes());
        ai_bootstrap[36..40].copy_from_slice(&ai_model_asset::local_model_checksum().to_le_bytes());
        ai_bootstrap[40..56].copy_from_slice(&dialogue.0);
        ai_bootstrap[56..60].copy_from_slice(&ai_generation_asset::DIALOGUE_MODEL_ID.to_le_bytes());
        ai_bootstrap[60..64].copy_from_slice(
            &ai_generation_asset::model_checksum(ai_generation_asset::DIALOGUE_MODEL_ID)
                .to_le_bytes(),
        );
        ai_bootstrap[64..80].copy_from_slice(&creative.0);
        ai_bootstrap[80..84].copy_from_slice(&ai_generation_asset::CREATIVE_MODEL_ID.to_le_bytes());
        ai_bootstrap[84..88].copy_from_slice(
            &ai_generation_asset::model_checksum(ai_generation_asset::CREATIVE_MODEL_ID)
                .to_le_bytes(),
        );
        let dialogue_at = 96;
        let creative_at = dialogue_at + ai_generation_asset::CONVERSATION_MODEL_OBJECT_BYTES;
        ai_bootstrap[dialogue_at..creative_at].copy_from_slice(
            &ai_generation_asset::model_object_bytes(ai_generation_asset::DIALOGUE_MODEL_ID),
        );
        ai_bootstrap[creative_at..].copy_from_slice(&ai_generation_asset::model_object_bytes(
            ai_generation_asset::CREATIVE_MODEL_ID,
        ));
        self.write_record(ai_service, &ai_bootstrap)?;
        self.attach_record(b"/system/ai/bootstrap", ai_service)?;
        let preferences = self.create_record(b"custom-instructions.json", ObjectType::Text, Space::System)?;
        self.write_record(preferences, DEFAULT_PROMPT_CONTEXT)?;
        self.attach_record(PROMPT_CONTEXT_PATH, preferences)?;
        let ai_mapping = self.create_record(
            b"instruction-mappings.json",
            ObjectType::Text,
            Space::System,
        )?;
        self.write_record(ai_mapping, AI_INSTRUCTION_MAPPING)?;
        self.attach_record(b"/system/ai/instruction-mappings.json", ai_mapping)?;
        let registry = self.create_record(b"service-registry.json", ObjectType::Text, Space::System)?;
        self.write_record(registry, AI_SERVICE_REGISTRY)?;
        self.attach_record(b"/system/service-registry.json", registry)?;
        progress(62, b"INSTALLING VOICE, AGENT AND ORGANIZATION POLICY");
        let voice = self.create_record(
            b"voice-framework",
            ObjectType::SystemComponent,
            Space::System,
        )?;
        self.write_record(
            voice,
            b"INFVOICE\x01\0push-to-talk\0capability-required\0speech-provider-unavailable",
        )?;
        self.attach_record(b"/system/voice/runtime", voice)?;
        let agents = self.create_record(b"agent-policy", ObjectType::Metadata, Space::System)?;
        self.write_record(
            agents,
            b"INFAGENT\x01\0explicit-tools\0bounded-tasks\0no-inherited-user-authority",
        )?;
        self.attach_record(b"/system/agents/policy", agents)?;
        let organization =
            self.create_record(b"organization-schema", ObjectType::Metadata, Space::System)?;
        self.write_record(organization, &organization::organization_schema_object())?;
        self.attach_record(b"/system/organization/schema", organization)?;
        progress(64, b"INSTALLING IDENTITY, NETWORK AND NODE TRUST STATE");
        let identity =
            self.create_record(b"identity-state", ObjectType::IdentityData, Space::System)?;
        self.write_record(identity, b"INFIDN1\0FIRST-BOOT-REQUIRED")?;
        self.attach_record(b"/system/identity/state", identity)?;
        let network_state =
            self.create_record(b"network-state", ObjectType::Metadata, Space::System)?;
        let mut state = [0u8; 32];
        state[..8].copy_from_slice(b"INFNET01");
        state[8..10].copy_from_slice(&1u16.to_le_bytes());
        state[12..16].copy_from_slice(&1u32.to_le_bytes());
        state[16..24].copy_from_slice(&1u64.to_le_bytes());
        self.write_record(network_state, &state)?;
        self.attach_record(b"/system/network/state", network_state)?;
        let node_state =
            self.create_record(b"node-trust-state", ObjectType::IdentityData, Space::System)?;
        self.write_record(node_state, b"INFNOD01\x01\0FIRST-BOOT-KEY-GENERATION")?;
        self.attach_record(b"/system/security/nodes/state", node_state)?;
        progress(65, b"INSTALLING SHELL SETTINGS PROFILES");
        let shell_profiles =
            self.create_record(b"shell-profile-state", ObjectType::Metadata, Space::System)?;
        self.write_record(shell_profiles, b"INFSHL01\x01\0")?;
        self.attach_record(b"/system/settings/shell/profiles", shell_profiles)?;
        let automation = self.create_record(b"automation-state", ObjectType::Metadata, Space::System)?;
        let mut automation_bytes = [0u8; automation_catalog::STATE_BYTES];
        let automation_length = automation_catalog::Catalog::new().encode(&mut automation_bytes)
            .map_err(|_| ObjectError::CorruptContent)?;
        self.write_record(automation, &automation_bytes[..automation_length])?;
        self.attach_record(automation_catalog::PATH, automation)?;
        // Seed only while formatting a new store, never while mounting an
        // existing one: the example is an ordinary, user-owned document.
        let motd=self.create_record(b"motd",ObjectType::Text,Space::System)?;
        self.write_record(motd,b"Infinity Command Window\nType help or describe what you want.")?;
        self.attach_record(b"/System/motd",motd)?;
        #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
        self.seed_python_examples(crate::runtime::native_python_package::EXAMPLE_EXTENSION,
            crate::runtime::native_python_package::LICENSE)?;
        Ok(())
    }

    // ------------------------=
    // FUNC: seed_python_examples
    // DESC: Seeds fresh-install extension examples and full license notices using bounded native object extents.
    // ------------------=
    pub(crate) fn seed_python_examples(&mut self, extension_bytes: &[u8], license_bytes: &[u8]) -> Result<(), ObjectError> {
            if extension_bytes.len() > MAX_CONTENT || license_bytes.len() > 512 * 1024 {
                return Err(ObjectError::InsufficientCapacity);
            }
            let example = self.create_record(b"native_demo.py", ObjectType::Text, Space::System)?;
            self.write_record(example, include_bytes!("../../sdk/python/examples/native_demo.py"))?;
            self.attach_record(b"/System/UserTemplate/native_demo.py", example)?;
            let extension = self.create_record(b"infinity_native_test.so", ObjectType::Blob, Space::System)?;
            self.write_record(extension, extension_bytes)?;
            self.attach_record(b"/System/UserTemplate/infinity_native_test.so", extension)?;
            let license = self.create_record(b"python-license", ObjectType::Text, Space::System)?;
            self.write_record_limit(license, license_bytes, 512 * 1024)?;
            self.attach_record(b"/system/licenses/python", license)?;
        Ok(())
    }

    // ------------------------=
    // FUNC: runtime_bootstrap_valid
    // DESC: Implements the runtime bootstrap valid operation.
    // ------------------=
    pub fn runtime_bootstrap_valid(&mut self) -> bool {
        for (path, magic) in [
            (b"/system/runtime".as_slice(), b"INFRUN1".as_slice()),
            (
                b"/system/service-registry".as_slice(),
                b"INFSVC1".as_slice(),
            ),
            (
                b"/system/capability-policy".as_slice(),
                b"INFCAP1".as_slice(),
            ),
            (b"/system/ai/bootstrap".as_slice(), b"INFAI1".as_slice()),
            (
                b"/system/models/local-intent-v1".as_slice(),
                b"INFMLM1".as_slice(),
            ),
            (b"/system/voice/runtime".as_slice(), b"INFVOICE".as_slice()),
            (b"/system/agents/policy".as_slice(), b"INFAGENT".as_slice()),
            (
                b"/system/organization/schema".as_slice(),
                b"INFOORG1".as_slice(),
            ),
            (b"/system/identity/state".as_slice(), b"INFIDN1".as_slice()),
            (b"/system/network/state".as_slice(), b"INFNET01".as_slice()),
            (
                b"/system/security/nodes/state".as_slice(),
                b"INFNOD01".as_slice(),
            ),
            (b"/system/runtime".as_slice(), b"INFCMP01".as_slice()),
            (
                b"/system/settings/shell/profiles".as_slice(),
                b"INFSHL01".as_slice(),
            ),
        ] {
            let Ok(id) = self.resolve(path) else {
                return false;
            };
            // Bootstrap System objects evolve after first boot. In particular, the
            // native identity-state object grows beyond the compact model image
            // size once onboarding commits the machine and user identities.
            // Validate against the Object Store's real content ceiling so a valid
            // installed generation is not rejected after that transition.
            let mut content = [0u8; MAX_CONTENT];
            let read = if path == b"/system/identity/state" {
                self.read_identity_state(id, &mut content)
            } else {
                self.read(id, None, &mut content)
            };
            let Ok(length) = read else {
                return false;
            };
            let offset = if magic == b"INFCMP01" { 16 } else { 0 };
            if length < offset + magic.len() || &content[offset..offset + magic.len()] != magic {
                return false;
            }
            if path == b"/system/models/local-intent-v1"
                && !ai_model_asset::model_object_valid(&content[..length])
            {
                return false;
            }
            if path == b"/system/organization/schema"
                && !organization::organization_schema_valid(&content[..length])
            {
                return false;
            }
        }
        let Ok(bootstrap_id) = self.resolve(b"/system/ai/bootstrap") else {
            return false;
        };
        let Ok(model_id) = self.resolve(b"/system/models/local-intent-v1") else {
            return false;
        };
        let dialogue_id = bootstrap_id;
        let creative_id = bootstrap_id;
        let mut bootstrap = [0u8; MAX_CONTENT];
        let Ok(length) = self.read(bootstrap_id, None, &mut bootstrap) else {
            return false;
        };
        let dialogue_valid = ai_generation_asset::model_object_valid(
            ai_generation_asset::DIALOGUE_MODEL_ID,
            bootstrap
                .get(96..96 + ai_generation_asset::CONVERSATION_MODEL_OBJECT_BYTES)
                .unwrap_or(&[]),
        );
        let creative_valid = ai_generation_asset::model_object_valid(
            ai_generation_asset::CREATIVE_MODEL_ID,
            bootstrap
                .get(
                    96 + ai_generation_asset::CONVERSATION_MODEL_OBJECT_BYTES
                        ..96 + ai_generation_asset::CONVERSATION_MODEL_OBJECT_BYTES * 2,
                )
                .unwrap_or(&[]),
        );
        if length < 88
            || !dialogue_valid
            || !creative_valid
            || bootstrap[16..32] != model_id.0
            || u32::from_le_bytes(bootstrap[36..40].try_into().unwrap_or([0; 4]))
                != ai_model_asset::local_model_checksum()
            || bootstrap[40..56] != dialogue_id.0
            || u32::from_le_bytes(bootstrap[56..60].try_into().unwrap_or([0; 4]))
                != ai_generation_asset::DIALOGUE_MODEL_ID
            || u32::from_le_bytes(bootstrap[60..64].try_into().unwrap_or([0; 4]))
                != ai_generation_asset::model_checksum(ai_generation_asset::DIALOGUE_MODEL_ID)
            || bootstrap[64..80] != creative_id.0
            || u32::from_le_bytes(bootstrap[80..84].try_into().unwrap_or([0; 4]))
                != ai_generation_asset::CREATIVE_MODEL_ID
            || u32::from_le_bytes(bootstrap[84..88].try_into().unwrap_or([0; 4]))
                != ai_generation_asset::model_checksum(ai_generation_asset::CREATIVE_MODEL_ID)
        {
            return false;
        }
        true
    }

    // ------------------------=
    // FUNC: ensure_prompt_context
    // DESC: Seeds the editable machine preferences on upgrade while preserving existing edits.
    // ------------------=
    pub fn ensure_prompt_context(&mut self) -> Result<ObjectId, ObjectError> {
        match self.resolve(PROMPT_CONTEXT_PATH) {
            Ok(id) => return Ok(id),
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => {}
            Err(error) => return Err(error),
        }
        let previous = b"/System/prompt-context.json";
        match self.resolve(previous) {
            Ok(id) => {
                self.move_entry(previous, PROMPT_CONTEXT_PATH)?;
                Ok(id)
            }
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => self.create_attached(
                b"custom-instructions.json", ObjectType::Text, Space::System,
                DEFAULT_PROMPT_CONTEXT, PROMPT_CONTEXT_PATH,
            ),
            Err(error) => Err(error),
        }
    }

    // ------------------------=
    // FUNC: ensure_ai_instruction_mapping
    // DESC: Adds the editable default mapping to an older installed store without replacing any existing user version.
    // ------------------=
    pub fn ensure_ai_instruction_mapping(&mut self) -> Result<ObjectId, ObjectError> {
        let id = match self.resolve(b"/system/ai/instruction-mappings.json") {
            Ok(id) => Ok(id),
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => self.create_attached(
                b"instruction-mappings.json",
                ObjectType::Text,
                Space::System,
                AI_INSTRUCTION_MAPPING,
                b"/system/ai/instruction-mappings.json",
            ),
            Err(error) => Err(error),
        }?;
        match self.resolve(b"/system/service-registry.json") {
            Ok(_) => {},
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => {
                self.create_attached(b"service-registry.json", ObjectType::Text, Space::System,
                    AI_SERVICE_REGISTRY, b"/system/service-registry.json")?;
            }
            Err(error) => return Err(error),
        }
        Ok(id)
    }

    // ------------------------=
    // FUNC: install_date_time_configuration
    // DESC: Persists the installer-selected local wall time and typed time-zone identity as a native System object.
    // ------------------=
    pub fn install_date_time_configuration(
        &mut self,
        configuration: DateTimeConfiguration,
    ) -> Result<ObjectId, ObjectError> {
        if !configuration.is_valid() {
            return Err(ObjectError::InvalidObject);
        }
        let mut content = [0u8; 32];
        content[..8].copy_from_slice(b"INFTIME1");
        content[8..10].copy_from_slice(&2u16.to_le_bytes());
        content[10..12].copy_from_slice(&32u16.to_le_bytes());
        content[12..14].copy_from_slice(&configuration.year.to_le_bytes());
        content[14] = configuration.month;
        content[15] = configuration.day;
        content[16] = configuration.hour;
        content[17] = configuration.minute;
        content[18] = configuration.second;
        content[19] = 1; // Installer-local wall-clock source.
        content[20..22].copy_from_slice(&configuration.time_zone_id.to_le_bytes());
        content[22..24].copy_from_slice(&configuration.utc_offset_minutes.to_le_bytes());
        self.create_attached(
            b"date-time-settings",
            ObjectType::Metadata,
            Space::System,
            &content,
            b"/system/settings/date-time",
        )
    }

    // ------------------------=
    // FUNC: date_time_configuration
    // DESC: Reads and validates the installed native date-and-time configuration object.
    // ------------------=
    pub fn date_time_configuration(&mut self) -> Option<DateTimeConfiguration> {
        let object = self.resolve(b"/system/settings/date-time").ok()?;
        let mut content = [0u8; 32];
        let length = self.read(object, None, &mut content).ok()?;
        if length != content.len()
            || &content[..8] != b"INFTIME1"
            || !matches!(u16::from_le_bytes(content[8..10].try_into().ok()?), 1 | 2)
            || u16::from_le_bytes(content[10..12].try_into().ok()?) as usize != content.len()
        {
            return None;
        }
        let configuration = DateTimeConfiguration {
            year: u16::from_le_bytes(content[12..14].try_into().ok()?),
            month: content[14],
            day: content[15],
            hour: content[16],
            minute: content[17],
            second: content[18],
            time_zone_id: u16::from_le_bytes(content[20..22].try_into().ok()?),
            utc_offset_minutes: i16::from_le_bytes(content[22..24].try_into().ok()?),
        };
        configuration.is_valid().then_some(configuration)
    }

    // ------------------------=
    // FUNC: next_id
    // DESC: Calculates and returns next id.
    // ------------------=
    fn next_id(&mut self) -> ObjectId {
        let mut x = self.state.next_identity
            ^ self.state.generation.rotate_left(17)
            ^ 0x9e37_79b9_7f4a_7c15;
        let mut out = [0u8; 16];
        for byte in &mut out {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *byte = x as u8;
        }
        out[6] = (out[6] & 0x0f) | 0x40;
        out[8] = (out[8] & 0x3f) | 0x80;
        self.state.next_identity = self.state.next_identity.wrapping_add(0x9e37_79b9).max(1);
        ObjectId(out)
    }

    // ------------------------=
    // FUNC: create_record
    // DESC: Writes or updates create record data.
    // ------------------=
    fn create_record(
        &mut self,
        name: &[u8],
        kind: ObjectType,
        space: Space,
    ) -> Result<ObjectId, ObjectError> {
        if name.len() > 47 || core::str::from_utf8(name).is_err() {
            return Err(ObjectError::InvalidObject);
        }
        let count = self.state.objects.iter().take_while(|x| x.used).count();
        if count == MAX_OBJECTS {
            return Err(ObjectError::InsufficientCapacity);
        }
        let id = self.next_id();
        let mut stored = [0u8; 47];
        stored[..name.len()].copy_from_slice(name);
        let slot = self.state.objects[..count]
            .binary_search_by_key(&id, |x| x.id)
            .unwrap_or_else(|x| x);
        for i in (slot..count).rev() {
            self.state.objects[i + 1] = self.state.objects[i];
        }
        self.state.objects[slot] = ObjectRecord {
            used: true,
            tombstone: false,
            id,
            kind: kind as u8,
            space: space as u8,
            current_version: 0,
            created: object_timestamp(self.state.generation + 1),
            modified: object_timestamp(self.state.generation + 1),
            name_len: name.len() as u8,
            name: stored,
            owner: ObjectId([0; 16]),
            flags: 0,
            content_type: default_content_type(kind) as u16,
            tags_len: 0,
            tags: [0; 8],
        };
        Ok(id)
    }

    // ------------------------=
    // FUNC: create
    // DESC: Implements the create operation.
    // ------------------=
    pub fn create(
        &mut self,
        name: &[u8],
        kind: ObjectType,
        space: Space,
        content: &[u8],
    ) -> Result<ObjectId, ObjectError> {
        let before = self.begin()?;
        let result = (|| {
            let id = self.create_record(name, kind, space)?;
            self.write_record(id, content)?;
            Ok(id)
        })();
        self.finish(before, result)
    }
    // ------------------------=
    // FUNC: create_attached
    // DESC: Writes or updates create attached data.
    // ------------------=
    pub fn create_attached(
        &mut self,
        name: &[u8],
        kind: ObjectType,
        space: Space,
        content: &[u8],
        path: &[u8],
    ) -> Result<ObjectId, ObjectError> {
        self.create_owned_attached(name, kind, space, content, path, ObjectId([0; 16]))
    }

    // ------------------------=
    // FUNC: create_owned_attached
    // DESC: Atomically creates a named object with explicit owner identity and rejects namespace collisions.
    // ------------------=
    pub fn create_owned_attached(
        &mut self,
        name: &[u8],
        kind: ObjectType,
        space: Space,
        content: &[u8],
        path: &[u8],
        owner: ObjectId,
    ) -> Result<ObjectId, ObjectError> {
        let before = self.begin()?;
        let result = (|| {
            validate_path(path)?;
            if self
                .state
                .entries
                .iter()
                .any(|entry| entry.used && entry.path() == path)
            {
                return Err(ObjectError::NameConflict);
            }
            let id = self.create_record(name, kind, space)?;
            let index = self.object_index(id)?;
            self.state.objects[index].owner = owner;
            self.write_record(id, content)?;
            self.attach_record(path, id)?;
            Ok(id)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: create_download
    // DESC: Atomically attaches downloaded bytes and a related MIME metadata object without overwriting an existing name.
    // ------------------=
    pub fn create_download(
        &mut self,
        name: &[u8],
        content: &[u8],
        path: &[u8],
        media_type: &[u8],
        owner: ObjectId,
    ) -> Result<ObjectId, ObjectError> {
        if media_type.is_empty()
            || media_type.len() > 127
            || !media_type.contains(&b'/')
            || !media_type
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"/!#$&^_.+-".contains(b))
        {
            return Err(ObjectError::InvalidObject);
        }
        let before = self.begin()?;
        let result = (|| {
            validate_path(path)?;
            if self
                .state
                .entries
                .iter()
                .any(|entry| entry.used && entry.path() == path)
            {
                return Err(ObjectError::NameConflict);
            }
            // New browser downloads use a stable identity namespace. Legacy
            // callers retain their explicitly supplied path contract.
            let mut home = [0u8; 38];
            home[..6].copy_from_slice(b"/home/");
            for (i, b) in owner.0.iter().enumerate() {
                home[6 + i * 2] = b"0123456789abcdef"[(b >> 4) as usize];
                home[7 + i * 2] = b"0123456789abcdef"[(b & 15) as usize];
            }
            if path.starts_with(&home) && path.get(38..49) == Some(b"/downloads/") {
                for directory in [&home[..], &path[..48]] {
                    if let Some(entry) = self
                        .state
                        .entries
                        .iter()
                        .find(|e| e.used && e.path() == directory)
                    {
                        if self.state.objects[self.object_index(entry.target)?].owner != owner {
                            return Err(ObjectError::Unauthorized);
                        }
                    } else {
                        let label = directory
                            .rsplit(|b| *b == b'/')
                            .next()
                            .ok_or(ObjectError::InvalidObject)?;
                        let folder =
                            self.create_record(label, ObjectType::NamespaceNode, Space::Personal)?;
                        let index = self.object_index(folder)?;
                        self.state.objects[index].owner = owner;
                        self.attach_record(directory, folder)?;
                    }
                }
            }
            let id = self.create_record(name, ObjectType::Blob, Space::Personal)?;
            self.write_record_limit(id, content, MAX_DOWNLOAD_CONTENT)?;
            let metadata =
                self.create_record(b"Download MIME type", ObjectType::Metadata, Space::Personal)?;
            self.write_record(metadata, media_type)?;
            for object in [id, metadata] {
                let index = self.object_index(object)?;
                self.state.objects[index].owner = owner;
            }
            let slot = self
                .state
                .relationships
                .iter()
                .position(|entry| !entry.used)
                .ok_or(ObjectError::InsufficientCapacity)?;
            self.state.relationships[slot] = RelationshipRecord {
                used: true,
                source: id,
                target: metadata,
                kind: RelationshipType::References as u16,
                flags: 0,
                created: object_timestamp(self.state.generation + 1),
            };
            self.attach_record(path, id)?;
            if path.starts_with(&home) && path.get(38..49)==Some(b"/downloads/") {
                if let Ok(named)=self.user_home_path(owner,b"") {
                    let destination=named.child(b"downloads").and_then(|p|p.child(&path[49..])).ok_or(ObjectError::InvalidPath)?;
                    self.attach_record(destination.as_bytes(),id)?;
                }
            }
            Ok(id)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: copy_attached
    // DESC: Shares immutable content under a distinct ObjectId and atomically attaches independent copied metadata.
    // ------------------=
    pub fn copy_attached(
        &mut self,
        source: ObjectId,
        destination: &[u8],
    ) -> Result<ObjectId, ObjectError> {
        let before = self.begin()?;
        let result = self.copy_record_attached(source, destination);
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: copy_path_attached
    // DESC: Atomically duplicates one namespace entry and every descendant beneath a new path.
    // ------------------=
    pub fn copy_path_attached(
        &mut self,
        source_path: &[u8],
        destination: &[u8],
    ) -> Result<ObjectId, ObjectError> {
        validate_path(source_path)?;
        validate_path(destination)?;
        if source_path == destination
            || (destination.starts_with(source_path)
                && destination.get(source_path.len()) == Some(&b'/'))
        {
            return Err(ObjectError::InvalidPath);
        }
        let source = self.resolve(source_path)?;
        for entry in self.state.entries.iter().filter(|entry| entry.used) {
            let path = entry.path();
            if path != source_path
                && !(path.starts_with(source_path) && path.get(source_path.len()) == Some(&b'/'))
            {
                continue;
            }
            let suffix = &path[source_path.len()..];
            if destination.len() + suffix.len() > MAX_PATH {
                return Err(ObjectError::InvalidPath);
            }
            let mut candidate = [0u8; MAX_PATH];
            candidate[..destination.len()].copy_from_slice(destination);
            candidate[destination.len()..destination.len() + suffix.len()].copy_from_slice(suffix);
            let candidate = &candidate[..destination.len() + suffix.len()];
            if self
                .state
                .entries
                .iter()
                .any(|current| current.used && current.path() == candidate)
            {
                return Err(ObjectError::NameConflict);
            }
        }

        let before = self.begin()?;
        let result = (|| {
            let root = self.copy_record_attached(source, destination)?;
            for index in 0..MAX_ENTRIES {
                let entry = self.state.entries[index];
                if !entry.used {
                    continue;
                }
                let path = entry.path();
                if path == source_path
                    || !path.starts_with(source_path)
                    || path.get(source_path.len()) != Some(&b'/')
                {
                    continue;
                }
                let suffix = &path[source_path.len()..];
                let mut target = [0u8; MAX_PATH];
                target[..destination.len()].copy_from_slice(destination);
                target[destination.len()..destination.len() + suffix.len()].copy_from_slice(suffix);
                self.copy_record_attached(
                    entry.target,
                    &target[..destination.len() + suffix.len()],
                )?;
            }
            Ok(root)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: copy_record_attached
    // DESC: Copies one object record inside an existing transaction, including versionless namespace nodes.
    // ------------------=
    fn copy_record_attached(
        &mut self,
        source: ObjectId,
        destination: &[u8],
    ) -> Result<ObjectId, ObjectError> {
        let name = destination
            .rsplit(|byte| *byte == b'/')
            .next()
            .unwrap_or(&[]);
        let id = self.copy_record(source, name)?;
        if sdk_package::get(source).is_some() {
            let parent_end = destination.iter().rposition(|byte| *byte == b'/').ok_or(ObjectError::InvalidPath)?;
            if let Ok(parent) = self.resolve(&destination[..parent_end]) {
                let metadata = self.metadata(parent)?;
                if metadata.kind != ObjectType::NamespaceNode || metadata.space != Space::Personal {
                    return Err(ObjectError::Unauthorized);
                }
                let index = self.object_index(id)?;
                self.state.objects[index].owner = metadata.owner;
            } else {
                return Err(ObjectError::NamespaceNotFound);
            }
        }
        self.attach_record(destination, id)?;
        Ok(id)
    }

    // ------------------------=
    // FUNC: copy_record
    // DESC: Creates a distinct application record sharing verified immutable backing, independently from any namespace attachment.
    // ------------------=
    fn copy_record(&mut self, source: ObjectId, name: &[u8]) -> Result<ObjectId, ObjectError> {
        if let Some(entry) = sdk_package::get(source) {
            let data = entry.data.ok_or(ObjectError::UnsupportedFormat)?;
            if data.len() > MAX_CONTENT { return Err(ObjectError::InsufficientCapacity); }
            let id = self.create_record(name, sdk_package::metadata(entry).kind, Space::Personal)?;
            self.write_record(id, data)?;
            return Ok(id);
        }
        self.allow_public_identity_access(source)?;
        let source_index = self.object_index(source)?;
        let source_record = self.state.objects[source_index];
        if source_record.tombstone {
            return Err(ObjectError::NotFound);
        }
        let shared = if source_record.current_version == 0 {
            None
        } else {
            // Preserve the original copy contract: corrupt source content is
            // rejected before a new namespace reference can be committed.
            self.read(source, None, &mut [0; MAX_CONTENT])?;
            Some(
                *self
                    .state
                    .versions
                    .iter()
                    .find(|v| {
                        v.used && v.object == source && v.number == source_record.current_version
                    })
                    .ok_or(ObjectError::InvalidVersion)?,
            )
        };
        let id = self.create_record(
            name,
            type_from_u8(source_record.kind)?,
            space_from_u8(source_record.space)?,
        )?;
        let target_index = self.object_index(id)?;
        self.state.objects[target_index].owner = source_record.owner;
        self.state.objects[target_index].flags = source_record.flags;
        self.state.objects[target_index].content_type = source_record.content_type;
        self.state.objects[target_index].tags_len = source_record.tags_len;
        self.state.objects[target_index].tags = source_record.tags;
        if let Some(shared) = shared {
            let slot = self
                .state
                .versions
                .iter()
                .position(|v| !v.used)
                .ok_or(ObjectError::InsufficientCapacity)?;
            self.state.versions[slot] = VersionRecord {
                object: id,
                number: 1,
                parent: 0,
                generation: self.state.generation + 1,
                ..shared
            };
            self.state.objects[target_index].current_version = 1;
        }
        Ok(id)
    }

    // ------------------------=
    // FUNC: delete_namespace
    // DESC: Atomically removes an empty Namespace reference and rejects non-empty containers by default.
    // ------------------=
    pub fn delete_namespace(&mut self, path: &[u8]) -> Result<ObjectId, ObjectError> {
        if matches!(
            path,
            b"/" | b"/system" | b"/home" | b"/apps" | b"/shared" | b"/recovery" | b"/trash"
        ) {
            return Err(ObjectError::Unauthorized);
        }
        let id = self.resolve(path)?;
        self.allow_public_identity_access(id)?;
        let metadata = self.metadata(id)?;
        if metadata.kind != ObjectType::NamespaceNode {
            return Err(ObjectError::InvalidObject);
        }
        let has_child = self.state.entries.iter().any(|entry| {
            entry.used
                && entry.path().len() > path.len()
                && entry.path().starts_with(path)
                && entry.path().get(path.len()) == Some(&b'/')
        });
        if has_child {
            return Err(ObjectError::Busy);
        }
        self.remove_path(path)
    }

    // ------------------------=
    // FUNC: destroy_explicit
    // DESC: Permanently tombstones a non-system ObjectId only through an explicit authorized path.
    // ------------------=
    pub fn destroy_explicit(&mut self, id: ObjectId, authorized: bool) -> Result<(), ObjectError> {
        if !authorized {
            return Err(ObjectError::Unauthorized);
        }
        let before = self.begin()?;
        let result = (|| {
            let object = self.object_index(id)?;
            if self.state.objects[object].space == Space::System as u8
                || self.state.objects[object].flags & 1 != 0
                || self.state.relationships.iter().any(|relationship| {
                    relationship.used && (relationship.source == id || relationship.target == id)
                })
            {
                return Err(ObjectError::Unauthorized);
            }
            for entry in self
                .state
                .entries
                .iter_mut()
                .filter(|entry| entry.used && entry.target == id)
            {
                entry.used = false;
            }
            self.state.objects[object].tombstone = true;
            self.state.objects[object].modified = object_timestamp(self.state.generation + 1);
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: write
    // DESC: Implements the write operation.
    // ------------------=
    pub fn write(&mut self, id: ObjectId, content: &[u8]) -> Result<u32, ObjectError> {
        self.allow_public_spatial_access(id)?;
        let before = self.begin()?;
        let result = self.write_record(id, content);
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: append_app_error
    // DESC: Persists complete bounded supervisor events per application without accumulating object versions.
    // ------------------=
    pub(crate) fn append_app_error(&mut self,path:&[u8],entry:&[u8])->Result<(),ObjectError> {
        let name = path.strip_prefix(b"/Logs/").and_then(|n| n.strip_suffix(b".log")).ok_or(ObjectError::InvalidPath)?;
        if name.is_empty() || name.len()>28 || !name.iter().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-')) {
            return Err(ObjectError::InvalidPath);
        }
        if entry.len()>768 || entry.iter().filter(|b|**b==b'\n').count()!=2 || !entry.ends_with(b"\n") {
            return Err(ObjectError::InvalidPath);
        }
        match self.resolve(b"/Logs") {
            Ok(id) if self.metadata(id)?.kind == ObjectType::NamespaceNode => {},
            Ok(_) => return Err(ObjectError::InvalidPath),
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => {
                self.create_attached(b"Logs", ObjectType::NamespaceNode, Space::Personal, b"", b"/Logs")?;
            }
            Err(error) => return Err(error),
        }
        match self.resolve(path) {
            Ok(id) => {
                if self.metadata(id)?.kind != ObjectType::Text { return Err(ObjectError::InvalidPath); }
                let mut history = [0u8; 4096];
                let used = self.read(id, None, &mut history)?;
                let mut start = 0;
                while used-start+entry.len() > history.len() {
                    start = history[start..used].iter().position(|b|*b==b'\n').map_or(used,|pos|start+pos+1);
                    start = history[start..used].iter().position(|b|*b==b'\n').map_or(used,|pos|start+pos+1);
                }
                history.copy_within(start..used,0);
                let end = used-start+entry.len();
                history[used-start..end].copy_from_slice(entry);
                self.replace_state(id,&history[..end])?;
            }
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => {
                self.create_attached(&path[6..],ObjectType::Text,Space::Personal,entry,path)?;
            }
            Err(error) => return Err(error),
        }
        Ok(())
    }

    // ------------------------=
    // FUNC: audio_pipeline_log_commit
    // DESC: Creates the canonical log namespace and rotates sixteen bounded native text checkpoints without growing version history.
    // ------------------=
    pub fn audio_pipeline_log_commit(&mut self,slot:u8,content:&[u8])->Result<u32,ObjectError> {
        if slot>=16 || content.len()>MAX_CONTENT {return Err(ObjectError::InsufficientCapacity);}
        for path in [b"/Logs".as_slice(),b"/Logs/ai.audiopipeline".as_slice()] {
            match self.resolve(path) {
                Ok(id) if self.metadata(id)?.kind==ObjectType::NamespaceNode=>{},
                Ok(_)=>return Err(ObjectError::InvalidPath),
                Err(ObjectError::NotFound|ObjectError::NamespaceNotFound)=>{
                    let name=path.rsplit(|b|*b==b'/').next().ok_or(ObjectError::InvalidPath)?;
                    self.create_attached(name,ObjectType::NamespaceNode,Space::Personal,b"",path)?;
                },
                Err(e)=>return Err(e),
            }
        }
        let mut path=*b"/Logs/ai.audiopipeline/pipeline-00.log";
        let at=path.len()-6;path[at]=b'0'+slot/10;path[at+1]=b'0'+slot%10;
        match self.resolve(&path) {
            Ok(id) if self.metadata(id)?.kind==ObjectType::Text=>self.replace_state(id,content),
            Ok(_)=>Err(ObjectError::InvalidPath),
            Err(ObjectError::NotFound|ObjectError::NamespaceNotFound)=>{
                self.create_attached(&path[22..],ObjectType::Text,Space::Personal,content,&path)?;Ok(1)
            },
            Err(e)=>Err(e),
        }
    }

    // ------------------------=
    // FUNC: checkpoint
    // DESC: Atomically replaces a durable system checkpoint without consuming unbounded version slots.
    // ------------------=
    pub(crate) fn checkpoint(&mut self, path: &[u8], content: &[u8]) -> Result<u32, ObjectError> {
        let id = self.resolve(path)?;
        self.replace_state(id, content)
    }

    // ------------------------=
    // FUNC: checkpoint_fabric_provider
    // DESC: Creates or atomically replaces private provider policy and replay protection on new and upgraded stores.
    // ------------------=
    pub(crate) fn checkpoint_fabric_provider(&mut self, content: &[u8]) -> Result<u32, ObjectError> {
        if !fabric_provider_state::validate(content) { return Err(ObjectError::CorruptContent); }
        match self.resolve(fabric_provider_state::PATH) {
            Ok(id) => {
                let record = &self.state.objects[self.object_index(id)?];
                if record.space != Space::System as u8 || record.kind != ObjectType::Metadata as u8
                    || &record.name[..record.name_len as usize] != b"fabric-provider" {
                    return Err(ObjectError::Unauthorized);
                }
                self.replace_state(id, content)
            },
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => self.create_attached(
                b"fabric-provider", ObjectType::Metadata, Space::System, content,
                fabric_provider_state::PATH).map(|_| 1),
            Err(error) => Err(error),
        }
    }

    // ------------------------=
    // FUNC: read_fabric_provider
    // DESC: Reads only the private System Space provider checkpoint, rejecting substituted object types.
    // ------------------=
    pub(crate) fn read_fabric_provider(&mut self, out: &mut [u8]) -> Result<usize, ObjectError> {
        let id = self.resolve(fabric_provider_state::PATH)?;
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8 || record.kind != ObjectType::Metadata as u8
            || &record.name[..record.name_len as usize] != b"fabric-provider" { return Err(ObjectError::Unauthorized); }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: checkpoint_automation
    // DESC: Creates or replaces a validated job catalog atomically, including migration of stores created before automation support.
    // ------------------=
    pub(crate) fn checkpoint_automation(&mut self, content: &[u8]) -> Result<u32, ObjectError> {
        automation_catalog::Catalog::decode(content).map_err(|_| ObjectError::CorruptContent)?;
        match self.resolve(automation_catalog::PATH) {
            Ok(id) => self.replace_state(id, content),
            Err(ObjectError::NotFound | ObjectError::NamespaceNotFound) => self.create_attached(
                b"automation-state", ObjectType::Metadata, Space::System, content,
                automation_catalog::PATH).map(|_| 1),
            Err(error) => Err(error),
        }
    }

    // ------------------------=
    // FUNC: read_automation
    // DESC: Loads the exact private system job checkpoint without granting generic file access to persistent execution authority.
    // ------------------=
    pub(crate) fn read_automation(&mut self, out: &mut [u8]) -> Result<usize, ObjectError> {
        let id = self.resolve(automation_catalog::PATH)?;
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8 || record.kind != ObjectType::Metadata as u8
            || &record.name[..record.name_len as usize] != b"automation-state" { return Err(ObjectError::Unauthorized); }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: replace_state
    // DESC: Replaces a checkpoint object with bounded history using copy-on-write data and atomic metadata.
    // ------------------=
    pub(crate) fn replace_state(
        &mut self,
        id: ObjectId,
        content: &[u8],
    ) -> Result<u32, ObjectError> {
        let before = self.begin()?;
        let result = self.replace_state_record(id, content);
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: replace_state_record
    // DESC: Replaces bounded checkpoint history within an already-owned atomic native transaction.
    // ------------------=
    fn replace_state_record(&mut self, id: ObjectId, content: &[u8]) -> Result<u32, ObjectError> {
        // The owning transaction already retains complete rollback state. Only
        // old extents are needed here; copying every VersionRecord adds 48 KiB
        // to the native command stack after the version table expansion.
        let mut previous_extents = [0u32; MAX_VERSIONS];
        let mut previous_blocks = [0u16; MAX_VERSIONS];
        let mut previous_count = 0;
        // Release metadata slots only. Old data remains allocated until the new
        // content is written, so a failed write cannot damage the committed root.
        for version in &mut self.state.versions {
            if version.used && version.object == id {
                previous_extents[previous_count] = version.extent;
                previous_blocks[previous_count] = version.blocks;
                previous_count += 1;
                version.used = false;
            }
        }
        let result = self.write_record(id, content);
        if result.is_ok() {
            for index in 0..previous_count {
                let first = previous_extents[index] as usize;
                for block in first..first + previous_blocks[index] as usize {
                    self.release_unreferenced_block(block);
                }
            }
        }
        result
    }

    // ------------------------=
    // FUNC: release_unreferenced_block
    // DESC: Reclaims immutable content only after all durable-version references have been removed from the candidate transaction.
    // ------------------=
    fn release_unreferenced_block(&mut self, block: usize) -> bool {
        if self.state.versions.iter().any(|v| {
            v.used && block >= v.extent as usize && block < v.extent as usize + v.blocks as usize
        }) {
            return false;
        }
        let allocated = bit(&self.state.allocation, block);
        set_bit(&mut self.state.allocation, block, false);
        allocated
    }

    // ------------------------=
    // FUNC: write_record
    // DESC: Writes or updates write record data.
    // ------------------=
    fn write_record(&mut self, id: ObjectId, content: &[u8]) -> Result<u32, ObjectError> {
        self.write_record_limit(id, content, MAX_CONTENT)
    }

    // ------------------------=
    // FUNC: write_record_limit
    // DESC: Uses the same transactional native extents with an explicit service-specific content bound.
    // ------------------=
    fn write_record_limit(
        &mut self,
        id: ObjectId,
        content: &[u8],
        limit: usize,
    ) -> Result<u32, ObjectError> {
        if content.len() > limit {
            return Err(ObjectError::InsufficientCapacity);
        }
        let object = self.object_index(id)?;
        if self
            .state
            .versions
            .iter()
            .any(|v| v.used && v.object == id && matches!(v.storage_role, 1 | 2 | 4 | 5))
        {
            return Err(ObjectError::Unauthorized);
        }
        if self.state.objects[object].tombstone {
            return Err(ObjectError::NotFound);
        }
        let version = self.state.objects[object]
            .current_version
            .checked_add(1)
            .ok_or(ObjectError::InvalidVersion)?;
        let vslot = self
            .state
            .versions
            .iter()
            .position(|x| !x.used)
            .ok_or(ObjectError::InsufficientCapacity)?;
        let blocks = ((content.len() + 4095) / 4096).max(1) as u16;
        let space = space_from_u8(self.state.objects[object].space)?;
        let extent = self.allocate(space, blocks)?;
        self.write_content(extent, blocks, content)?;
        let crc = crc32(content);
        self.state.versions[vslot] = VersionRecord {
            used: true,
            storage_role: 0,
            object: id,
            number: version,
            extent,
            blocks,
            size: content.len() as u32,
            content_crc: crc,
            parent: self.state.objects[object].current_version,
            generation: self.state.generation + 1,
        };
        self.state.objects[object].current_version = version;
        self.state.objects[object].modified = object_timestamp(self.state.generation + 1);
        Ok(version)
    }

    // ------------------------=
    // FUNC: read
    // DESC: Implements the read operation.
    // ------------------=
    pub fn read(
        &mut self,
        id: ObjectId,
        version: Option<u32>,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        if let Some(entry) = sdk_package::get(id) {
            return sdk_package::read(entry, version, out);
        }
        self.allow_public_spatial_access(id)?;
        self.read_internal(id, version, out)
    }

    // ------------------------=
    // FUNC: allow_public_spatial_access
    // DESC: Keeps private shell checkpoints out of generic object operations, including aliases.
    // ------------------=
    fn allow_public_spatial_access(&self, id: ObjectId) -> Result<(), ObjectError> {
        if sdk_package::get(id).is_some() { return Err(ObjectError::Unauthorized); }
        self.allow_public_identity_access(id)?;
        let record = &self.state.objects[self.object_index(id)?];
        if matches!(&record.name[..record.name_len as usize],b"@hermes-memory"|b"@aikit-memory")
            || record.space == Space::System as u8
            && matches!(
                &record.name[..record.name_len as usize],
                b"@spatial-state"
                    | b"@hermes-memory"
                    | b"@browser-favorites"
                    | b"@font-preferences"
                    | b"@weather-city"
                    | b"@editor-preferences"
                    | b"@generated-apps"
                    | b"@python-packages"
                    | b"@python-data"
            )
        {
            Err(ObjectError::Unauthorized)
        } else {
            Ok(())
        }
    }

    // ------------------------=
    // FUNC: is_identity_state
    // DESC: Recognizes the private identity record by immutable type, system space and object name, regardless of aliases.
    // ------------------=
    fn is_identity_state(&self, id: ObjectId) -> Result<bool, ObjectError> {
        if sdk_package::get(id).is_some() { return Ok(false); }
        let record = &self.state.objects[self.object_index(id)?];
        Ok(record.space == Space::System as u8
            && record.kind == ObjectType::IdentityData as u8
            && &record.name[..record.name_len as usize] == b"identity-state")
    }

    // ------------------------=
    // FUNC: allow_public_identity_access
    // DESC: Rejects generic access to identity credentials and account authority without restricting unrelated objects.
    // ------------------=
    fn allow_public_identity_access(&self, id: ObjectId) -> Result<(), ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        let name = &record.name[..record.name_len as usize];
        if self.is_identity_state(id)? || matches!(name, b"@ssh-user-private" | b"@ssh-user-public" | b"@ssh-user-directory")
            || record.space == Space::System as u8
            && matches!(name, b"@bluetooth-bonds" | b"@ssh-host-key" | b"@ssh-config" | b"automation-state" | b"fabric-provider") {
            Err(ObjectError::Unauthorized)
        } else { Ok(()) }
    }

    // ------------------------=
    // FUNC: check_bluetooth_record
    // DESC: Validates immutable service ownership before allowing access to bond credentials.
    // ------------------=
    pub(crate) fn check_bluetooth_record(&self,id:ObjectId)->Result<(),ObjectError>{
        let r=&self.state.objects[self.object_index(id)?];
        if r.owner!=ObjectId(*b"InfinityBT000001") || r.space!=Space::System as u8 || r.kind!=ObjectType::Metadata as u8 ||
           &r.name[..r.name_len as usize]!=b"@bluetooth-bonds"{return Err(ObjectError::Unauthorized);}
        Ok(())
    }
    // ------------------------=
    // FUNC: read_bluetooth_record
    // DESC: Reads current bond data after validating the service object identity.
    // ------------------=
    pub(crate) fn read_bluetooth_record(&mut self,id:ObjectId,out:&mut[u8])->Result<usize,ObjectError>{
        self.check_bluetooth_record(id)?;self.read_internal(id,None,out)
    }
    // ------------------------=
    // FUNC: read_identity_state
    // DESC: Reads current private identity bytes only through the trusted loader after validating exact object metadata.
    // ------------------=
    pub(crate) fn read_identity_state(&mut self, id: ObjectId, out: &mut [u8]) -> Result<usize, ObjectError> {
        if !self.is_identity_state(id)? { return Err(ObjectError::Unauthorized); }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_spatial_state
    // DESC: Reads a private shell checkpoint only after its caller validates the active owner session.
    // ------------------=
    pub(crate) fn read_spatial_state(
        &mut self,
        id: ObjectId,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8
            || &record.name[..record.name_len as usize] != b"@spatial-state"
        {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_wallpaper_preference
    // DESC: Restricts private wallpaper references to their authenticated native service.
    // ------------------=
    pub(crate) fn read_wallpaper_preference(&mut self,id:ObjectId,out:&mut[u8])->Result<usize,ObjectError>{
        let record=&self.state.objects[self.object_index(id)?];
        if record.space!=Space::System as u8 || &record.name[..record.name_len as usize]!=b"@wallpaper"{return Err(ObjectError::Unauthorized);}
        self.read_internal(id,None,out)
    }

    // ------------------------=
    // FUNC: read_aikit_memory
    // DESC: Restricts catalog reads to the matching owner and native memory object type.
    // ------------------=
    pub(crate) fn read_aikit_memory(&mut self,id:ObjectId,owner:ObjectId,out:&mut[u8])->Result<usize,ObjectError>{
        let record=&self.state.objects[self.object_index(id)?];
        if record.owner!=owner || record.space!=Space::Personal as u8 || record.kind!=ObjectType::Metadata as u8
            || &record.name[..record.name_len as usize]!=b"@aikit-memory" {return Err(ObjectError::Unauthorized);}
        self.read_internal(id,None,out)
    }

    // ------------------------=
    // FUNC: read_hermes_memory
    // DESC: Reads the owner-bound private Hermes document after session authorization.
    // ------------------=
    pub(crate) fn read_hermes_memory(&mut self,id:ObjectId,owner:ObjectId,out:&mut[u8])->Result<usize,ObjectError>{
        let record=&self.state.objects[self.object_index(id)?];
        if record.owner!=owner
            || &record.name[..record.name_len as usize]!=b"@hermes-memory" {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id,None,out)
    }

    // ------------------------=
    // FUNC: ensure_user_home
    // DESC: Creates display-name directories once; existing homes follow immutable identity through display-name edits.
    // ------------------=
    pub fn ensure_user_home(&mut self,owner:ObjectId,name:&[u8])->Result<user_home::Path,ObjectError>{
        let home = self.user_home_path(owner, name)?;
        let complete=[b"".as_slice(),b"documents",b"downloads",b"pictures",b"music",b"videos",b"media",b"projects",b"trash",b"desktop"].iter().all(|child|{
            let path=if child.is_empty(){Some(home)}else{home.child(child)};
            path.is_some_and(|path|self.state.entries.iter().any(|e|e.used&&e.path()==path.as_bytes()
                && self.object_index(e.target).is_ok_and(|i|self.state.objects[i].owner==owner
                    && self.state.objects[i].kind==ObjectType::NamespaceNode as u8)))
        });
        let aliases=self.home_download_aliases(owner,home,false)?;
        if complete && aliases==0{return Ok(home);}
        let before=self.begin()?;
        let result=self.ensure_user_home_record(owner, home).and_then(|home|{self.home_download_aliases(owner,home,true)?;Ok(home)});
        self.finish(before,result)
    }

    // ------------------------=
    // FUNC: home_download_aliases
    // DESC: Exposes identity-addressed browser downloads in the display-name home without duplicating content or crossing owners.
    // ------------------=
    fn home_download_aliases(&mut self,owner:ObjectId,home:user_home::Path,write:bool)->Result<usize,ObjectError>{
        let mut prefix=[0u8;49];prefix[..6].copy_from_slice(b"/home/");
        for(i,b)in owner.0.iter().enumerate(){prefix[6+i*2]=b"0123456789abcdef"[(b>>4)as usize];prefix[7+i*2]=b"0123456789abcdef"[(b&15)as usize];}
        prefix[38..].copy_from_slice(b"/downloads/");
        let mut count=0;
        for i in 0..MAX_ENTRIES {
            let entry=self.state.entries[i];if !entry.used||!entry.path().starts_with(&prefix){continue;}
            if self.metadata(entry.target)?.owner!=owner{continue;}
            let Some(path)=home.child(b"downloads").and_then(|p|p.child(&entry.path()[49..]))else{continue;};
            if self.resolve(path.as_bytes()).is_ok(){continue;}
            count+=1;if write{self.attach_record(path.as_bytes(),entry.target)?;}
        }Ok(count)
    }

    // ------------------------=
    // FUNC: checkpoint_identity
    // DESC: Commits an account record and its optional new personal folders in one native transaction.
    // ------------------=
    pub(crate) fn checkpoint_identity(
        &mut self,
        content: &[u8],
        new_home: Option<(ObjectId, &[u8])>,
    ) -> Result<u32, ObjectError> {
        self.checkpoint_identity_enrolled(content, new_home, None)
    }

    // ------------------------=
    // FUNC: checkpoint_identity_enrolled
    // DESC: Atomically publishes identity, home, generated key files and their immutable owner metadata.
    // ------------------=
    pub(crate) fn checkpoint_identity_enrolled(
        &mut self, content: &[u8], new_home: Option<(ObjectId, &[u8])>,
        ssh_files: Option<(&[u8], &[u8])>,
    ) -> Result<u32, ObjectError> {
        if ssh_files.is_some() && new_home.is_none() { return Err(ObjectError::InvalidObject); }
        let identity = self.resolve(b"/system/identity/state")?;
        if !self.is_identity_state(identity)? { return Err(ObjectError::Unauthorized); }
        let home = match new_home {
            Some((owner, name)) => Some((owner, self.account_home_path(owner, name)?)),
            None => None,
        };
        let before = self.begin()?;
        let result = (|| {
            if let Some((owner, path)) = home {
                self.ensure_user_home_record(owner, path)?;
                if let Some((private, public)) = ssh_files {
                    self.create_user_ssh_records(owner, path, private, public)?;
                }
            }
            self.replace_state_record(identity, content)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: account_home_path
    // DESC: Keeps retained or same-name accounts separate by suffixing a conflicting new home with its immutable ID.
    // ------------------=
    fn account_home_path(&self, owner: ObjectId, name: &[u8]) -> Result<user_home::Path, ObjectError> {
        match self.user_home_path(owner, name) {
            Err(ObjectError::NameConflict) => {
                let text = core::str::from_utf8(name).map_err(|_| ObjectError::InvalidObject)?;
                let mut length = text.len().min(24);
                while !text.is_char_boundary(length) { length -= 1; }
                let mut unique = [0u8; 57];
                unique[..length].copy_from_slice(&name[..length]);
                unique[length] = b'.';
                for (index, byte) in owner.0.iter().enumerate() {
                    unique[length + 1 + index * 2] = b"0123456789abcdef"[(byte >> 4) as usize];
                    unique[length + 2 + index * 2] = b"0123456789abcdef"[(byte & 15) as usize];
                }
                self.user_home_path(owner, &unique[..length + 33])
            }
            result => result,
        }
    }

    // ------------------------=
    // FUNC: user_home_path
    // DESC: Resolves an immutable owner's existing home or validates a proposed unoccupied directory.
    // ------------------=
    fn user_home_path(&self, owner: ObjectId, name: &[u8]) -> Result<user_home::Path, ObjectError> {
        if owner.0==[0;16]{return Err(ObjectError::Unauthorized);}
        let mut existing=None;
        for entry in self.state.entries.iter().filter(|e|e.used){
            let path=entry.path();
            if path.starts_with(b"/home/")&&!path[6..].contains(&b'/')
                && !(path.len()==38&&path[6..].iter().all(u8::is_ascii_hexdigit))
                && self.state.objects[self.object_index(entry.target)?].owner==owner
                && self.state.objects[self.object_index(entry.target)?].kind==ObjectType::NamespaceNode as u8{
                let mut result=user_home::Path{bytes:[0;96],len:path.len()};
                result.bytes[..path.len()].copy_from_slice(path);existing=Some(result);break;
            }
        }
        let home=existing.or_else(||user_home::Path::new(name))
            .ok_or(ObjectError::InvalidObject)?;
        if self.state.entries.iter().any(|e|e.used&&e.path()==home.as_bytes()
            && self.object_index(e.target).is_ok_and(|i|self.state.objects[i].owner!=owner)){return Err(ObjectError::NameConflict);}
        Ok(home)
    }

    // ------------------------=
    // FUNC: ensure_user_home_record
    // DESC: Materializes owner-scoped home directories inside a caller-owned storage transaction.
    // ------------------=
    fn ensure_user_home_record(&mut self, owner: ObjectId, home: user_home::Path) -> Result<user_home::Path, ObjectError> {
            let media=home.child(b"media").ok_or(ObjectError::InvalidPath)?;
            let marker=home.child(b".template-version").ok_or(ObjectError::InvalidPath)?;
            let seed=self.resolve(marker.as_bytes()).is_err();
            for child in [b"".as_slice(),b"documents",b"downloads",b"pictures",b"music",b"videos",b"media",b"projects",b"trash",b"desktop"]{
                let path=if child.is_empty(){home}else{home.child(child).ok_or(ObjectError::InvalidObject)?};
                if let Some(entry)=self.state.entries.iter().find(|e|e.used&&e.path()==path.as_bytes()){
                    let record=&self.state.objects[self.object_index(entry.target)?];
                    if record.owner!=owner||record.kind!=ObjectType::NamespaceNode as u8{return Err(ObjectError::Unauthorized);}
                    continue;
                }
                let label=if child.is_empty(){b"@user-home".as_slice()}else{child};
                let id=self.create_record(label,ObjectType::NamespaceNode,Space::Personal)?;
                let index=self.object_index(id)?;self.state.objects[index].owner=owner;
                self.attach_record(path.as_bytes(),id)?;
            }
        if seed {
            for (name,data) in [
                (b"hello.c".as_slice(),include_bytes!("../../sdk/user-template/documents/hello.c").as_slice()),
                (b"hello.py",include_bytes!("../../sdk/user-template/documents/hello.py").as_slice()),
                (b"native_demo.py",include_bytes!("../../sdk/user-template/documents/native_demo.py").as_slice()),
                (b"profile-example.json",include_bytes!("../../sdk/user-template/documents/profile-example.json").as_slice()),
            ] {
                self.seed_home_file(owner,home,b"documents",name,data,ObjectType::Text)?;
            }
            #[cfg(all(feature="native-python",target_os="none",any(target_arch="aarch64",target_arch="x86_64")))]
            self.seed_home_file(owner,home,b"documents",b"infinity_native_test.so",
                crate::runtime::native_python_package::EXAMPLE_EXTENSION,ObjectType::Blob)?;
            for (name,folder,data) in [
                (b"Chime.wav".as_slice(),b"music".as_slice(),include_bytes!("../../runtime/install/System/Infinity-Chime.wav").as_slice()),
                (b"Melody.mp3",b"music",include_bytes!("../../runtime/install/System/Infinity-Melody.mp3").as_slice()),
                (b"Motion.mp4",b"videos",include_bytes!("../../runtime/install/System/Infinity-Motion.mp4").as_slice()),
            ] {
                let destination=home.child(folder).and_then(|p|p.child(name)).ok_or(ObjectError::InvalidPath)?;
                if self.resolve(destination.as_bytes()).is_ok(){continue;}
                let id=self.create_record(name,ObjectType::Blob,Space::Personal)?;
                let slot=self.object_index(id)?;self.state.objects[slot].owner=owner;
                self.write_record_limit(id,data,MAX_DOWNLOAD_CONTENT)?;
                self.attach_record(destination.as_bytes(),id)?;
                self.attach_record(media.child(name).ok_or(ObjectError::InvalidPath)?.as_bytes(),id)?;
            }
            self.seed_home_file(owner,home,b"",b".template-version",b"1\n",ObjectType::Text)?;
        }
        Ok(home)
    }

    // ------------------------=
    // FUNC: seed_home_file
    // DESC: Copies a template into an owner-private object without replacing existing edits.
    // ------------------=
    fn seed_home_file(&mut self,owner:ObjectId,home:user_home::Path,folder:&[u8],name:&[u8],data:&[u8],kind:ObjectType)->Result<(),ObjectError>{
        let parent=if folder.is_empty(){home}else{home.child(folder).ok_or(ObjectError::InvalidPath)?};
        let path=parent.child(name).ok_or(ObjectError::InvalidPath)?;
        if self.resolve(path.as_bytes()).is_ok(){return Ok(());}
        let id=self.create_record(name,kind,Space::Personal)?;
        let slot=self.object_index(id)?;self.state.objects[slot].owner=owner;
        self.write_record_limit(id,data,MAX_DOWNLOAD_CONTENT)?;
        self.attach_record(path.as_bytes(),id)
    }

    // ------------------------=
    // FUNC: migrate_hermes_home
    // DESC: Atomically moves only the matching owner's old system memory, retaining its ObjectId and versions.
    // ------------------=
    pub fn migrate_hermes_home(&mut self,owner:ObjectId,path:&[u8])->Result<(),ObjectError>{
        let old=b"/System/hermes-memory1.json";
        let Some(slot)=self.state.entries.iter().position(|e|e.used&&e.path()==old)else{return Ok(());};
        let id=self.state.entries[slot].target;let index=self.object_index(id)?;
        if self.state.objects[index].owner!=owner{return Ok(());}
        if self.state.entries.iter().any(|e|e.used&&e.path()==path){return Err(ObjectError::NameConflict);}
        if &self.state.objects[index].name[..self.state.objects[index].name_len as usize]!=b"@hermes-memory"{return Err(ObjectError::Unauthorized);}
        let before=self.begin()?;
        let result=(||{
            self.state.entries[slot].used=false;
            self.state.objects[index].space=Space::Personal as u8;
            self.attach_record(path,id)
        })();self.finish(before,result)
    }

    // ------------------------=
    // FUNC: read_browser_favorites
    // DESC: Reads private browser state only through the authenticated native browser service.
    // ------------------=
    pub(crate) fn read_browser_favorites(
        &mut self,
        id: ObjectId,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8
            || &record.name[..record.name_len as usize] != b"@browser-favorites"
        {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_font_preferences
    // DESC: Reads the private font checkpoint only after the caller validates the exact active session.
    // ------------------=
    pub(crate) fn read_font_preferences(
        &mut self,
        id: ObjectId,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8
            || &record.name[..record.name_len as usize] != b"@font-preferences"
        {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_weather_location
    // DESC: Reads the private weather location after active-session admission by the native service.
    // ------------------=
    pub(crate) fn read_weather_location(
        &mut self,
        id: ObjectId,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8
            || &record.name[..record.name_len as usize] != b"@weather-city"
        {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_editor_preferences
    // DESC: Reads the private editor checkpoint after active-session admission by the native service.
    // ------------------=
    pub(crate) fn read_editor_preferences(
        &mut self,
        id: ObjectId,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let record = &self.state.objects[self.object_index(id)?];
        if record.space != Space::System as u8
            || &record.name[..record.name_len as usize] != b"@editor-preferences"
        {
            return Err(ObjectError::Unauthorized);
        }
        self.read_internal(id, None, out)
    }

    // ------------------------=
    // FUNC: read_generated_apps
    // DESC: Reads the native generated-app catalog only through the authenticated catalog service.
    // ------------------=
    pub(crate) fn read_generated_apps(&mut self,id:ObjectId,out:&mut[u8])->Result<usize,ObjectError>{
        let record=&self.state.objects[self.object_index(id)?];
        if record.space!=Space::System as u8||&record.name[..record.name_len as usize]!=b"@generated-apps"{return Err(ObjectError::Unauthorized);}
        self.read_internal(id,None,out)
    }

    // ------------------------=
    // FUNC: read_internal
    // DESC: Validates and copies immutable object bytes for an already-admitted native read.
    // ------------------=
    fn read_internal(
        &mut self,
        id: ObjectId,
        version: Option<u32>,
        out: &mut [u8],
    ) -> Result<usize, ObjectError> {
        let oi = self.object_index(id)?;
        if self
            .state
            .versions
            .iter()
            .any(|v| v.used && v.object == id && matches!(v.storage_role, 1 | 5))
        {
            return Err(ObjectError::Busy);
        }
        if self.state.objects[oi].tombstone {
            return Err(ObjectError::NotFound);
        }
        let number = version.unwrap_or(self.state.objects[oi].current_version);
        let v = self
            .state
            .versions
            .iter()
            .find(|v| v.used && v.object == id && v.number == number)
            .copied()
            .ok_or(ObjectError::InvalidVersion)?;
        if v.storage_role == 4 {
            return Err(ObjectError::InsufficientCapacity);
        }
        if v.size as usize > out.len() {
            return Err(ObjectError::InsufficientCapacity);
        }
        self.read_content(v.extent, v.blocks, &mut out[..v.size as usize])?;
        if crc32(&out[..v.size as usize]) != v.content_crc {
            return Err(ObjectError::CorruptContent);
        }
        Ok(v.size as usize)
    }

    // ------------------------=
    // FUNC: restore
    // DESC: Implements the restore operation.
    // ------------------=
    pub fn restore(&mut self, id: ObjectId, version: u32) -> Result<u32, ObjectError> {
        let mut data = [0u8; MAX_CONTENT];
        let size = self.read(id, Some(version), &mut data)?;
        self.write(id, &data[..size])
    }

    // ------------------------=
    // FUNC: attach
    // DESC: Implements the attach operation.
    // ------------------=
    pub fn attach(&mut self, path: &[u8], id: ObjectId) -> Result<(), ObjectError> {
        self.allow_public_identity_access(id)?;
        self.allow_package_namespace_mutation(id)?;
        let before = self.begin()?;
        let result = (|| {
            self.object_index(id)?;
            self.attach_record(path, id)
        })();
        self.finish(before, result)
    }
    // ------------------------=
    // FUNC: recover_editor_documents
    // DESC: Relocates legacy editor references into Documents without replacing objects or conflicting files; failures retain the original reference.
    // ------------------=
    pub fn recover_editor_documents(&mut self) -> Result<usize, ObjectError> {
        let mut recovered = 0;
        for index in 0..self.state.entries.len() {
            let entry = self.state.entries[index];
            if !entry.used
                || !entry.path().starts_with(LEGACY_DOCUMENTS_PATH)
                || entry.path().get(LEGACY_DOCUMENTS_PATH.len()) != Some(&b'/')
            {
                continue;
            }
            let name = &entry.path()[LEGACY_DOCUMENTS_PATH.len() + 1..];
            if name.is_empty() || name.contains(&b'/') {
                continue;
            }
            let mut path = [0u8; MAX_PATH];
            let start = DOCUMENTS_PATH.len() + 1;
            path[..DOCUMENTS_PATH.len()].copy_from_slice(DOCUMENTS_PATH);
            path[DOCUMENTS_PATH.len()] = b'/';
            let length = name.len().min(MAX_PATH - start);
            path[start..start + length].copy_from_slice(&name[..length]);
            let mut end = start + length;
            let existing = self.resolve(&path[..end]).ok();
            if existing == Some(entry.target) {
                continue;
            }
            if existing.is_some() || length != name.len() {
                // A stable suffix prevents collisions and makes repeated recovery a no-op.
                end = end.min(MAX_PATH - 5).min(start + MAX_COMPONENT - 5);
                path[end] = b'~';
                for digit in 0..4 {
                    path[end + 1 + digit] = b"0123456789abcdef"[(index >> ((3 - digit) * 4)) & 15];
                }
                end += 5;
                if self.resolve(&path[..end]).is_ok() {
                    continue;
                }
            }
            self.move_entry(entry.path(), &path[..end])?;
            recovered += 1;
        }
        Ok(recovered)
    }
    // ------------------------=
    // FUNC: attach_record
    // DESC: Writes or updates attach record data.
    // ------------------=
    fn attach_record(&mut self, path: &[u8], id: ObjectId) -> Result<(), ObjectError> {
        if sdk_package::owns(path) { return Err(ObjectError::Unauthorized); }
        validate_path(path)?;
        if self
            .state
            .entries
            .iter()
            .any(|x| x.used && x.path() == path)
        {
            return Err(ObjectError::NameConflict);
        }
        let slot = self
            .state
            .entries
            .iter()
            .take(namespace_capacity(&self.state))
            .position(|x| !x.used)
            .ok_or(ObjectError::InsufficientCapacity)?;
        let mut stored = [0u8; MAX_PATH];
        stored[..path.len()].copy_from_slice(path);
        self.state.entries[slot] = NamespaceRecord {
            used: true,
            target: id,
            path_len: path.len() as u8,
            path: stored,
        };
        Ok(())
    }

    // ------------------------=
    // FUNC: resolve
    // DESC: Implements the resolve operation.
    // ------------------=
    pub fn resolve(&self, path: &[u8]) -> Result<ObjectId, ObjectError> {
        if let Some(id)=sdk_package::resolve(path) {return Ok(id);}
        if path.starts_with(b"/objects/") {
            let id = parse_id(&path[9..]).ok_or(ObjectError::InvalidPath)?;
            if sdk_package::get(id).is_some() { return Ok(id); }
            let slot = self.object_index(id)?;
            if self.state.objects[slot].tombstone {
                return Err(ObjectError::NotFound);
            }
            return Ok(id);
        }
        self.state
            .entries
            .iter()
            .find(|x| x.used && system_path_equal(x.path(), path))
            .map(|x| x.target)
            .ok_or(ObjectError::NamespaceNotFound)
    }

    // ------------------------=
    // FUNC: move_entry
    // DESC: Implements the move entry operation.
    // ------------------=
    pub fn move_entry(&mut self, from: &[u8], to: &[u8]) -> Result<(), ObjectError> {
        if sdk_package::owns(from) || sdk_package::owns(to) { return Err(ObjectError::Unauthorized); }
        let before = self.begin()?;
        let result = (|| {
            validate_path(from)?;
            validate_path(to)?;
            if from == to || (to.starts_with(from) && to.get(from.len()) == Some(&b'/')) {
                return Err(ObjectError::InvalidPath);
            }
            if !self
                .state
                .entries
                .iter()
                .any(|entry| entry.used && entry.path() == from)
            {
                return Err(ObjectError::NamespaceNotFound);
            }
            for entry in self.state.entries.iter().filter(|entry| entry.used) {
                let path = entry.path();
                if path != from && !(path.starts_with(from) && path.get(from.len()) == Some(&b'/'))
                {
                    continue;
                }
                let suffix = &path[from.len()..];
                self.allow_public_identity_access(entry.target)?;
                self.allow_package_namespace_mutation(entry.target)?;
                if to.len() + suffix.len() > MAX_PATH {
                    return Err(ObjectError::InvalidPath);
                }
                let mut candidate = [0u8; MAX_PATH];
                candidate[..to.len()].copy_from_slice(to);
                candidate[to.len()..to.len() + suffix.len()].copy_from_slice(suffix);
                let candidate = &candidate[..to.len() + suffix.len()];
                if self.state.entries.iter().any(|current| {
                    current.used
                        && current.path() != path
                        && !(current.path().starts_with(from)
                            && current.path().get(from.len()) == Some(&b'/'))
                        && current.path() == candidate
                }) {
                    return Err(ObjectError::NameConflict);
                }
            }
            for entry in self.state.entries.iter_mut().filter(|entry| entry.used) {
                let path = entry.path();
                if path != from && !(path.starts_with(from) && path.get(from.len()) == Some(&b'/'))
                {
                    continue;
                }
                let suffix_length = path.len() - from.len();
                let mut moved = [0u8; MAX_PATH];
                moved[..to.len()].copy_from_slice(to);
                moved[to.len()..to.len() + suffix_length].copy_from_slice(&path[from.len()..]);
                entry.path = moved;
                entry.path_len = (to.len() + suffix_length) as u8;
            }
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: detach
    // DESC: Implements the detach operation.
    // ------------------=
    pub fn detach(&mut self, path: &[u8]) -> Result<(), ObjectError> {
        if sdk_package::owns(path) { return Err(ObjectError::Unauthorized); }
        self.allow_public_identity_access(self.resolve(path)?)?;
        self.allow_package_namespace_mutation(self.resolve(path)?)?;
        let before = self.begin()?;
        let result = (|| {
            let slot = self
                .state
                .entries
                .iter()
                .position(|x| x.used && x.path() == path)
                .ok_or(ObjectError::NamespaceNotFound)?;
            self.state.entries[slot].used = false;
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: remove
    // DESC: Implements the remove operation.
    // ------------------=
    pub fn remove(&mut self, id: ObjectId) -> Result<(), ObjectError> {
        self.allow_public_spatial_access(id)?;
        let before = self.begin()?;
        let result = (|| {
            if self.state.entries.iter().any(|x| x.used && x.target == id) {
                return Err(ObjectError::NameConflict);
            }
            let slot = self.object_index(id)?;
            self.state.objects[slot].tombstone = true;
            self.state.objects[slot].modified = object_timestamp(self.state.generation + 1);
            Ok(())
        })();
        self.finish(before, result)
    }

    /// Removes the final namespace reference and tombstones its object in one
    /// generation. If another name still references the object, only this path
    /// is detached and the object remains live.
    // ------------------------=
    // FUNC: remove_path
    // DESC: Removes or invalidates remove path state.
    // ------------------=
    pub fn remove_path(&mut self, path: &[u8]) -> Result<ObjectId, ObjectError> {
        self.allow_public_identity_access(self.resolve(path)?)?;
        self.allow_package_namespace_mutation(self.resolve(path)?)?;
        let before = self.begin()?;
        let result = (|| {
            let slot = self
                .state
                .entries
                .iter()
                .position(|x| x.used && x.path() == path)
                .ok_or(ObjectError::NamespaceNotFound)?;
            let id = self.state.entries[slot].target;
            self.state.entries[slot].used = false;
            if !self.state.entries.iter().any(|x| x.used && x.target == id) {
                let object = self.object_index(id)?;
                self.state.objects[object].tombstone = true;
                self.state.objects[object].modified = object_timestamp(self.state.generation + 1);
            }
            Ok(id)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: update_metadata
    // DESC: Writes or updates update metadata data.
    // ------------------=
    pub fn update_metadata(
        &mut self,
        request: ObjectMetadataUpdateRequest<'_>,
    ) -> Result<(), ObjectError> {
        self.allow_public_spatial_access(request.object.id)?;
        let before = self.begin()?;
        let result = (|| {
            if request.tags.len() > 8 || core::str::from_utf8(request.tags).is_err() {
                return Err(ObjectError::InvalidObject);
            }
            let i = self.object_index(request.object.id)?;
            let mut tags = [0u8; 8];
            tags[..request.tags.len()].copy_from_slice(request.tags);
            let record = &mut self.state.objects[i];
            record.owner = request.owner;
            record.content_type = request.content_type as u16;
            record.flags = request.flags;
            record.tags = tags;
            record.tags_len = request.tags.len() as u8;
            record.modified = object_timestamp(self.state.generation + 1);
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: metadata
    // DESC: Implements the metadata operation.
    // ------------------=
    pub fn metadata(&self, id: ObjectId) -> Result<ObjectMetadata, ObjectError> {
        if let Some(entry) = sdk_package::get(id) { return Ok(sdk_package::metadata(entry)); }
        let i = self.object_index(id)?;
        let o = self.state.objects[i];
        Ok(ObjectMetadata {
            object: ObjectRef { id },
            kind: type_from_u8(o.kind)?,
            space: space_from_u8(o.space)?,
            owner: o.owner,
            content_type: content_type_from_u16(o.content_type)?,
            flags: o.flags,
            current_version: o.current_version,
            logical_size: self.current_size(id).unwrap_or(0),
            created: o.created,
            modified: o.modified,
            tags: o.tags,
            tags_len: o.tags_len,
        })
    }

    // ------------------------=
    // FUNC: inspect
    // DESC: Returns metadata and reference count without requiring a content version.
    // ------------------=
    pub fn inspect(&self, id: ObjectId) -> Result<(ObjectMetadata, usize), ObjectError> {
        Ok((self.metadata(id)?, self.namespace_refs(id)))
    }

    // ------------------------=
    // FUNC: relationship_attach
    // DESC: Implements the relationship attach operation.
    // ------------------=
    pub fn relationship_attach(
        &mut self,
        request: RelationshipAttachRequest,
    ) -> Result<(), ObjectError> {
        let before = self.begin()?;
        let result = (|| {
            self.object_index(request.source.id)?;
            self.object_index(request.target.id)?;
            if self.state.relationships.iter().any(|r| {
                r.used
                    && r.source == request.source.id
                    && r.target == request.target.id
                    && r.kind == request.kind as u16
            }) {
                return Err(ObjectError::NameConflict);
            }
            let slot = self
                .state
                .relationships
                .iter()
                .position(|r| !r.used)
                .ok_or(ObjectError::InsufficientCapacity)?;
            self.state.relationships[slot] = RelationshipRecord {
                used: true,
                source: request.source.id,
                target: request.target.id,
                kind: request.kind as u16,
                flags: request.flags,
                created: object_timestamp(self.state.generation + 1),
            };
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: relationship_detach
    // DESC: Implements the relationship detach operation.
    // ------------------=
    pub fn relationship_detach(
        &mut self,
        request: RelationshipDetachRequest,
    ) -> Result<(), ObjectError> {
        let before = self.begin()?;
        let result = (|| {
            let slot = self
                .state
                .relationships
                .iter()
                .position(|r| {
                    r.used
                        && r.source == request.source.id
                        && r.target == request.target.id
                        && r.kind == request.kind as u16
                })
                .ok_or(ObjectError::NotFound)?;
            self.state.relationships[slot].used = false;
            Ok(())
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: relationship_nth
    // DESC: Implements the relationship nth operation.
    // ------------------=
    pub fn relationship_nth(&self, source: ObjectId, index: usize) -> Option<RelationshipResult> {
        self.state
            .relationships
            .iter()
            .filter(|r| r.used && r.source == source)
            .nth(index)
            .and_then(|r| {
                Some(RelationshipResult {
                    source: ObjectRef { id: r.source },
                    kind: relationship_from_u16(r.kind).ok()?,
                    target: ObjectRef { id: r.target },
                    flags: r.flags,
                })
            })
    }

    // ------------------------=
    // FUNC: query_nth
    // DESC: Reads query nth data.
    // ------------------=
    pub fn query_nth(
        &self,
        request: ObjectQueryRequest,
        index: usize,
    ) -> Option<ObjectQueryResult> {
        self.state
            .objects
            .iter()
            .filter(|o| o.used && (request.include_tombstones || !o.tombstone))
            .filter(|o| request.kind.map(|v| v as u8 == o.kind).unwrap_or(true))
            .filter(|o| request.space.map(|v| v as u8 == o.space).unwrap_or(true))
            .nth(index)
            .and_then(|o| {
                let kind = type_from_u8(o.kind).ok()?;
                let space = space_from_u8(o.space).ok()?;
                Some(ObjectQueryResult {
                    object: ObjectRef { id: o.id },
                    kind,
                    space,
                    display_name: o.name,
                    display_name_length: o.name_len,
                    current_version: o.current_version,
                    logical_size: self.current_size(o.id).unwrap_or(0),
                })
            })
    }

    /// Deterministic, explicitly invoked reclamation. Only tombstoned objects
    /// with no namespace or relationship references are eligible.
    // ------------------------=
    // FUNC: collect
    // DESC: Implements the collect operation.
    // ------------------=
    pub fn collect(&mut self) -> Result<u32, ObjectError> {
        let before = self.begin()?;
        let result = (|| {
            let mut reclaimed = 0u32;
            for oi in 0..MAX_OBJECTS {
                let o = self.state.objects[oi];
                if !o.used
                    || !o.tombstone
                    || self
                        .state
                        .entries
                        .iter()
                        .any(|e| e.used && e.target == o.id)
                    || self
                        .state
                        .relationships
                        .iter()
                        .any(|r| r.used && (r.source == o.id || r.target == o.id))
                {
                    continue;
                }
                for vi in 0..MAX_VERSIONS {
                    let v = self.state.versions[vi];
                    if v.used && v.object == o.id {
                        self.state.versions[vi].used = false;
                        for b in v.extent as usize..v.extent as usize + v.blocks as usize {
                            reclaimed += self.release_unreferenced_block(b) as u32;
                        }
                    }
                }
                self.state.objects[oi].used = false;
            }
            self.compact_objects();
            Ok(reclaimed)
        })();
        self.finish(before, result)
    }

    // ------------------------=
    // FUNC: generation
    // DESC: Implements the generation operation.
    // ------------------=
    pub fn generation(&self) -> u64 {
        self.state.generation
    }
    // ------------------------=
    // FUNC: history_count
    // DESC: Implements the history count operation.
    // ------------------=
    pub fn history_count(&self, id: ObjectId) -> usize {
        if sdk_package::get(id).is_some() { return 1; }
        self.state
            .versions
            .iter()
            .filter(|v| v.used && v.object == id)
            .count()
    }
    // ------------------------=
    // FUNC: history_version_nth
    // DESC: Implements the history version nth operation.
    // ------------------=
    pub fn history_version_nth(&self, id: ObjectId, index: usize) -> Option<(u32, bool)> {
        if sdk_package::get(id).is_some() { return (index == 0).then_some((1, true)); }
        let current = self.current_version(id).ok()?;
        self.state
            .versions
            .iter()
            .filter(|v| v.used && v.object == id)
            .nth(index)
            .map(|v| (v.number, v.number == current))
    }
    // ------------------------=
    // FUNC: namespace_refs
    // DESC: Implements the namespace refs operation.
    // ------------------=
    pub fn namespace_refs(&self, id: ObjectId) -> usize {
        if sdk_package::get(id).is_some() { return 1; }
        self.state
            .entries
            .iter()
            .filter(|e| e.used && e.target == id)
            .count()
    }

    // ------------------------=
    // FUNC: namespace_ref_nth
    // DESC: Returns one authorized human Namespace reference for a stable ObjectId.
    // ------------------=
    pub fn namespace_ref_nth(&self, id: ObjectId, index: usize) -> Option<&[u8]> {
        if let Some(entry) = sdk_package::get(id) { return (index == 0).then_some(entry.path); }
        self.state
            .entries
            .iter()
            .filter(|entry| entry.used && entry.target == id)
            .nth(index)
            .map(NamespaceRecord::path)
    }
    // ------------------------=
    // FUNC: usage_blocks
    // DESC: Implements the usage blocks operation.
    // ------------------=
    pub fn usage_blocks(&self) -> u32 {
        self.state.allocation.iter().map(|b| b.count_ones()).sum()
    }
    // ------------------------=
    // FUNC: usage_by_space
    // DESC: Implements the usage by space operation.
    // ------------------=
    pub fn usage_by_space(&self, space: Space) -> u32 {
        self.state
            .versions
            .iter()
            .enumerate()
            .filter(|(_, v)| v.used)
            .map(|(index, v)| {
                if self.state.versions[..index].iter().any(|prior| {
                    prior.used
                        && prior.extent == v.extent
                        && prior.blocks == v.blocks
                        && self
                            .object_index(prior.object)
                            .ok()
                            .is_some_and(|i| self.state.objects[i].space == space as u8)
                }) {
                    return 0;
                }
                self.object_index(v.object)
                    .ok()
                    .filter(|i| self.state.objects[*i].space == space as u8)
                    .map(|_| v.blocks as u32)
                    .unwrap_or(0)
            })
            .sum()
    }
    // ------------------------=
    // FUNC: total_blocks
    // DESC: Implements the total blocks operation.
    // ------------------=
    pub fn total_blocks(&self) -> u32 {
        self.state.total_blocks
    }
    // ------------------------=
    // FUNC: object_exists
    // DESC: Implements the object exists operation.
    // ------------------=
    pub fn object_exists(&self, id: ObjectId) -> bool {
        if sdk_package::get(id).is_some() { return true; }
        self.object_index(id)
            .map(|slot| !self.state.objects[slot].tombstone)
            .unwrap_or(false)
    }
    // ------------------------=
    // FUNC: current_version
    // DESC: Implements the current version operation.
    // ------------------=
    pub fn current_version(&self, id: ObjectId) -> Result<u32, ObjectError> {
        if sdk_package::get(id).is_some() { return Ok(1); }
        Ok(self.state.objects[self.object_index(id)?].current_version)
    }
    // ------------------------=
    // FUNC: current_size
    // DESC: Implements the current size operation.
    // ------------------=
    pub fn current_size(&self, id: ObjectId) -> Result<u32, ObjectError> {
        if let Some(entry) = sdk_package::get(id) { return Ok(entry.data.map_or(0, |data| data.len() as u32)); }
        let version = self.current_version(id)?;
        self.state
            .versions
            .iter()
            .find(|v| v.used && v.object == id && v.number == version)
            .map(|v| v.size)
            .ok_or(ObjectError::InvalidVersion)
    }
    // ------------------------=
    // FUNC: namespace_entry
    // DESC: Implements the namespace entry operation.
    // ------------------=
    pub fn namespace_entry(&self, index: usize) -> Option<(&[u8], ObjectId)> {
        self.state
            .entries
            .iter()
            .filter(|e| e.used && e.path()!=b"/system")
            .map(|e| (e.path(), e.target))
            .chain(sdk_package::ENTRIES.iter().map(|entry| (entry.path, entry.id)))
            .nth(index)
    }

    // ------------------------=
    // FUNC: persistent_namespace_count
    // DESC: Reports disk-backed namespace usage independently of immutable package overlays.
    // ------------------=
    pub fn persistent_namespace_count(&self) -> usize {
        self.state.entries.iter().filter(|entry| entry.used).count()
    }
    // ------------------------=
    // FUNC: namespace_list_nth
    // DESC: Implements the namespace list nth operation.
    // ------------------=
    pub fn namespace_list_nth(&self, prefix: &[u8], index: usize) -> Option<NamespaceListResult> {
        (0..self.state.entries.iter().filter(|entry| entry.used).count() + sdk_package::ENTRIES.len())
            .filter_map(|i| self.namespace_entry(i))
            .filter(|(path, _)| path.len()>=prefix.len() && system_path_equal(&path[..prefix.len()],prefix))
            .nth(index)
            .map(|(path, id)| {
                let mut stored = [0; MAX_PATH];
                stored[..path.len()].copy_from_slice(path);
                if path.len()>=7 && path[..7].eq_ignore_ascii_case(b"/System") {
                    stored[..7].copy_from_slice(if prefix.len()>=7 {&prefix[..7]}else{b"/System"});
                }
                NamespaceListResult {
                path: stored,
                path_len: path.len() as u8,
                object: ObjectRef { id },
                }
            })
    }

    // ------------------------=
    // FUNC: begin
    // DESC: Implements the begin operation.
    // ------------------=
    fn begin(&mut self) -> Result<State, ObjectError> {
        if self.commit_uncertain {
            return Err(ObjectError::CommitUncertain);
        }
        if self.in_transaction {
            return Err(ObjectError::Busy);
        }
        self.in_transaction = true;
        self.protected_allocation = self.state.allocation;
        Ok(self.state)
    }
    // ------------------------=
    // FUNC: finish
    // DESC: Implements the finish operation.
    // ------------------=
    fn finish<T>(
        &mut self,
        before: State,
        result: Result<T, ObjectError>,
    ) -> Result<T, ObjectError> {
        match result {
            Ok(value) => match self.commit() {
                Ok(()) => {
                    self.in_transaction = false;
                    Ok(value)
                }
                Err(e) => {
                    self.state = before;
                    self.in_transaction = false;
                    Err(e)
                }
            },
            Err(e) => {
                self.state = before;
                self.in_transaction = false;
                Err(e)
            }
        }
    }

    // ------------------------=
    // FUNC: object_index
    // DESC: Implements the object index operation.
    // ------------------=
    fn object_index(&self, id: ObjectId) -> Result<usize, ObjectError> {
        let count = self.state.objects.iter().take_while(|x| x.used).count();
        self.state.objects[..count]
            .binary_search_by_key(&id, |x| x.id)
            .map_err(|_| ObjectError::NotFound)
    }
    // ------------------------=
    // FUNC: compact_objects
    // DESC: Implements the compact objects operation.
    // ------------------=
    fn compact_objects(&mut self) {
        let mut to = 0;
        for from in 0..MAX_OBJECTS {
            if self.state.objects[from].used {
                if from != to {
                    self.state.objects[to] = self.state.objects[from];
                    self.state.objects[from] = ObjectRecord::default();
                }
                to += 1;
            }
        }
    }
    // ------------------------=
    // FUNC: allocate
    // DESC: Implements the allocate operation.
    // ------------------=
    fn allocate(&mut self, _space: Space, count: u16) -> Result<u32, ObjectError> {
        let total = self.state.total_blocks as usize;
        let need = count as usize;
        if need == 0 || need > total {
            return Err(ObjectError::InsufficientCapacity);
        }
        for start in 0..=total - need {
            if (start..start + need).all(|i| {
                !bit(&self.state.allocation, i)
                    && (!self.in_transaction || !bit(&self.protected_allocation, i))
            }) {
                for i in start..start + need {
                    set_bit(&mut self.state.allocation, i, true);
                }
                return Ok(start as u32);
            }
        }
        Err(ObjectError::InsufficientCapacity)
    }
    // ------------------------=
    // FUNC: write_content
    // DESC: Writes or updates write content data.
    // ------------------=
    fn write_content(&mut self, extent: u32, blocks: u16, data: &[u8]) -> Result<(), ObjectError> {
        let base = self.store_lba + CONTENT + extent as u64 * ALLOCATION_BLOCK_SECTORS;
        for sector in 0..blocks as u64 * ALLOCATION_BLOCK_SECTORS {
            let mut bytes = [0u8; 512];
            let at = sector as usize * 512;
            if at < data.len() {
                let n = (data.len() - at).min(512);
                bytes[..n].copy_from_slice(&data[at..at + n]);
            }
            if !self.device.write_sector(base + sector, &bytes) {
                return Err(ObjectError::TransactionFailed);
            }
        }
        Ok(())
    }
    // ------------------------=
    // FUNC: read_content
    // DESC: Reads read content data.
    // ------------------=
    fn read_content(
        &mut self,
        extent: u32,
        blocks: u16,
        out: &mut [u8],
    ) -> Result<(), ObjectError> {
        let base = self.store_lba + CONTENT + extent as u64 * ALLOCATION_BLOCK_SECTORS;
        for sector in 0..blocks as u64 * ALLOCATION_BLOCK_SECTORS {
            let at = sector as usize * 512;
            if at >= out.len() {
                break;
            }
            let mut bytes = [0u8; 512];
            if !self.device.read_sector(base + sector, &mut bytes) {
                return Err(ObjectError::CorruptContent);
            }
            let n = (out.len() - at).min(512);
            out[at..at + n].copy_from_slice(&bytes[..n]);
        }
        Ok(())
    }

    // ------------------------=
    // FUNC: commit
    // DESC: Implements the commit operation.
    // ------------------=
    fn commit(&mut self) -> Result<(), ObjectError> {
        if self.commit_uncertain { return Err(ObjectError::CommitUncertain); }
        let available = self
            .device
            .block_count()
            .saturating_sub(self.store_lba + CONTENT)
            / ALLOCATION_BLOCK_SECTORS;
        self.state.total_blocks = self
            .state
            .total_blocks
            .max(available.min((ALLOCATION_BYTES * 8) as u64) as u32);
        reserve_allocator_metadata(&mut self.state)?;
        // The next root supersedes the last v10 root. The transaction's protected
        // allocation bitmap prevents reusing these sectors before that commit.
        if self.state.retired_table_extent != u32::MAX {
            let start=self.state.retired_table_extent as usize;
            for block in start..start+self.state.retired_table_blocks as usize {
                set_bit(&mut self.state.allocation,block,false);
            }
            self.state.retired_table_extent=u32::MAX;
            self.state.retired_table_blocks=0;
        }
        if self.state.table_blocks != TABLE_BLOCKS {
            let extent=self.allocate(Space::System,TABLE_BLOCKS)?;
            if self.state.table_extent!=u32::MAX {
                self.state.retired_table_extent=self.state.table_extent;
                self.state.retired_table_blocks=self.state.table_blocks;
            }
            self.state.table_extent=extent;
            self.state.table_blocks=TABLE_BLOCKS;
        }
        let generation = self.state.generation + 1;
        let bank = if self.mounted_root == 0 {
            BANK_B
        } else {
            BANK_A
        };
        self.state.generation = generation;
        write_bank(&mut self.device, self.store_lba, bank, &self.state)?;
        if !self.device.flush() {
            return Err(ObjectError::TransactionFailed);
        }
        let root = if self.mounted_root == 0 {
            ROOT_B
        } else {
            ROOT_A
        };
        if write_root(&mut self.device, self.store_lba, root, generation, bank).is_err() {
            self.commit_uncertain = true;
            return Err(ObjectError::CommitUncertain);
        }
        if !self.device.flush() {
            // The root may already be durable. Do not permit a retry to overwrite
            // either generation until a fresh mount has selected the disk state.
            self.commit_uncertain = true;
            return Err(ObjectError::CommitUncertain);
        }
        self.mounted_root ^= 1;
        Ok(())
    }
}

// ------------------------=
// FUNC: compute_bootstrap_state
// DESC: Creates the empty versioned compute-audit object without coupling Object Store formatting to the runtime module.
// ------------------=
fn compute_bootstrap_state() -> [u8; 4080] {
    let mut out = [0; 4080];
    out[..8].copy_from_slice(b"INFCMP01");
    out[8..10].copy_from_slice(&1u16.to_le_bytes());
    out[16..24].copy_from_slice(&1u64.to_le_bytes());
    let checksum_at = out.len() - 4;
    let checksum = out[..checksum_at]
        .iter()
        .fold(0x811c9dc5u32, |value, byte| {
            value.wrapping_mul(16777619) ^ *byte as u32
        });
    out[checksum_at..].copy_from_slice(&checksum.to_le_bytes());
    out
}

/// Typed machine boundary. Policy validation occurs before every object-store
/// operation; callers never parse console text or receive block addresses.
pub struct ObjectService<'a, D: BlockDevice, P: ObjectCapabilityPolicy> {
    store: &'a mut ObjectStore<D>,
    policy: &'a P,
}
impl<'a, D: BlockDevice, P: ObjectCapabilityPolicy> ObjectService<'a, D, P> {
    // ------------------------=
    // FUNC: create_download
    // DESC: Requires creation, namespace and relationship authority before the atomic native download transaction.
    // ------------------=
    pub fn create_download(
        &mut self,
        request: DownloadCreateRequest<'_>,
    ) -> Result<ObjectRef, ObjectError> {
        self.allow(ObjectOperation::Create, None)?;
        self.allow(ObjectOperation::NamespaceAttach, None)?;
        self.allow(ObjectOperation::RelationshipAttach, None)?;
        self.store
            .create_download(
                request.name,
                request.content,
                request.path,
                request.media_type,
                request.owner,
            )
            .map(|id| ObjectRef { id })
    }
    // ------------------------=
    // FUNC: new
    // DESC: Creates and initializes a new instance.
    // ------------------=
    pub fn new(store: &'a mut ObjectStore<D>, policy: &'a P) -> Self {
        Self { store, policy }
    }
    // ------------------------=
    // FUNC: allow
    // DESC: Implements the allow operation.
    // ------------------=
    fn allow(
        &self,
        operation: ObjectOperation,
        object: Option<ObjectRef>,
    ) -> Result<(), ObjectError> {
        if let Some(reference) = object {
            if sdk_package::get(reference.id).is_some() {
                return if matches!(operation, ObjectOperation::Read | ObjectOperation::Query | ObjectOperation::History)
                    && self.policy.authorize(operation, object) { Ok(()) }
                    else { Err(ObjectError::Unauthorized) };
            }
            let record = &self.store.state.objects[self.store.object_index(reference.id)?];
            self.store.allow_public_identity_access(reference.id)?;
            if record.space == Space::System as u8
                && (record.kind == ObjectType::Metadata as u8
                    || record.name_len > 0 && record.name[0] == b'@')
            {
                return Err(ObjectError::Unauthorized);
            }
        }
        if self.policy.authorize(operation, object) {
            Ok(())
        } else {
            Err(ObjectError::Unauthorized)
        }
    }
    // ------------------------=
    // FUNC: create
    // DESC: Implements the create operation.
    // ------------------=
    pub fn create(&mut self, r: ObjectCreateRequest<'_>) -> Result<ObjectRef, ObjectError> {
        if r.space == Space::System
            && (r.kind == ObjectType::Metadata || r.name.first() == Some(&b'@'))
        {
            return Err(ObjectError::Unauthorized);
        }
        self.allow(ObjectOperation::Create, None)?;
        self.store
            .create(r.name, r.kind, r.space, r.content)
            .map(|id| ObjectRef { id })
    }
    // ------------------------=
    // FUNC: read
    // DESC: Implements the read operation.
    // ------------------=
    pub fn read(
        &mut self,
        r: ObjectReadRequest,
        out: &mut [u8],
    ) -> Result<ObjectReadResult, ObjectError> {
        self.allow(ObjectOperation::Read, Some(r.object))?;
        if let Some(entry) = sdk_package::get(r.object.id) {
            if r.version.is_some_and(|v| v != 1) { return Err(ObjectError::InvalidVersion); }
            let data = entry.data.ok_or(ObjectError::UnsupportedFormat)?;
            let start = r.offset as usize;
            if start > data.len() { return Err(ObjectError::InvalidObject); }
            let count = if r.length == 0 { data.len() - start }
                else { (r.length as usize).min(data.len() - start) };
            if count > out.len() { return Err(ObjectError::InsufficientCapacity); }
            out[..count].copy_from_slice(&data[start..start + count]);
            return Ok(ObjectReadResult { object: r.object, version: 1,
                logical_size: data.len() as u32, content_crc: entry.crc });
        }
        let mut full = [0u8; MAX_CONTENT];
        let size = self.store.read(r.object.id, r.version, &mut full)?;
        let start = r.offset as usize;
        if start > size {
            return Err(ObjectError::InvalidObject);
        }
        let requested = if r.length == 0 {
            size - start
        } else {
            r.length as usize
        };
        let count = requested.min(size - start);
        if count > out.len() {
            return Err(ObjectError::InsufficientCapacity);
        }
        out[..count].copy_from_slice(&full[start..start + count]);
        Ok(ObjectReadResult {
            object: r.object,
            version: r
                .version
                .unwrap_or(self.store.current_version(r.object.id)?),
            logical_size: size as u32,
            content_crc: crc32(&full[..size]),
        })
    }
    // ------------------------=
    // FUNC: update
    // DESC: Implements the update operation.
    // ------------------=
    pub fn update(&mut self, r: ObjectUpdateRequest<'_>) -> Result<u32, ObjectError> {
        self.allow(ObjectOperation::Update, Some(r.object))?;
        self.store.write(r.object.id, r.content)
    }
    // ------------------------=
    // FUNC: query
    // DESC: Implements the query operation.
    // ------------------=
    pub fn query(
        &self,
        r: ObjectQueryRequest,
        index: usize,
    ) -> Result<Option<ObjectQueryResult>, ObjectError> {
        self.allow(ObjectOperation::Query, None)?;
        Ok(self.store.query_nth(r, index))
    }
    // ------------------------=
    // FUNC: delete
    // DESC: Implements the delete operation.
    // ------------------=
    pub fn delete(&mut self, r: ObjectDeleteRequest) -> Result<(), ObjectError> {
        self.allow(ObjectOperation::Delete, Some(r.object))?;
        self.store.remove(r.object.id)
    }
    // ------------------------=
    // FUNC: history
    // DESC: Implements the history operation.
    // ------------------=
    pub fn history(&self, r: ObjectHistoryRequest) -> Result<ObjectHistoryResult, ObjectError> {
        self.allow(ObjectOperation::History, Some(r.object))?;
        Ok(ObjectHistoryResult {
            object: r.object,
            versions: self.store.history_count(r.object.id) as u32,
            current_version: self.store.current_version(r.object.id)?,
        })
    }
    // ------------------------=
    // FUNC: resolve
    // DESC: Implements the resolve operation.
    // ------------------=
    pub fn resolve(&self, r: NamespaceResolveRequest<'_>) -> Result<ObjectRef, ObjectError> {
        self.allow(ObjectOperation::NamespaceResolve, None)?;
        self.store.resolve(r.path).map(|id| ObjectRef { id })
    }
    // ------------------------=
    // FUNC: list
    // DESC: Implements the list operation.
    // ------------------=
    pub fn list(
        &self,
        r: NamespaceListRequest<'_>,
    ) -> Result<Option<NamespaceListResult>, ObjectError> {
        self.allow(ObjectOperation::NamespaceList, None)?;
        Ok(self.store.namespace_list_nth(r.prefix, r.index))
    }
    // ------------------------=
    // FUNC: attach
    // DESC: Implements the attach operation.
    // ------------------=
    pub fn attach(&mut self, r: NamespaceAttachRequest<'_>) -> Result<(), ObjectError> {
        if r.path == b"/system/storage" || r.path.starts_with(b"/system/storage/") {
            return Err(ObjectError::Unauthorized);
        }
        self.allow(ObjectOperation::NamespaceAttach, Some(r.object))?;
        self.store.attach(r.path, r.object.id)
    }
    // ------------------------=
    // FUNC: detach
    // DESC: Implements the detach operation.
    // ------------------=
    pub fn detach(&mut self, r: NamespaceDetachRequest<'_>) -> Result<(), ObjectError> {
        if r.path == b"/system/storage" || r.path.starts_with(b"/system/storage/") {
            return Err(ObjectError::Unauthorized);
        }
        self.allow(
            ObjectOperation::NamespaceDetach,
            Some(ObjectRef {
                id: self.store.resolve(r.path)?,
            }),
        )?;
        self.store.detach(r.path)
    }
    // ------------------------=
    // FUNC: move_entry
    // DESC: Implements the move entry operation.
    // ------------------=
    pub fn move_entry(&mut self, r: NamespaceMoveRequest<'_>) -> Result<(), ObjectError> {
        if [r.from, r.to]
            .iter()
            .any(|p| *p == b"/system/storage" || p.starts_with(b"/system/storage/"))
        {
            return Err(ObjectError::Unauthorized);
        }
        self.allow(
            ObjectOperation::NamespaceMove,
            Some(ObjectRef {
                id: self.store.resolve(r.from)?,
            }),
        )?;
        self.store.move_entry(r.from, r.to)
    }
    // ------------------------=
    // FUNC: relationship_attach
    // DESC: Implements the relationship attach operation.
    // ------------------=
    pub fn relationship_attach(&mut self, r: RelationshipAttachRequest) -> Result<(), ObjectError> {
        self.allow(ObjectOperation::RelationshipAttach, Some(r.source))?;
        self.allow(ObjectOperation::RelationshipAttach, Some(r.target))?;
        self.store.relationship_attach(r)
    }
    // ------------------------=
    // FUNC: relationship_detach
    // DESC: Implements the relationship detach operation.
    // ------------------=
    pub fn relationship_detach(&mut self, r: RelationshipDetachRequest) -> Result<(), ObjectError> {
        self.allow(ObjectOperation::RelationshipDetach, Some(r.source))?;
        self.allow(ObjectOperation::RelationshipDetach, Some(r.target))?;
        self.store.relationship_detach(r)
    }
    // ------------------------=
    // FUNC: relationship
    // DESC: Implements the relationship operation.
    // ------------------=
    pub fn relationship(
        &self,
        source: ObjectRef,
        index: usize,
    ) -> Result<Option<RelationshipResult>, ObjectError> {
        self.allow(ObjectOperation::RelationshipQuery, Some(source))?;
        Ok(self.store.relationship_nth(source.id, index))
    }
    // ------------------------=
    // FUNC: collect
    // DESC: Implements the collect operation.
    // ------------------=
    pub fn collect(&mut self) -> Result<u32, ObjectError> {
        self.allow(ObjectOperation::Collect, None)?;
        self.store.collect()
    }
}

impl NamespaceRecord {
    // ------------------------=
    // FUNC: path
    // DESC: Implements the path operation.
    // ------------------=
    fn path(&self) -> &[u8] {
        &self.path[..self.path_len as usize]
    }
}

// ------------------------=
// FUNC: system_path_equal
// DESC: Unifies the legacy internal and public System mount spelling without changing child-name case semantics.
// ------------------=
fn system_path_equal(a:&[u8],b:&[u8])->bool {
    a==b || (a.len()>=7 && b.len()>=7 && a[..7].eq_ignore_ascii_case(b"/System")
        && b[..7].eq_ignore_ascii_case(b"/System") && a[7..]==b[7..])
}

// ------------------------=
// FUNC: validate_path
// DESC: Implements the validate path operation.
// ------------------=
fn validate_path(path: &[u8]) -> Result<(), ObjectError> {
    if path.is_empty()
        || path.len() > MAX_PATH
        || path[0] != b'/'
        || core::str::from_utf8(path).is_err()
        || path.windows(2).any(|x| x == b"//")
        || path.ends_with(b"/") && path != b"/"
        || path
            .split(|c| *c == b'/')
            .any(|x| x == b".." || x == b"." || x.len() > MAX_COMPONENT)
    {
        Err(ObjectError::InvalidPath)
    } else {
        Ok(())
    }
}

// ------------------------=
// FUNC: default_content_type
// DESC: Implements the default content type operation.
// ------------------=
fn default_content_type(kind: ObjectType) -> ContentType {
    match kind {
        ObjectType::Blob => ContentType::Binary,
        ObjectType::Text => ContentType::Utf8Text,
        ObjectType::NamespaceNode => ContentType::Namespace,
        ObjectType::SystemComponent => ContentType::System,
        ObjectType::ApplicationData => ContentType::Application,
        ObjectType::Metadata
        | ObjectType::Collection
        | ObjectType::Project
        | ObjectType::IdentityData
        | ObjectType::DeviceData => ContentType::Metadata,
        ObjectType::Model => ContentType::System,
    }
}
// ------------------------=
// FUNC: type_from_u8
// DESC: Implements the type from u8 operation.
// ------------------=
fn type_from_u8(value: u8) -> Result<ObjectType, ObjectError> {
    match value {
        1 => Ok(ObjectType::Blob),
        2 => Ok(ObjectType::Text),
        3 => Ok(ObjectType::NamespaceNode),
        4 => Ok(ObjectType::SystemComponent),
        5 => Ok(ObjectType::ApplicationData),
        6 => Ok(ObjectType::Metadata),
        7 => Ok(ObjectType::Collection),
        8 => Ok(ObjectType::Project),
        9 => Ok(ObjectType::Model),
        10 => Ok(ObjectType::IdentityData),
        11 => Ok(ObjectType::DeviceData),
        _ => Err(ObjectError::CorruptMetadata),
    }
}
// ------------------------=
// FUNC: space_from_u8
// DESC: Implements the space from u8 operation.
// ------------------=
fn space_from_u8(value: u8) -> Result<Space, ObjectError> {
    match value {
        1 => Ok(Space::System),
        2 => Ok(Space::Personal),
        3 => Ok(Space::Applications),
        4 => Ok(Space::Recovery),
        _ => Err(ObjectError::CorruptMetadata),
    }
}
// ------------------------=
// FUNC: content_type_from_u16
// DESC: Implements the content type from u16 operation.
// ------------------=
fn content_type_from_u16(value: u16) -> Result<ContentType, ObjectError> {
    match value {
        1 => Ok(ContentType::Binary),
        2 => Ok(ContentType::Utf8Text),
        3 => Ok(ContentType::Namespace),
        4 => Ok(ContentType::System),
        5 => Ok(ContentType::Application),
        6 => Ok(ContentType::Metadata),
        _ => Err(ObjectError::CorruptMetadata),
    }
}
// ------------------------=
// FUNC: relationship_from_u16
// DESC: Implements the relationship from u16 operation.
// ------------------=
fn relationship_from_u16(value: u16) -> Result<RelationshipType, ObjectError> {
    match value {
        1 => Ok(RelationshipType::MemberOf),
        2 => Ok(RelationshipType::DerivedFrom),
        3 => Ok(RelationshipType::References),
        4 => Ok(RelationshipType::GeneratedBy),
        5 => Ok(RelationshipType::BelongsToProject),
        6 => Ok(RelationshipType::ContainedBy),
        7 => Ok(RelationshipType::RelatedTo),
        8 => Ok(RelationshipType::VersionOf),
        9 => Ok(RelationshipType::OwnedBy),
        10 => Ok(RelationshipType::SharedWith),
        11 => Ok(RelationshipType::Favorite),
        12 => Ok(RelationshipType::Pinned),
        _ => Err(ObjectError::CorruptMetadata),
    }
}

// ------------------------=
// FUNC: bit
// DESC: Implements the bit operation.
// ------------------=
fn bit(map: &[u8; ALLOCATION_BYTES], index: usize) -> bool {
    map[index / 8] & (1 << (index % 8)) != 0
}

// ------------------------=
// FUNC: reserve_allocator_metadata
// DESC: Prevents scalable allocation-map sectors from ever being issued as object content while preserving every v5 extent coordinate.
// ------------------=
fn reserve_allocator_metadata(state: &mut State) -> Result<(), ObjectError> {
    let first = ((ALLOCATION_EXTENSION_A - CONTENT) / ALLOCATION_BLOCK_SECTORS) as usize;
    let extension_sectors = 2 * (ALLOCATION_SECTORS - INLINE_ALLOCATION_SECTORS);
    let blocks = (extension_sectors + ALLOCATION_BLOCK_SECTORS as usize - 1)
        / ALLOCATION_BLOCK_SECTORS as usize;
    if first
        .checked_add(blocks)
        .is_none_or(|end| end > state.total_blocks as usize)
    {
        state.total_blocks = state.total_blocks.min(LEGACY_ALLOCATION_BLOCKS as u32);
        return Ok(());
    }
    for block in first..first + blocks {
        set_bit(&mut state.allocation, block, true);
    }
    Ok(())
}

// ------------------------=
// FUNC: supported_format
// DESC: Keeps v4 and v5 metadata readable while all new commits use the scalable v6 allocator.
// ------------------=
const fn supported_format(version: u32) -> bool {
    matches!(version, 4 | 5 | 6 | 7 | 8 | 9 | 10 | FORMAT_VERSION)
}
// ------------------------=
// FUNC: set_bit
// DESC: Writes or updates set bit data.
// ------------------=
fn set_bit(map: &mut [u8; ALLOCATION_BYTES], index: usize, value: bool) {
    if value {
        map[index / 8] |= 1 << (index % 8)
    } else {
        map[index / 8] &= !(1 << (index % 8))
    }
}

// ------------------------=
// FUNC: write_root
// DESC: Writes or updates write root data.
// ------------------=
fn write_root<D: BlockDevice>(
    d: &mut D,
    c: u64,
    slot: u64,
    g: u64,
    bank: u64,
) -> Result<(), ObjectError> {
    let mut s = [0u8; 512];
    s[..8].copy_from_slice(b"INFOROOT");
    put32(&mut s, 8, FORMAT_VERSION);
    put64(&mut s, 16, g);
    put64(&mut s, 24, bank);
    finish_sector(&mut s);
    if d.write_sector(c + slot, &s) {
        Ok(())
    } else {
        Err(ObjectError::TransactionFailed)
    }
}
// ------------------------=
// FUNC: read_root
// DESC: Reads read root data.
// ------------------=
fn read_root<D: BlockDevice>(
    d: &mut D,
    c: u64,
    slot: u64,
) -> Result<Option<(u64, u64)>, ObjectError> {
    let mut s = [0u8; 512];
    if !d.read_sector(c + slot, &mut s) || &s[..8] != b"INFOROOT" || !valid_sector(&s) {
        return Ok(None);
    }
    if !supported_format(get32(&s, 8)) {
        return Err(ObjectError::UnsupportedFormat);
    }
    let bank = get64(&s, 24);
    if bank != BANK_A && bank != BANK_B {
        return Ok(None);
    }
    Ok(Some((get64(&s, 16), bank)))
}

// ------------------------=
// FUNC: version_sector
// DESC: Maps each bounded version sector to its bank-owned metadata area without overlapping either bank or content.
// ------------------=
fn version_sector(bank: u64, sector: usize) -> u64 {
    if sector < 4 {
        bank + 11 + sector as u64
    } else {
        72 + if bank == BANK_A { 0 } else { 4 } + (sector - 4) as u64
    }
}

// ------------------------=
// FUNC: namespace_capacity
// DESC: Provides equal namespace capacity on compact and full-size object stores.
// ------------------=
fn namespace_capacity(_state: &State) -> usize { MAX_ENTRIES }

// ------------------------=
// FUNC: namespace_sector
// DESC: Keeps the original namespace offsets and places bank-owned extensions in unused pre-bank metadata sectors.
// ------------------=
fn namespace_sector(bank: u64, sector: usize) -> u64 {
    if sector < 8 {
        bank + 15 + sector as u64
    } else if sector < 11 {
        2 + if bank == BANK_A { 0 } else { 3 } + (sector - 8) as u64
    } else {
        // Four sectors already reserved by the allocation-map block rounding.
        ALLOCATION_EXTENSION_B + (ALLOCATION_SECTORS - INLINE_ALLOCATION_SECTORS) as u64
            + if bank == BANK_A { 0 } else { 2 } + (sector - 11) as u64
    }
}

// ------------------------=
// FUNC: write_bank
// DESC: Writes or updates write bank data.
// ------------------=
fn write_bank<D: BlockDevice>(
    d: &mut D,
    c: u64,
    bank: u64,
    state: &State,
) -> Result<(), ObjectError> {
    let base = c + bank;
    let mut h = [0u8; 512];
    h[..8].copy_from_slice(b"INFOSTAT");
    put32(&mut h, 8, FORMAT_VERSION);
    put64(&mut h, 16, state.generation);
    put64(&mut h, 24, state.next_identity);
    put32(&mut h, 32, state.total_blocks);
    let allocation_bytes = if state.total_blocks as usize > LEGACY_ALLOCATION_BLOCKS {
        ALLOCATION_BYTES
    } else {
        LEGACY_ALLOCATION_BYTES
    };
    put32(&mut h, 36, allocation_bytes as u32);
    put32(&mut h, 40, state.table_extent);
    put32(&mut h, 44, state.table_blocks as u32);
    put32(&mut h, 48, state.retired_table_extent);
    put32(&mut h, 52, state.retired_table_blocks as u32);
    put32(&mut h, 56, MAX_OBJECTS as u32);
    put32(&mut h, 60, MAX_VERSIONS as u32);
    put32(&mut h, 64, MAX_ENTRIES as u32);
    let tables = c + CONTENT + state.table_extent as u64 * ALLOCATION_BLOCK_SECTORS
        + if bank == BANK_A { 0 } else { TABLE_BANK_SECTORS };
    finish_sector(&mut h);
    write(d, base, &h)?;
    let allocation_sectors =
        (allocation_bytes + ALLOCATION_SECTOR_BYTES - 1) / ALLOCATION_SECTOR_BYTES;
    for sector in 0..allocation_sectors {
        let mut s = [0u8; 512];
        s[..8].copy_from_slice(b"INFOALC2");
        put32(&mut s, 8, FORMAT_VERSION);
        let start = sector * ALLOCATION_SECTOR_BYTES;
        let end = (start + ALLOCATION_SECTOR_BYTES).min(allocation_bytes);
        s[16..16 + end - start].copy_from_slice(&state.allocation[start..end]);
        finish_sector(&mut s);
        let location = if sector < INLINE_ALLOCATION_SECTORS {
            base + 1 + sector as u64
        } else if bank == BANK_A {
            c + ALLOCATION_EXTENSION_A + (sector - INLINE_ALLOCATION_SECTORS) as u64
        } else {
            c + ALLOCATION_EXTENSION_B + (sector - INLINE_ALLOCATION_SECTORS) as u64
        };
        write(d, location, &s)?;
    }
    for sector in 0..OBJECT_TABLE_SECTORS {
        let mut s = [0u8; 512];
        s[..8].copy_from_slice(b"INFOOBJ2");
        put32(&mut s, 8, FORMAT_VERSION);
        for n in 0..OBJECTS_PER_SECTOR {
            encode_object(
                &state.objects[sector * OBJECTS_PER_SECTOR + n],
                &mut s,
                16 + n * 120,
            );
        }
        finish_sector(&mut s);
        write(d, tables + sector as u64, &s)?;
    }
    for sector in 0..MAX_VERSIONS / 8 {
        let mut s = [0u8; 512];
        s[..8].copy_from_slice(b"INFOVER2");
        put32(&mut s, 8, FORMAT_VERSION);
        for n in 0..8 {
            encode_version(&state.versions[sector * 8 + n], &mut s, 16 + n * 60);
        }
        finish_sector(&mut s);
        write(d, tables + OBJECT_TABLE_SECTORS as u64 + sector as u64, &s)?;
    }
    for sector in 0..MAX_ENTRIES/4 {
        let mut s = [0u8; 512];
        s[..8].copy_from_slice(b"INFONSP2");
        put32(&mut s, 8, FORMAT_VERSION);
        for n in 0..4 {
            encode_entry(&state.entries[sector * 4 + n], &mut s, 16 + n * 120);
        }
        finish_sector(&mut s);
        write(d, tables + (OBJECT_TABLE_SECTORS + VERSION_TABLE_SECTORS) as u64 + sector as u64, &s)?;
    }
    for sector in 0..2 {
        let mut s = [0u8; 512];
        s[..8].copy_from_slice(b"INFOREL2");
        put32(&mut s, 8, FORMAT_VERSION);
        for n in 0..8 {
            encode_relationship(&state.relationships[sector * 8 + n], &mut s, 16 + n * 60);
        }
        finish_sector(&mut s);
        write(d, base + 23 + sector as u64, &s)?;
    }
    Ok(())
}

// ------------------------=
// FUNC: read_bank
// DESC: Reads read bank data.
// ------------------=
fn read_bank<D: BlockDevice>(d: &mut D, c: u64, bank: u64, g: u64) -> Result<State, ObjectError> {
    let base = c + bank;
    let h = read(d, base)?;
    if &h[..8] != b"INFOSTAT"
        || !supported_format(get32(&h, 8))
        || get64(&h, 16) != g
        || !valid_sector(&h)
    {
        return Err(ObjectError::CorruptMetadata);
    }
    let format = get32(&h, 8);
    let allocation_bytes = get32(&h, 36) as usize;
    let total = get32(&h, 32);
    if !matches!(allocation_bytes, LEGACY_ALLOCATION_BYTES | ALLOCATION_BYTES)
        || total as usize > allocation_bytes * 8
    {
        return Err(ObjectError::CorruptMetadata);
    }
    let mut state = State::empty(total);
    state.generation = g;
    state.next_identity = get64(&h, 24);
    let (object_sectors,version_sectors,namespace_sectors,table_stride)=if format==11 {
        if get32(&h,44)!=TABLE_BLOCKS as u32 || get32(&h,56)!=MAX_OBJECTS as u32
            || get32(&h,60)!=MAX_VERSIONS as u32 || get32(&h,64)!=MAX_ENTRIES as u32 {
            return Err(ObjectError::CorruptMetadata);
        }
        state.retired_table_extent=get32(&h,48);
        state.retired_table_blocks=u16::try_from(get32(&h,52)).map_err(|_|ObjectError::CorruptMetadata)?;
        (OBJECT_TABLE_SECTORS,VERSION_TABLE_SECTORS,NAMESPACE_TABLE_SECTORS,TABLE_BANK_SECTORS)
    }else if format==10 {(32,16,32,V10_TABLE_BANK_SECTORS)}else {
        (13,if format==4{4}else{8},if format>=8&&allocation_bytes!=LEGACY_ALLOCATION_BYTES{13}else if format>=7{11}else{8},0)
    };
    let tables = if format >= 10 {
        state.table_extent = get32(&h, 40);
        state.table_blocks=if format==10{V10_TABLE_BLOCKS}else{TABLE_BLOCKS};
        if state.table_extent as u64 + state.table_blocks as u64 > total as u64 {
            return Err(ObjectError::CorruptMetadata);
        }
        c + CONTENT + state.table_extent as u64 * ALLOCATION_BLOCK_SECTORS
            + if bank == BANK_A { 0 } else { table_stride }
    } else { 0 };
    let allocation_sectors =
        (allocation_bytes + ALLOCATION_SECTOR_BYTES - 1) / ALLOCATION_SECTOR_BYTES;
    for sector in 0..allocation_sectors {
        let location = if sector < INLINE_ALLOCATION_SECTORS {
            base + 1 + sector as u64
        } else if bank == BANK_A {
            c + ALLOCATION_EXTENSION_A + (sector - INLINE_ALLOCATION_SECTORS) as u64
        } else {
            c + ALLOCATION_EXTENSION_B + (sector - INLINE_ALLOCATION_SECTORS) as u64
        };
        let s = read(d, location)?;
        check(&s, b"INFOALC2")?;
        let start = sector * ALLOCATION_SECTOR_BYTES;
        let end = (start + ALLOCATION_SECTOR_BYTES).min(allocation_bytes);
        state.allocation[start..end].copy_from_slice(&s[16..16 + end - start]);
    }
    for sector in 0..object_sectors {
        let offset = if sector < 6 {
            5 + sector as u64
        } else {
            25 + (sector - 6) as u64
        };
        let s = read(d, if format >= 10 { tables + sector as u64 } else { base + offset })?;
        check(&s, b"INFOOBJ2")?;
        for n in 0..OBJECTS_PER_SECTOR {
            state.objects[sector * OBJECTS_PER_SECTOR + n] = decode_object(&s, 16 + n * 120)?;
        }
    }
    for sector in 0..version_sectors {
        let s = read(d, if format >= 10 { tables + object_sectors as u64 + sector as u64 } else { c + version_sector(bank, sector) })?;
        check(&s, b"INFOVER2")?;
        for n in 0..8 {
            state.versions[sector * 8 + n] = decode_version(&s, 16 + n * 60)?;
        }
    }
    if format == 9 && allocation_bytes == LEGACY_ALLOCATION_BYTES {
        for i in 0..4 { state.entries[44+i] = decode_entry(&h,40+i*116)?; }
    }
    for sector in 0..namespace_sectors {
        let s = read(d, if format >= 10 { tables + (object_sectors+version_sectors) as u64 + sector as u64 } else { c + namespace_sector(bank, sector) })?;
        check(&s, b"INFONSP2")?;
        for n in 0..4 {
            state.entries[sector * 4 + n] = decode_entry(&s, 16 + n * 120)?;
        }
    }
    for sector in 0..2 {
        let s = read(d, base + 23 + sector as u64)?;
        check(&s, b"INFOREL2")?;
        for n in 0..8 {
            state.relationships[sector * 8 + n] = decode_relationship(&s, 16 + n * 60)?;
        }
    }
    validate_state(&state)?;
    Ok(state)
}

// ------------------------=
// FUNC: encode_object
// DESC: Implements the encode object operation.
// ------------------=
fn encode_object(x: &ObjectRecord, s: &mut [u8], o: usize) {
    s[o] = x.used as u8;
    s[o + 1] = x.tombstone as u8;
    s[o + 2] = x.kind;
    s[o + 3] = x.space;
    s[o + 4..o + 20].copy_from_slice(&x.id.0);
    put32(s, o + 20, x.current_version);
    put64(s, o + 24, x.created);
    put64(s, o + 32, x.modified);
    s[o + 40] = x.name_len;
    s[o + 41..o + 88].copy_from_slice(&x.name);
    s[o + 88..o + 104].copy_from_slice(&x.owner.0);
    put32(s, o + 104, x.flags);
    put16(s, o + 108, x.content_type);
    s[o + 110] = x.tags_len;
    s[o + 111..o + 119].copy_from_slice(&x.tags)
}
// ------------------------=
// FUNC: decode_object
// DESC: Implements the decode object operation.
// ------------------=
fn decode_object(s: &[u8], o: usize) -> Result<ObjectRecord, ObjectError> {
    let len = s[o + 40] as usize;
    if len > 47 {
        return Err(ObjectError::CorruptMetadata);
    };
    let tags_len = s[o + 110] as usize;
    if tags_len > 8 {
        return Err(ObjectError::CorruptMetadata);
    }
    let mut id = [0; 16];
    id.copy_from_slice(&s[o + 4..o + 20]);
    let mut name = [0; 47];
    name.copy_from_slice(&s[o + 41..o + 88]);
    let mut owner = [0; 16];
    owner.copy_from_slice(&s[o + 88..o + 104]);
    let mut tags = [0; 8];
    tags.copy_from_slice(&s[o + 111..o + 119]);
    if core::str::from_utf8(&name[..len]).is_err() {
        return Err(ObjectError::CorruptMetadata);
    }
    Ok(ObjectRecord {
        used: s[o] != 0,
        tombstone: s[o + 1] != 0,
        id: ObjectId(id),
        kind: s[o + 2],
        space: s[o + 3],
        current_version: get32(s, o + 20),
        created: get64(s, o + 24),
        modified: get64(s, o + 32),
        name_len: len as u8,
        name,
        owner: ObjectId(owner),
        flags: get32(s, o + 104),
        content_type: get16(s, o + 108),
        tags_len: tags_len as u8,
        tags,
    })
}
// ------------------------=
// FUNC: encode_version
// DESC: Implements the encode version operation.
// ------------------=
fn encode_version(x: &VersionRecord, s: &mut [u8], o: usize) {
    s[o] = x.used as u8;
    s[o + 1] = x.storage_role;
    s[o + 4..o + 20].copy_from_slice(&x.object.0);
    put32(s, o + 20, x.number);
    put32(s, o + 24, x.extent);
    put16(s, o + 28, x.blocks);
    put32(s, o + 32, x.size);
    put32(s, o + 36, x.content_crc);
    put32(s, o + 40, x.parent);
    put64(s, o + 44, x.generation)
}
// ------------------------=
// FUNC: decode_version
// DESC: Implements the decode version operation.
// ------------------=
fn decode_version(s: &[u8], o: usize) -> Result<VersionRecord, ObjectError> {
    let mut id = [0; 16];
    id.copy_from_slice(&s[o + 4..o + 20]);
    let blocks = get16(s, o + 28);
    let role = s[o + 1];
    let limit = if role == 0 {
        // Decoding must accept the largest service-owned ordinary extent.
        // Public create/write operations retain their separate smaller bounds.
        python_packages::MAX_PACKAGE_STATE
    } else if role == 3 {
        MAX_CONTENT
    } else if matches!(role, 4 | 5) {
        extents::MAX_SYSTEM_CONTENT
    } else {
        extents::MAX_STAGED_CONTENT
    };
    if role > 5 || blocks as usize > (limit / 4096) || get32(s, o + 32) as usize > limit {
        return Err(ObjectError::CorruptMetadata);
    }
    Ok(VersionRecord {
        used: s[o] != 0,
        storage_role: role,
        object: ObjectId(id),
        number: get32(s, o + 20),
        extent: get32(s, o + 24),
        blocks,
        size: get32(s, o + 32),
        content_crc: get32(s, o + 36),
        parent: get32(s, o + 40),
        generation: get64(s, o + 44),
    })
}
// ------------------------=
// FUNC: encode_entry
// DESC: Implements the encode entry operation.
// ------------------=
fn encode_entry(x: &NamespaceRecord, s: &mut [u8], o: usize) {
    s[o] = x.used as u8;
    s[o + 1] = x.path_len;
    s[o + 4..o + 20].copy_from_slice(&x.target.0);
    s[o + 20..o + 115].copy_from_slice(&x.path)
}
// ------------------------=
// FUNC: decode_entry
// DESC: Implements the decode entry operation.
// ------------------=
fn decode_entry(s: &[u8], o: usize) -> Result<NamespaceRecord, ObjectError> {
    let len = s[o + 1] as usize;
    if len > MAX_PATH {
        return Err(ObjectError::CorruptMetadata);
    };
    let mut id = [0; 16];
    id.copy_from_slice(&s[o + 4..o + 20]);
    let mut path = [0; MAX_PATH];
    path.copy_from_slice(&s[o + 20..o + 115]);
    if s[o] != 0 {
        validate_path(&path[..len]).map_err(|_| ObjectError::CorruptMetadata)?;
    }
    Ok(NamespaceRecord {
        used: s[o] != 0,
        target: ObjectId(id),
        path_len: len as u8,
        path,
    })
}

// ------------------------=
// FUNC: encode_relationship
// DESC: Implements the encode relationship operation.
// ------------------=
fn encode_relationship(x: &RelationshipRecord, s: &mut [u8], o: usize) {
    s[o] = x.used as u8;
    put16(s, o + 2, x.kind);
    s[o + 4..o + 20].copy_from_slice(&x.source.0);
    s[o + 20..o + 36].copy_from_slice(&x.target.0);
    put32(s, o + 36, x.flags);
    put64(s, o + 40, x.created)
}
// ------------------------=
// FUNC: decode_relationship
// DESC: Implements the decode relationship operation.
// ------------------=
fn decode_relationship(s: &[u8], o: usize) -> Result<RelationshipRecord, ObjectError> {
    let mut source = [0; 16];
    source.copy_from_slice(&s[o + 4..o + 20]);
    let mut target = [0; 16];
    target.copy_from_slice(&s[o + 20..o + 36]);
    let record = RelationshipRecord {
        used: s[o] != 0,
        kind: get16(s, o + 2),
        source: ObjectId(source),
        target: ObjectId(target),
        flags: get32(s, o + 36),
        created: get64(s, o + 40),
    };
    if record.used {
        relationship_from_u16(record.kind)?;
    }
    Ok(record)
}

// ------------------------=
// FUNC: validate_state
// DESC: Implements the validate state operation.
// ------------------=
fn validate_state(state: &State) -> Result<(), ObjectError> {
    if (state.table_extent==u32::MAX)!=(state.table_blocks==0)
        || (state.retired_table_extent==u32::MAX)!=(state.retired_table_blocks==0)
        || state.table_blocks!=0&&!matches!(state.table_blocks,V10_TABLE_BLOCKS|TABLE_BLOCKS)
        || state.retired_table_blocks!=0&&(state.retired_table_blocks!=V10_TABLE_BLOCKS||state.table_blocks!=TABLE_BLOCKS)
    {return Err(ObjectError::CorruptMetadata);}
    for (extent,blocks) in [(state.table_extent,state.table_blocks),(state.retired_table_extent,state.retired_table_blocks)] {
        if extent==u32::MAX{continue;}
        let start=extent as usize;
        let end=start.checked_add(blocks as usize).ok_or(ObjectError::CorruptMetadata)?;
        if end>state.total_blocks as usize || (start..end).any(|b|!bit(&state.allocation,b))
            || state.versions.iter().any(|v|v.used&&(v.extent as usize)<end&&start<v.extent as usize+v.blocks as usize)
        {return Err(ObjectError::CorruptMetadata);}
    }
    if state.retired_table_extent!=u32::MAX && state.table_extent < state.retired_table_extent+u32::from(state.retired_table_blocks)
        && state.retired_table_extent < state.table_extent+u32::from(state.table_blocks)
    {return Err(ObjectError::CorruptMetadata);}
    let mut saw_unused = false;
    let mut prior = None;
    for o in &state.objects {
        if !o.used {
            saw_unused = true;
            continue;
        }
        if saw_unused {
            return Err(ObjectError::CorruptMetadata);
        }
        type_from_u8(o.kind)?;
        space_from_u8(o.space)?;
        content_type_from_u16(o.content_type)?;
        if let Some(id) = prior {
            if id >= o.id {
                return Err(ObjectError::CorruptMetadata);
            }
        }
        prior = Some(o.id);
        if o.current_version > 0
            && !state
                .versions
                .iter()
                .any(|v| v.used && v.object == o.id && v.number == o.current_version)
        {
            return Err(ObjectError::CorruptMetadata);
        }
    }
    for (index, v) in state.versions.iter().enumerate() {
        if !v.used {
            continue;
        }
        if v.blocks == 0
            || v.size as usize > (v.blocks as usize * 4096)
            || (v.extent as u64 + v.blocks as u64) > state.total_blocks as u64
        {
            return Err(ObjectError::CorruptMetadata);
        }
        let Some(object) = state.objects.iter().find(|o| o.used && o.id == v.object) else {
            return Err(ObjectError::CorruptMetadata);
        };
        if matches!(&object.name[..object.name_len as usize], b"@python-packages" | b"@python-data")
            && (object.kind != ObjectType::Metadata as u8 || object.space != Space::System as u8
                || object.owner.0 == [0; 16] || v.storage_role != 0)
        {
            return Err(ObjectError::CorruptMetadata);
        }
        for other in state.versions[..index].iter().filter(|other| other.used) {
            let overlaps = (v.extent as u64) < other.extent as u64 + other.blocks as u64
                && (other.extent as u64) < v.extent as u64 + v.blocks as u64;
            if overlaps
                && (v.extent != other.extent
                    || v.blocks != other.blocks
                    || v.size != other.size
                    || v.content_crc != other.content_crc)
            {
                return Err(ObjectError::CorruptMetadata);
            }
        }
        for b in v.extent as usize..v.extent as usize + v.blocks as usize {
            if !bit(&state.allocation, b) {
                return Err(ObjectError::CorruptMetadata);
            }
        }
    }
    for (i, e) in state.entries.iter().enumerate() {
        if !e.used {
            continue;
        }
        if !state.objects.iter().any(|o| o.used && o.id == e.target) {
            return Err(ObjectError::CorruptMetadata);
        }
        if state.entries[..i]
            .iter()
            .any(|other| other.used && other.path() == e.path())
        {
            return Err(ObjectError::CorruptMetadata);
        }
    }
    for r in &state.relationships {
        if !r.used {
            continue;
        }
        relationship_from_u16(r.kind)?;
        if !state.objects.iter().any(|o| o.used && o.id == r.source)
            || !state.objects.iter().any(|o| o.used && o.id == r.target)
        {
            return Err(ObjectError::CorruptMetadata);
        }
    }
    Ok(())
}

// ------------------------=
// FUNC: parse_id
// DESC: Implements the parse id operation.
// ------------------=
fn parse_id(bytes: &[u8]) -> Option<ObjectId> {
    if bytes.len() != 32 {
        return None;
    }
    let mut out = [0; 16];
    for i in 0..16 {
        out[i] = (hex(bytes[i * 2])? << 4) | hex(bytes[i * 2 + 1])?;
    }
    Some(ObjectId(out))
}
// ------------------------=
// FUNC: hex
// DESC: Implements the hex operation.
// ------------------=
fn hex(x: u8) -> Option<u8> {
    match x {
        b'0'..=b'9' => Some(x - b'0'),
        b'a'..=b'f' => Some(x - b'a' + 10),
        b'A'..=b'F' => Some(x - b'A' + 10),
        _ => None,
    }
}
// ------------------------=
// FUNC: write
// DESC: Implements the write operation.
// ------------------=
fn write<D: BlockDevice>(d: &mut D, l: u64, s: &[u8; 512]) -> Result<(), ObjectError> {
    if d.write_sector(l, s) {
        Ok(())
    } else {
        Err(ObjectError::TransactionFailed)
    }
}
// ------------------------=
// FUNC: read
// DESC: Implements the read operation.
// ------------------=
fn read<D: BlockDevice>(d: &mut D, l: u64) -> Result<[u8; 512], ObjectError> {
    let mut s = [0; 512];
    if d.read_sector(l, &mut s) {
        Ok(s)
    } else {
        Err(ObjectError::CorruptMetadata)
    }
}
// ------------------------=
// FUNC: check
// DESC: Implements the check operation.
// ------------------=
fn check(s: &[u8; 512], magic: &[u8; 8]) -> Result<(), ObjectError> {
    if &s[..8] == magic && supported_format(get32(s, 8)) && valid_sector(s) {
        Ok(())
    } else {
        Err(ObjectError::CorruptMetadata)
    }
}
// ------------------------=
// FUNC: finish_sector
// DESC: Implements the finish sector operation.
// ------------------=
fn finish_sector(s: &mut [u8; 512]) {
    put32(s, 508, 0);
    let c = crc32(s);
    put32(s, 508, c)
}
// ------------------------=
// FUNC: valid_sector
// DESC: Reports whether valid sector.
// ------------------=
fn valid_sector(s: &[u8; 512]) -> bool {
    let want = get32(s, 508);
    let mut copy = *s;
    put32(&mut copy, 508, 0);
    crc32(&copy) == want
}
// ------------------------=
// FUNC: crc32
// DESC: Calculates and returns crc32.
// ------------------=
pub fn crc32(data: &[u8]) -> u32 { !crc32_extend(0xffff_ffff,data) }
// ------------------------=
// FUNC: crc32_extend
// DESC: Continues a CRC-32 over discontiguous disk sectors without staging an entire partition table.
// ------------------=
fn crc32_extend(mut crc:u32,data:&[u8])->u32 {
    for byte in data {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb8_8320 } else { 0 }
        }
    }
    crc
}
// ------------------------=
// FUNC: put16
// DESC: Implements the put16 operation.
// ------------------=
fn put16(s: &mut [u8], o: usize, v: u16) {
    s[o..o + 2].copy_from_slice(&v.to_le_bytes())
}
// ------------------------=
// FUNC: put32
// DESC: Implements the put32 operation.
// ------------------=
fn put32(s: &mut [u8], o: usize, v: u32) {
    s[o..o + 4].copy_from_slice(&v.to_le_bytes())
}
// ------------------------=
// FUNC: put64
// DESC: Implements the put64 operation.
// ------------------=
fn put64(s: &mut [u8], o: usize, v: u64) {
    s[o..o + 8].copy_from_slice(&v.to_le_bytes())
}
// ------------------------=
// FUNC: get16
// DESC: Implements the get16 operation.
// ------------------=
fn get16(s: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([s[o], s[o + 1]])
}
// ------------------------=
// FUNC: get32
// DESC: Implements the get32 operation.
// ------------------=
fn get32(s: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([s[o], s[o + 1], s[o + 2], s[o + 3]])
}
// ------------------------=
// FUNC: get64
// DESC: Implements the get64 operation.
// ------------------=
fn get64(s: &[u8], o: usize) -> u64 {
    u64::from_le_bytes([
        s[o],
        s[o + 1],
        s[o + 2],
        s[o + 3],
        s[o + 4],
        s[o + 5],
        s[o + 6],
        s[o + 7],
    ])
}

// ------------------------=
// FUNC: find_container
// DESC: Reads find container data.
// ------------------=
pub fn find_container<D: BlockDevice>(d: &mut D) -> Result<(u64, u64, [u8; 16]), ObjectError> {
    let mut h = [0; 512];
    if !d.read_sector(1, &mut h) || &h[..8] != b"EFI PART" {
        return Err(ObjectError::SpaceUnavailable);
    }
    let entries = get64(&h, 72);
    if entries
        .checked_add(32)
        .is_none_or(|end| end > d.block_count())
    {
        return Err(ObjectError::CorruptMetadata);
    }
    const KIND: [u8; 16] = [
        0x69, 0x66, 0x6e, 0x49, 0x69, 0x6e, 0x79, 0x74, 0x53, 0x54, 0x4f, 0x52, 0x41, 0x47, 0x45,
        0x31,
    ];
    for sector in 0..32 {
        let mut s = [0; 512];
        if !d.read_sector(entries + sector, &mut s) {
            return Err(ObjectError::CorruptMetadata);
        }
        for n in 0..4 {
            let o = n * 128;
            if s[o..o + 16] == KIND {
                let first = get64(&s, o + 32);
                let last = get64(&s, o + 40);
                let mut id = [0; 16];
                id.copy_from_slice(&s[o + 16..o + 32]);
                let length = last
                    .checked_sub(first)
                    .and_then(|n| n.checked_add(1))
                    .ok_or(ObjectError::CorruptMetadata)?;
                if first == 0 || last >= d.block_count() || id == [0; 16] {
                    return Err(ObjectError::CorruptMetadata);
                }
                return Ok((first, length, id));
            }
        }
    }
    Err(ObjectError::SpaceUnavailable)
}

// ------------------------=
// FUNC: device_identity
// DESC: Reads the actual persistent GPT disk identity only from a bounded, checksum-valid primary header; unavailable identity is never invented.
// ------------------=
pub fn device_identity<D: BlockDevice>(device: &mut D) -> Option<[u8; 16]> {
    let mut header = [0; 512];
    if !device.read_sector(1, &mut header) || &header[..8] != b"EFI PART" {
        return None;
    }
    let size = get32(&header, 12) as usize;
    if !(92..=512).contains(&size)
        || get64(&header, 24) != 1
        || get64(&header, 32) >= device.block_count()
    {
        return None;
    }
    let expected = get32(&header, 16);
    header[16..20].fill(0);
    if crc32(&header[..size]) != expected {
        return None;
    }
    let identity = header[56..72].try_into().ok()?;
    if identity == [0; 16] {
        None
    } else {
        Some(identity)
    }
}

// ------------------------=
// FUNC: object_timestamp
// DESC: Tags trusted UTC seconds separately from legacy transaction generations without changing record layout.
// ------------------=
fn object_timestamp(generation: u64) -> u64 {
    #[cfg(target_os="none")]
    if let Some(ns) = crate::runtime::ai::clock::SYSTEM.utc_nanoseconds(crate::runtime::ai::qwen::workers::clock_ns()) {
        return (1u64 << 63) | (ns / 1_000_000_000);
    }
    generation
}
