use super::replica::*;
use super::{placement::*, resources::*};
use crate::runtime::node::{types::NodeId, NodeRuntime};
use sha2::{Digest, Sha256};

// ------------------------=
// FUNC: manifest_counts_only_verified_independent_current_versions
// DESC: Exercises current-version availability, stale isolation, same-node failure domains and canonical bounded decoding.
// ------------------=
#[test]
fn manifest_counts_only_verified_independent_current_versions() {
    use super::manifest::*;
    let hash: [u8; 32] = Sha256::digest([7; 32]).into();
    let mut manifest = Manifest {
        object: [1; 16],
        version: 1,
        length: 32,
        hash,
        policy: StorageClass::Critical,
        minimum_available: 1,
        generation: 1,
        authority: NodeId([2; 32]),
        authority_generation: 1,
        chunks: [None; MAX_CHUNKS],
        placements: [None; MAX_PLACEMENTS],
        healing: None,
    };
    manifest.chunks[0] = Some(Chunk {
        content: [3; 16],
        bytes: 32,
        hash,
    });
    for index in 0..3 {
        manifest.placements[index] = Some(Placement {
            node: NodeId([index as u8 + 4; 32]),
            resource: ResourceId([index as u8 + 4; 16]),
            device: [index as u8 + 4; 16],
            generation: 1,
            version: 1,
            hash,
            state: PlacementState::Verified,
            admission_generation: 1,
        });
    }
    assert_eq!(manifest.validate(), Ok(()));
    assert_eq!(manifest.availability(), Availability::Healthy);
    manifest.placements[2].as_mut().unwrap().state = PlacementState::Offline;
    assert_eq!(manifest.availability(), Availability::Degraded);
    manifest.placements[2].as_mut().unwrap().state = PlacementState::Verified;
    manifest.placements[2].as_mut().unwrap().node = NodeId([4; 32]);
    assert_eq!(manifest.availability(), Availability::Degraded);
    manifest.placements[2].as_mut().unwrap().version = 2;
    assert_eq!(manifest.validate(), Err(ManifestError::Stale));
    manifest.placements[2].as_mut().unwrap().state = PlacementState::Stale;
    assert_eq!(manifest.validate(), Ok(()));
    let mut bytes = [0; MANIFEST_BYTES];
    manifest.encode(&mut bytes).unwrap();
    assert_eq!(Manifest::decode(&bytes), Ok(manifest));
    for length in 0..MANIFEST_BYTES {
        assert!(Manifest::decode(&bytes[..length]).is_err());
    }
    bytes[74] = 1;
    assert_eq!(Manifest::decode(&bytes), Err(ManifestError::Invalid));
    let mut next = manifest;
    next.generation += 1;
    next.chunks[0].as_mut().unwrap().content = [8; 16];
    assert_eq!(manifest.successor(&next), Err(ManifestError::Conflict));
    let mut policy_change = manifest;
    policy_change.generation += 1;
    policy_change.policy = StorageClass::Protected;
    assert_eq!(manifest.successor(&policy_change), Ok(()));
    policy_change.encode(&mut bytes).unwrap();
    let restored = Manifest::decode(&bytes).unwrap();
    assert_eq!(restored.placements[0].unwrap().admission_generation, 1);
    assert_eq!(restored.generation, 2);
    let mut missing_authority = restored;
    missing_authority.placements[0]
        .as_mut()
        .unwrap()
        .admission_generation = 0;
    assert_eq!(missing_authority.validate(), Err(ManifestError::Invalid));
    missing_authority.placements[0]
        .as_mut()
        .unwrap()
        .admission_generation = 3;
    assert_eq!(missing_authority.validate(), Err(ManifestError::Invalid));
}

// ------------------------=
// FUNC: resource
// DESC: Creates explicitly labeled host-fixture storage observations, not runtime-discovered hardware.
// ------------------=
fn resource(id: u8, owner: NodeId) -> Resource {
    Resource {
        id: ResourceId([id; 16]),
        owner,
        kind: ResourceKind::Storage,
        device: [id; 16],
        capacity: 4096,
        available: 2048,
        reserved: 0,
        health: Health::Healthy,
        online: true,
        capabilities: 1,
        generation: 1,
        sequence: 1,
        expires: 100,
    }
}

// ------------------------=
// FUNC: restored_node_identity_retires_only_stale_local_compute_capacity
// DESC: Verifies durable identity restoration can remove boot-ephemeral compute and memory observations without deleting storage or peer resources.
// ------------------=
#[test]
fn restored_node_identity_retires_only_stale_local_compute_capacity() {
    let boot = NodeId([7; 32]);
    let peer = NodeId([8; 32]);
    let mut directory = Directory::new();
    for (marker, kind) in [
        (2, ResourceKind::Compute),
        (3, ResourceKind::Memory),
        (4, ResourceKind::Storage),
    ] {
        let value = Resource {
            id: ResourceId([marker; 16]),
            owner: boot,
            kind,
            device: [marker + 8; 16],
            capacity: 4096,
            available: 4096,
            reserved: 0,
            health: Health::Healthy,
            online: true,
            capabilities: 1,
            generation: 1,
            sequence: 1,
            expires: u64::MAX,
        };
        directory.observe_local(value, boot, 1).unwrap();
    }
    directory
        .apply(
            Resource {
                id: ResourceId([5; 16]),
                owner: peer,
                kind: ResourceKind::Compute,
                device: [13; 16],
                capacity: 2,
                available: 2,
                reserved: 0,
                health: Health::Healthy,
                online: true,
                capabilities: 1,
                generation: 1,
                sequence: 1,
                expires: 60,
            },
            1,
        )
        .unwrap();
    assert_eq!(directory.retire_local_compute_identity(boot), Ok(2));
    assert!(directory
        .entries()
        .iter()
        .flatten()
        .all(|resource| resource.owner != boot || resource.kind == ResourceKind::Storage));
    assert!(directory
        .entries()
        .iter()
        .flatten()
        .any(|resource| resource.owner == peer));
}

// ------------------------=
// FUNC: resource_loss_notifications_are_bounded_and_generation_fenced
// DESC: Exercises expiry and disconnect transitions, delivery backpressure, duplicate loss suppression and recovery without losing resource identity or reservations.
// ------------------=
#[test]
fn resource_loss_notifications_are_bounded_and_generation_fenced() {
    let mut directory = Directory::new();
    let peer = NodeId([7; 32]);
    for id in 1..=32 {
        directory.apply(resource(id, peer), 1).unwrap();
    }
    directory.reserve(ResourceId([1; 16]), 1, 512, 2).unwrap();
    directory.expire(100);
    let first = directory.offline_notice().unwrap();
    assert!(!first.online);
    assert_eq!(directory.entries().iter().flatten().count(), 32);
    assert_eq!(directory.usable(0, 100), 0);
    for _ in 0..100 {
        directory.expire(101);
        directory.mark_peer_offline(peer);
        assert_eq!(directory.offline_notice(), Some(first));
    }
    let mut delivered = 0;
    while let Some(value) = directory.offline_notice() {
        directory.acknowledge_offline(value);
        delivered += 1;
        assert!(delivered <= 32);
    }
    assert_eq!(delivered, 32);
    directory.expire(102);
    assert_eq!(directory.offline_notice(), None);
    let mut recovered = resource(1, peer);
    recovered.sequence = 2;
    recovered.expires = 200;
    directory.apply(recovered, 103).unwrap();
    assert_eq!(directory.usable(0, 103), 1536);
    directory.mark_peer_offline(peer);
    directory.acknowledge_offline(first);
    assert_eq!(directory.offline_notice().unwrap().sequence, 2);
    recovered.sequence = 3;
    directory.apply(recovered, 104).unwrap();
    assert_eq!(directory.offline_notice(), None);
    assert_eq!(directory.usable(0, 104), 1536);
}

// ------------------------=
// FUNC: authority_is_not_discovery
// DESC: Exercises real native session/grant validation, exact ownership, scope, revocation and lease failure.
// ------------------=
#[test]
fn authority_is_not_discovery() {
    let mut nodes = NodeRuntime::new();
    let mut peer = NodeRuntime::new();
    nodes.initialize(&[11; 32], true).unwrap();
    let id = peer.initialize(&[12; 32], true).unwrap();
    nodes.discover(peer.advertise(1, 1, 1).unwrap(), 1).unwrap();
    let mut directory = Directory::new();
    let value = resource(1, id);
    assert_eq!(
        directory.advertise(&nodes, 0, 0, 7, value, 2),
        Err(ResourceError::AccessDenied)
    );
    let pair = nodes.begin_pairing(id, 2).unwrap();
    nodes
        .confirm_pairing(pair.id, pair.verification_code, true, 3, 1)
        .unwrap();
    let peer_public =
        x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from([14; 32])).to_bytes();
    let session = nodes
        .open_session(
            id,
            &[13; 32],
            &peer_public,
            b"resource-admission-host-fixture",
            4,
            1,
        )
        .unwrap();
    let grant = nodes
        .grant_remote(id, ADVERTISE_OPERATION, 7, 1, 50, 4, 1)
        .unwrap();
    assert_eq!(
        directory.advertise(&nodes, session, grant, 8, value, 5),
        Err(ResourceError::AccessDenied)
    );
    let mut wrong_owner = value;
    wrong_owner.owner = nodes.local_id().unwrap();
    assert_eq!(
        directory.advertise(&nodes, session, grant, 7, wrong_owner, 5),
        Err(ResourceError::AccessDenied)
    );
    assert_eq!(
        directory.advertise(&nodes, session, grant, 7, value, 5),
        Ok(true)
    );
    assert_eq!(
        directory.advertise(&nodes, session, grant, 7, value, 6),
        Ok(false)
    );
    assert_eq!(
        directory.advertise(&nodes, session, grant, 7, value, 50),
        Err(ResourceError::AccessDenied)
    );
    nodes.revoke_remote(grant, 7, 1).unwrap();
    assert_eq!(
        directory.advertise(&nodes, session, grant, 7, value, 8),
        Err(ResourceError::AccessDenied)
    );
    assert_eq!(directory.entries().iter().flatten().count(), 1);
}

// ------------------------=
// FUNC: versions_capacity_and_independent_nodes
// DESC: Verifies deterministic independent placement, reservations, stale/conflicting updates, expiry and generation fencing.
// ------------------=
#[test]
fn versions_capacity_and_independent_nodes() {
    let a = NodeId([1; 32]);
    let b = NodeId([2; 32]);
    let mut directory = Directory::new();
    for value in [resource(3, b), resource(2, a), resource(1, a)] {
        directory.apply(value, 1).unwrap();
    }
    assert_eq!(
        select(&directory, &[], &[], 1024, 2).unwrap().id,
        ResourceId([1; 16])
    );
    assert_eq!(select(&directory, &[a], &[], 1024, 2).unwrap().owner, b);
    assert_eq!(select(&directory, &[a, b], &[], 1024, 2), None);
    directory.reserve(ResourceId([1; 16]), 1, 2048, 2).unwrap();
    assert_eq!(
        directory.reserve(ResourceId([1; 16]), 1, 1, 2),
        Err(ResourceError::Capacity)
    );
    assert_eq!(
        select(&directory, &[], &[], 1, 2).unwrap().id,
        ResourceId([2; 16])
    );
    let mut updated = resource(1, a);
    updated.generation = 2;
    assert_eq!(directory.apply(updated, 3), Err(ResourceError::Conflict));
    directory.release(updated.id, 1, 2048).unwrap();
    directory.apply(updated, 3).unwrap();
    assert_eq!(
        directory.apply(resource(1, a), 4),
        Err(ResourceError::Stale)
    );
    updated.available = 2000;
    assert_eq!(directory.apply(updated, 4), Err(ResourceError::Conflict));
    assert_eq!(select(&directory, &[], &[], 1, 100), None);
    assert_eq!(
        availability(StorageClass::Protected, 1),
        Availability::Degraded
    );
    assert_eq!(
        availability(StorageClass::Protected, 2),
        Availability::Healthy
    );
    assert_eq!(
        availability(StorageClass::Critical, 2),
        Availability::Degraded
    );
    assert_eq!(
        availability(StorageClass::Temporary, 0),
        Availability::Offline
    );
}

// ------------------------=
// FUNC: bounded_inventory
// DESC: Rejects floods, forged capacity, unhealthy and non-storage resources without discarding stable identity.
// ------------------=
#[test]
fn bounded_inventory() {
    let mut directory = Directory::new();
    let owner = NodeId([1; 32]);
    for id in 1..=MAX_RESOURCES {
        directory.apply(resource(id as u8, owner), 1).unwrap();
    }
    assert_eq!(
        directory.apply(resource(99, owner), 1),
        Err(ResourceError::Full)
    );
    let mut invalid = resource(1, owner);
    invalid.available = invalid.capacity + 1;
    assert_eq!(directory.apply(invalid, 1), Err(ResourceError::Invalid));
    for kind in [
        ResourceKind::Compute,
        ResourceKind::Memory,
        ResourceKind::Accelerator,
    ] {
        let mut isolated = Directory::new();
        let mut value = resource(1, owner);
        value.kind = kind;
        isolated.apply(value, 1).unwrap();
        assert_eq!(select(&isolated, &[], &[], 1, 2), None);
    }
    assert_eq!(directory.entries().iter().flatten().count(), MAX_RESOURCES);
}

struct MemoryReplica {
    bytes: Vec<u8>,
    checkpoint: Option<Checkpoint>,
    published: bool,
    fail_commit: bool,
    online: bool,
    generation: u64,
}
impl ReplicaStore for MemoryReplica {
    // ------------------------=
    // FUNC: write_staging
    // DESC: Writes host-fixture staging bytes while enforcing the same generation and availability boundary as a native adapter.
    // ------------------=
    fn write_staging(
        &mut self,
        descriptor: &ReplicaDescriptor,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), ReplicaError> {
        if !self.online {
            return Err(ReplicaError::Storage);
        }
        if descriptor.generation != self.generation {
            return Err(ReplicaError::Stale);
        }
        self.bytes[offset as usize..offset as usize + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
    // ------------------------=
    // FUNC: read_staging
    // DESC: Reads fixture storage, including deliberately injected corruption and node loss.
    // ------------------=
    fn read_staging(
        &mut self,
        descriptor: &ReplicaDescriptor,
        offset: u64,
        bytes: &mut [u8],
    ) -> Result<(), ReplicaError> {
        if !self.online {
            return Err(ReplicaError::Storage);
        }
        if descriptor.generation != self.generation {
            return Err(ReplicaError::Stale);
        }
        bytes.copy_from_slice(&self.bytes[offset as usize..offset as usize + bytes.len()]);
        Ok(())
    }
    // ------------------------=
    // FUNC: checkpoint
    // DESC: Simulates an atomic durable-root commit with an injectable failure before publication.
    // ------------------=
    fn checkpoint(&mut self, checkpoint: &Checkpoint) -> Result<(), ReplicaError> {
        if self.fail_commit || !self.online {
            return Err(ReplicaError::Storage);
        }
        self.checkpoint = Some(*checkpoint);
        Ok(())
    }
    // ------------------------=
    // FUNC: publish_verified
    // DESC: Makes availability visible only after the fixture's successful atomic durable checkpoint.
    // ------------------=
    fn publish_verified(&mut self, checkpoint: &Checkpoint) -> Result<(), ReplicaError> {
        self.checkpoint(checkpoint)?;
        self.published = true;
        Ok(())
    }
}

// ------------------------=
// FUNC: transfer_fixture
// DESC: Provides explicitly synthetic storage with a real SHA-256 immutable-content descriptor.
// ------------------=
fn transfer_fixture() -> (MemoryReplica, ReplicaDescriptor, Vec<u8>) {
    let bytes: Vec<u8> = (0..2500).map(|n| (n % 251) as u8).collect();
    let descriptor = ReplicaDescriptor {
        job: 1,
        object: [1; 16],
        version: 3,
        resource: ResourceId([2; 16]),
        generation: 7,
        bytes: bytes.len() as u64,
        hash: Sha256::digest(&bytes).into(),
    };
    (
        MemoryReplica {
            bytes: vec![0; bytes.len()],
            checkpoint: None,
            published: false,
            fail_commit: false,
            online: true,
            generation: 7,
        },
        descriptor,
        bytes,
    )
}

// ------------------------=
// FUNC: durable_replica_resume_and_verified_publication
// DESC: Tests chunks, duplicate/conflicting retries, gaps, commit failure, offline recovery and full verification after restart.
// ------------------=
#[test]
fn durable_replica_resume_and_verified_publication() {
    let (mut store, descriptor, bytes) = transfer_fixture();
    let mut transfer = Transfer::begin(&mut store, descriptor).unwrap();
    assert_eq!(
        transfer.verify_tick(&mut store),
        Err(ReplicaError::Incomplete)
    );
    assert_eq!(
        transfer.receive(&mut store, 2, &bytes[..1024]),
        Err(ReplicaError::Incomplete)
    );
    transfer.receive(&mut store, 0, &bytes[..1024]).unwrap();
    transfer.receive(&mut store, 0, &bytes[..1024]).unwrap();
    assert_eq!(
        transfer.receive(&mut store, 0, &[99; 1024]),
        Err(ReplicaError::Conflict)
    );
    store.fail_commit = true;
    assert_eq!(
        transfer.receive(&mut store, 1024, &bytes[1024..2048]),
        Err(ReplicaError::Storage)
    );
    assert_eq!(transfer.inspect().copied, 1024);
    store.fail_commit = false;
    let mut resumed = Transfer::resume(store.checkpoint.unwrap()).unwrap();
    resumed
        .receive(&mut store, 1024, &bytes[1024..2048])
        .unwrap();
    store.online = false;
    assert_eq!(
        resumed.receive(&mut store, 2048, &bytes[2048..]),
        Err(ReplicaError::Storage)
    );
    store.online = true;
    resumed.receive(&mut store, 2048, &bytes[2048..]).unwrap();
    assert!(!store.published);
    assert_eq!(resumed.verify_tick(&mut store), Ok(ReplicaState::Verifying));
    let mut rebooted = Transfer::resume(store.checkpoint.unwrap()).unwrap();
    assert_eq!(
        rebooted.verify_tick(&mut store),
        Ok(ReplicaState::Verifying)
    );
    assert_eq!(
        rebooted.verify_tick(&mut store),
        Ok(ReplicaState::Verifying)
    );
    store.fail_commit = true;
    assert_eq!(rebooted.verify_tick(&mut store), Err(ReplicaError::Storage));
    assert!(!store.published);
    store.fail_commit = false;
    assert_eq!(
        rebooted.verify_tick(&mut store),
        Ok(ReplicaState::Available)
    );
    assert_eq!(
        rebooted.verify_tick(&mut store),
        Ok(ReplicaState::Available)
    );
    assert!(store.published);
    assert_eq!(store.bytes, bytes);
    assert_eq!(rebooted.inspect().descriptor.object, descriptor.object);
}

// ------------------------=
// FUNC: corrupt_and_replaced_replicas_never_publish
// DESC: Rejects corrupted content and replacement device generations rather than trusting successful transport.
// ------------------=
#[test]
fn corrupt_and_replaced_replicas_never_publish() {
    let (mut store, descriptor, bytes) = transfer_fixture();
    let mut transfer = Transfer::begin(&mut store, descriptor).unwrap();
    for (index, chunk) in bytes.chunks(TRANSFER_CHUNK).enumerate() {
        transfer
            .receive(&mut store, (index * TRANSFER_CHUNK) as u64, chunk)
            .unwrap();
    }
    store.bytes[1500] ^= 1;
    assert_eq!(
        transfer.verify_tick(&mut store),
        Ok(ReplicaState::Verifying)
    );
    assert_eq!(
        transfer.verify_tick(&mut store),
        Ok(ReplicaState::Verifying)
    );
    assert_eq!(
        transfer.verify_tick(&mut store),
        Err(ReplicaError::Integrity)
    );
    assert!(!store.published);
    assert_eq!(transfer.inspect().state, ReplicaState::Failed);
    let (mut store, descriptor, bytes) = transfer_fixture();
    let mut transfer = Transfer::begin(&mut store, descriptor).unwrap();
    store.generation += 1;
    assert_eq!(
        transfer.receive(&mut store, 0, &bytes[..1024]),
        Err(ReplicaError::Stale)
    );
    assert_eq!(transfer.inspect().copied, 0);
    assert!(!store.published);
}

// ------------------------=
// FUNC: identity_retirement_is_atomic_with_active_memory_reservation
// DESC: A busy later resource must not remove an earlier idle resource during identity migration.
// ------------------=
#[test]
fn identity_retirement_is_atomic_with_active_memory_reservation() {
    let owner = NodeId([7; 32]);
    let mut directory = Directory::new();
    for (id, kind) in [(1, ResourceKind::Compute), (2, ResourceKind::Memory)] {
        let mut entry = resource(id, owner);
        entry.kind = kind;
        directory.observe_local(entry, owner, 1).unwrap();
    }
    directory.reserve_kind(ResourceId([2; 16]), 1, ResourceKind::Memory, 1024, 2).unwrap();
    let before = *directory.entries();
    assert_eq!(directory.retire_local_compute_identity(owner), Err(ResourceError::Conflict));
    assert_eq!(*directory.entries(), before);
    assert_eq!(directory.reserved_for(ResourceId([2; 16]), 1), Some(1024));
    directory.release(ResourceId([2; 16]), 1, 1024).unwrap();
    assert_eq!(directory.retire_local_compute_identity(owner), Ok(2));
}

// ------------------------=
// FUNC: unified_resource_wire_categories_preserve_legacy_and_isolation
// DESC: Round-trips all device categories and rejects invalid version and capability combinations without admitting devices as storage.
// ------------------=
#[test]
fn unified_resource_wire_categories_preserve_legacy_and_isolation() {
    use super::resource_protocol::{decode, encode};
    let owner = NodeId([7; 32]);
    for (index, kind) in [ResourceKind::Storage, ResourceKind::Compute,
        ResourceKind::Memory, ResourceKind::Accelerator, ResourceKind::Usb,
        ResourceKind::Bluetooth, ResourceKind::Camera, ResourceKind::Audio,
        ResourceKind::Network, ResourceKind::Sensor, ResourceKind::Other].into_iter().enumerate() {
        let mut entry = resource((index + 1) as u8, owner);
        entry.kind = kind;
        entry.expires = 61;
        let wire = encode(entry, 60).unwrap();
        assert_eq!(wire.data[45], (index + 1) as u8);
        assert_eq!(wire.data[46], if index < 4 { 1 } else { 2 });
        assert_eq!(decode(wire, owner, 1), Ok(entry));
        let mut directory = Directory::new();
        directory.apply(decode(wire, owner, 1).unwrap(), 1).unwrap();
        if kind != ResourceKind::Storage {
            assert_eq!(select(&directory, &[], &[], 1, 2), None);
        }
        if index >= 4 {
            let mut old = wire;
            old.data[46] = 1;
            assert_eq!(decode(old, owner, 1), Err(ResourceError::Invalid));
        }
        entry.online = false;
        assert_eq!(encode(entry, 60), Err(ResourceError::Invalid));
        entry.online = true;
        entry.capabilities = 2;
        assert_eq!(encode(entry, 60), Err(ResourceError::Invalid));
    }
}

// ------------------------=
// FUNC: capacity_projection_excludes_unusable_resources_and_tracks_reservations
// DESC: Checks local/remote accounting, provider deduplication, reservations and lease expiry using typed observations.
// ------------------=
#[test]
fn capacity_projection_excludes_unusable_resources_and_tracks_reservations() {
    let local = NodeId([1; 32]);
    let remote = NodeId([2; 32]);
    let mut directory = Directory::new();
    for id in 1..=6 {
        let mut item = resource(id, if id == 1 { local } else { remote });
        if id == 4 { item.capabilities = 0; }
        if id == 5 { item.online = false; item.health = Health::Failed; }
        if id == 6 { item.expires = 5; }
        directory.apply(item, 0).unwrap();
    }
    directory.reserve_kind(ResourceId([2; 16]), 1, ResourceKind::Storage, 512, 1).unwrap();
    let view = directory.capacity(ResourceKind::Storage, local, 10).unwrap();
    assert_eq!(view.local.known_resources, 1);
    assert_eq!(view.local.available, 2048);
    assert_eq!(view.remote.known_resources, 5);
    assert_eq!(view.remote.usable_resources, 2);
    assert_eq!(view.remote_providers, 1);
    assert_eq!(view.remote.capacity, 8192);
    assert_eq!(view.remote.available, 3584);
    assert_eq!(view.remote.consumer_reserved, 512);
    assert_eq!(directory.capacity(ResourceKind::Storage, local, 100).unwrap().remote.available, 0);
    assert_eq!(directory.capacity(ResourceKind::Accelerator, local, 10).unwrap(), FabricCapacity::default());
}

// ------------------------=
// FUNC: capacity_projection_rejects_overflow
// DESC: Prevents aggregate capacity wrapping into misleading totals.
// ------------------=
#[test]
fn capacity_projection_rejects_overflow() {
    let mut directory = Directory::new();
    for id in 1..=2 {
        let mut item = resource(id, NodeId([2; 32]));
        item.capacity = u64::MAX;
        directory.apply(item, 0).unwrap();
    }
    assert_eq!(directory.capacity(ResourceKind::Storage, NodeId([1; 32]), 1), Err(ResourceError::Capacity));
}

// ------------------------=
// FUNC: capacity_management_requires_active_owned_session
// DESC: Exercises the shared broker with valid, foreign, missing and locked session identities.
// ------------------=
#[test]
fn capacity_management_requires_active_owned_session() {
    use crate::runtime::{InfinityRuntime, identity::StableId};
    use super::management::inspect_capacity_from;
    let mut runtime = InfinityRuntime::new(false);
    runtime.define_bootstrap().unwrap();
    runtime.start_all(0);
    runtime.nodes.initialize(&[61; 32], true).unwrap();
    runtime.identity.create_machine(b"fabric-fixture", 64, 1, 0).unwrap();
    let user = runtime.identity.create_user(b"operator", b"Operator", 0).unwrap().id;
    runtime.identity.create_password(user, b"Fixture901", 0).unwrap();
    let session = runtime.identity.create_session(user, b"Fixture901", 1).unwrap().id;
    assert!(inspect_capacity_from(&runtime, user, session, 10).is_ok());
    assert!(super::management::inspect_jobs_from(&runtime, user, session).unwrap().iter().all(Option::is_none));
    assert_eq!(super::management::inspect_jobs_from(&runtime, StableId([0;16]), session), Err(ResourceError::AccessDenied));

    let cluster = super::management::inspect_cluster_from(&runtime, user, session, 10).unwrap();
    assert_eq!(cluster.nodes.iter().flatten().count(), 1);
    assert_eq!(cluster.nodes[0].unwrap().id, runtime.nodes.local_id().unwrap());
    assert!(cluster.nodes[0].unwrap().local);
    assert_eq!(super::management::inspect_cluster_from(&runtime, StableId([0;16]), session, 10), Err(ResourceError::AccessDenied));
    assert_eq!(inspect_capacity_from(&runtime, StableId([0;16]), session, 10), Err(ResourceError::AccessDenied));
    assert_eq!(inspect_capacity_from(&runtime, user, StableId([0;16]), 10), Err(ResourceError::AccessDenied));
    runtime.identity.lock_session(session, user).unwrap();
    assert_eq!(super::management::inspect_jobs_from(&runtime, user, session), Err(ResourceError::AccessDenied));

    assert_eq!(inspect_capacity_from(&runtime, user, session, 10), Err(ResourceError::AccessDenied));
}

// ------------------------=
// FUNC: management_job_inventory_tracks_execution_and_cancellation
// DESC: Verifies nonempty job snapshots, terminal state and reservation release through the management authority.
// ------------------=
#[test]
fn management_job_inventory_tracks_execution_and_cancellation() {
    use crate::runtime::{InfinityRuntime, capability::CapabilityType,
        compute::{ComputeRequestV1, ComputeLocality, ComputeDurability, WorkloadKind,
            NodeComputeObservation, ComputeState, COMPUTE_SCHEMA_VERSION, COMPUTE_RESULT_CONTRACT_V1}};
    let mut runtime = InfinityRuntime::new(false);
    runtime.define_bootstrap().unwrap(); runtime.start_all(0);
    runtime.nodes.initialize(&[71;32], true).unwrap();
    runtime.identity.create_machine(b"job-inspection",64,1,0).unwrap();
    let user=runtime.identity.create_user(b"admin",b"Administrator",0).unwrap().id;
    runtime.identity.create_password(user,b"Fixture901",0).unwrap();
    let session=runtime.identity.create_session(user,b"Fixture901",1).unwrap().id;
    let local=runtime.nodes.local_id().unwrap(); let peer=NodeId([82;32]);
    for (marker,kind,capacity) in [(1,ResourceKind::Compute,8),(2,ResourceKind::Memory,65536)] {
        runtime.fabric_resources.observe_local(Resource { id:ResourceId([marker;16]),owner:peer,
            kind,device:[marker;16],capacity,available:capacity,reserved:0,health:Health::Healthy,
            online:true,capabilities:1,generation:1,sequence:1,expires:1000 },peer,1).unwrap();
    }
    runtime.compute.observe_node(&runtime.fabric_resources,NodeComputeObservation {node:peer,
        trust_domain:4,latency_us:100,latency_known:true,load_percent:0,generation:1}).unwrap();
    let caller=runtime.service_identity(crate::runtime::SERVICE_CONSOLE).unwrap();
    let capability=runtime.capabilities.grant(CapabilityType::ComputeUse,u64::from_le_bytes([7;8]),
        1,0,caller,caller,Some(1000),0).unwrap();
    let task=runtime.compute.request(ComputeRequestV1 {schema_version:COMPUTE_SCHEMA_VERSION,
        workload_kind:WorkloadKind::CpuBoundedCounter,locality:ComputeLocality::RequireRemote,
        durability:ComputeDurability::Restartable,priority:128,privacy_local_only:false,
        workload_id:[7;16],input_refs:[[8;16],[9;16]],allowed_nodes:[peer,NodeId([0;32])],
        allowed_node_count:1,allowed_domains:[4,0],allowed_domain_count:1,memory_bytes:4096,
        deadline:900,correlation_id:99,capability_ref:capability,affinity:0,anti_affinity:0,
        work_units:128,cpu_units:2,restart_eligible:true,result_contract:COMPUTE_RESULT_CONTRACT_V1},
        caller,&runtime.capabilities,&mut runtime.fabric_resources,local,2).unwrap();
    let inventory=super::management::inspect_jobs_from(&runtime,user,session).unwrap();
    assert_eq!(inventory.iter().flatten().count(),1);
    assert_eq!(inventory[0],Some(runtime.compute.inspect(task).unwrap()));
    assert_eq!(inventory[0].unwrap().accounting.reserved_memory_bytes,4096);
    let epoch=inventory[0].unwrap().epoch;
    let capabilities=runtime.capabilities.count();
    use crate::runtime::{compute::ComputeError, identity::StableId};
    assert_eq!(super::management::cancel_job_from(&mut runtime,StableId([0;16]),session,task,epoch,3),Err(ComputeError::AccessDenied));
    assert_eq!(super::management::cancel_job_from(&mut runtime,user,session,task,epoch+1,3),Err(ComputeError::StaleResult));
    assert_eq!(runtime.compute.inspect(task).unwrap().accounting.reserved_memory_bytes,4096);
    super::management::cancel_job_from(&mut runtime,user,session,task,epoch,3).unwrap();
    assert_eq!(runtime.capabilities.count(),capabilities);
    assert!(super::management::cancel_job_from(&mut runtime,user,session,task,epoch,3).is_err());
    assert_eq!(runtime.capabilities.count(),capabilities);
    let inventory=super::management::inspect_jobs_from(&runtime,user,session).unwrap();
    assert_eq!(inventory[0].unwrap().state,ComputeState::Cancelled);
    assert_eq!(runtime.fabric_resources.capacity(ResourceKind::Memory,local,3).unwrap().remote.consumer_reserved,0);
}

// ------------------------=
// FUNC: provider_management_authenticates_persists_and_retires_authority
// DESC: Exercises revisions, denied identities, failed persistence and repeated updates without leaking capabilities.
// ------------------=
#[test]
fn provider_management_authenticates_persists_and_retires_authority() {
    use crate::runtime::{InfinityRuntime, identity::StableId, compute::{ComputeError, RemoteComputeExecutor}};
    use super::management::update_provider_from;
    let mut runtime = InfinityRuntime::new(false);
    runtime.define_bootstrap().unwrap();
    runtime.start_all(0);
    runtime.identity.create_machine(b"fabric-policy", 64, 1, 0).unwrap();
    let user = runtime.identity.create_user(b"admin", b"Administrator", 0).unwrap().id;
    runtime.identity.create_password(user, b"Fixture901", 0).unwrap();
    let session = runtime.identity.create_session(user, b"Fixture901", 1).unwrap().id;
    let baseline = runtime.remote_compute.limits();
    let caps = runtime.capabilities.count();
    use crate::runtime::console_language::{parse, ParseOutcome};
    let ParseOutcome::Graph(graph) = parse(b"pool provider-set enabled=false memory=1048576 cpu=4 tasks=2 revision=1 confirm=true").unwrap() else { panic!("typed operation required") };
    assert!(graph.executable_pool_mutation());
    let request = super::management::decode_provider_update(&graph.nodes[0].unwrap()).unwrap();
    assert_eq!(request.expected_revision, baseline.1);
    assert_eq!(request.limits.memory_bytes, 1048576);
    assert_eq!(request.limits.cpu_units, 4);
    assert_eq!(request.limits.concurrent_tasks, 2);
    assert!(!request.limits.enabled);
    let limits = request.limits;
    for command in [
        b"pool provider-set enabled=false memory=1048576 cpu=4 tasks=2 revision=1 confirm=false".as_slice(),
        b"pool provider-set enabled=maybe memory=1048576 cpu=4 tasks=2 revision=1 confirm=true",
        b"pool provider-set enabled=true memory=18446744073709551616 cpu=4 tasks=2 revision=1 confirm=true",
        b"pool provider-set enabled=true memory=1048576 cpu=65536 tasks=2 revision=1 confirm=true",
        b"pool provider-set enabled=true memory=-1 cpu=4 tasks=2 revision=1 confirm=true",
    ] {
        let ParseOutcome::Graph(graph) = parse(command).unwrap() else { panic!("typed operation required") };
        assert!(super::management::decode_provider_update(&graph.nodes[0].unwrap()).is_err());
    }
    let ParseOutcome::Graph(query) = parse(b"pool provider").unwrap() else { panic!("typed query required") };
    assert!(!query.executable_pool_mutation());
    assert!(super::management::decode_provider_update(&query.nodes[0].unwrap()).is_err());

    assert_eq!(update_provider_from(&mut runtime, StableId([0;16]), session, limits, baseline.1, 2,
        &mut |_| panic!("unauthorized persistence")), Err(ComputeError::AccessDenied));
    assert_eq!(update_provider_from(&mut runtime, user, session, limits, baseline.1, 2,
        &mut |_| false), Err(ComputeError::InvalidState));
    assert_eq!(runtime.remote_compute.limits(), baseline);
    assert_eq!(runtime.capabilities.count(), caps);
    let mut persisted = runtime.remote_compute.encode_provider_state();
    let updated = update_provider_from(&mut runtime, user, session, limits, baseline.1, 2,
        &mut |bytes| { persisted.copy_from_slice(bytes); true }).unwrap();
    assert_eq!(updated.revision, baseline.1 + 1);
    assert_eq!(updated.limits, limits);
    assert_eq!(updated.active_tasks, 0);
    let mut restored = RemoteComputeExecutor::new();
    restored.restore_provider_state(&persisted).unwrap();
    assert_eq!(restored.limits(), (limits, updated.revision));
    assert_eq!(update_provider_from(&mut runtime, user, session, limits, baseline.1, 3,
        &mut |_| panic!("stale revision must not commit")), Err(ComputeError::StaleResult));
    for _ in 0..256 {
        let revision = runtime.remote_compute.limits().1;
        update_provider_from(&mut runtime, user, session, limits, revision, 3, &mut |_| true).unwrap();
        assert_eq!(runtime.capabilities.count(), caps);
    }
    runtime.identity.lock_session(session, user).unwrap();
    let revision = runtime.remote_compute.limits().1;
    assert_eq!(update_provider_from(&mut runtime, user, session, limits, revision, 4,
        &mut |_| panic!("locked session must not commit")), Err(ComputeError::AccessDenied));
}

// ------------------------=
// FUNC: provider_advertisement_respects_limits_and_active_allocations
// DESC: Verifies policy-disabled and fully allocated providers advertise no executable capacity without modifying physical inventory or unrelated storage.
// ------------------=
#[test]
fn provider_advertisement_respects_limits_and_active_allocations() {
    use super::management::advertised_provider_resource;
    use crate::runtime::compute::ProviderComputeLimits;
    let limits = ProviderComputeLimits { enabled: true, memory_bytes: 1024, cpu_units: 8, concurrent_tasks: 4 };
    let original = resource(5, NodeId([7; 32]));
    assert_eq!(advertised_provider_resource(original, limits, (512, 2, 1), 0, u64::MAX), original);
    for (kind, expected) in [(ResourceKind::Memory, 512), (ResourceKind::Compute, 3)] {
        let local = Resource { kind, ..original };
        let shared = advertised_provider_resource(local, limits, (512, 2, 1), 0, u64::MAX);
        assert_eq!(shared.available, expected);
        assert_eq!(shared.capacity, local.capacity);
        assert_eq!(shared.id, local.id);
        assert_eq!(local.available, 2048);
        let packet = super::resource_protocol::encode(shared, 60).unwrap();
        assert_eq!(super::resource_protocol::decode(packet, local.owner, 10).unwrap().available, expected);
        let disabled = advertised_provider_resource(local, ProviderComputeLimits { enabled: false, ..limits }, (0, 0, 0), 0, u64::MAX);
        assert_eq!(disabled.available, 0);
        assert_eq!(disabled.capabilities & 1, 0);
        let mut directory = Directory::new();
        directory.observe_local(disabled, local.owner, 1).unwrap();
        let capacity = directory.capacity(kind, NodeId([9; 32]), 2).unwrap();
        assert_eq!(capacity.remote.usable_resources, 0);
        assert_eq!(capacity.remote.capacity, 0);
        assert_eq!(advertised_provider_resource(local, limits, (2048, 16, 8), 0, u64::MAX).available, 0);
    }
    let compute = Resource { kind: ResourceKind::Compute, ..original };
    assert_eq!(advertised_provider_resource(compute, limits, (0, 8, 0), 0, u64::MAX).available, 0);
    let memory = Resource { kind: ResourceKind::Memory, ..original };
    assert_eq!(advertised_provider_resource(memory, limits, (256, 2, 1), 64, 512).available, 192);
    assert_eq!(advertised_provider_resource(memory, limits, (256, 2, 1), 64, 128).available, 0);
    let scarce = Resource { kind: ResourceKind::Memory, available: 10, ..original };
    assert_eq!(advertised_provider_resource(scarce, limits, (0, 0, 0), 0, u64::MAX).available, 10);
}

// ------------------------=
// FUNC: node_capacity_preserves_cluster_accounting
// DESC: Verifies drill-down sums, consumer reservations, expiry and owner isolation against cluster capacity.
// ------------------=
#[test]
fn node_capacity_preserves_cluster_accounting() {
    let mut directory = Directory::new();
    let local = NodeId([1; 32]);
    let peer = NodeId([2; 32]);
    for (id, owner) in [(1, local), (2, peer), (3, peer)] {
        let mut entry = resource(id, owner);
        entry.kind = ResourceKind::Memory;
        entry.capacity = 4096;
        entry.available = 4096;
        entry.reserved = 0;
        entry.expires = 20;
        directory.apply(entry, 1).unwrap();
    }
    directory.reserve_kind(ResourceId([2; 16]), 1, ResourceKind::Memory, 1024, 2).unwrap();
    let cluster = directory.capacity(ResourceKind::Memory, local, 2).unwrap();
    assert_eq!(directory.node_capacity(ResourceKind::Memory, local, 2), Ok(cluster.local));
    assert_eq!(directory.node_capacity(ResourceKind::Memory, peer, 2), Ok(cluster.remote));
    assert_eq!(cluster.remote.available, 7168);
    assert_eq!(cluster.remote.consumer_reserved, 1024);
    let expired = directory.node_capacity(ResourceKind::Memory, peer, 20).unwrap();
    assert_eq!(expired.known_resources, 2);
    assert_eq!(expired.usable_resources, 0);
    assert_eq!(expired.available, 0);
    assert_eq!(directory.node_capacity(ResourceKind::Compute, peer, 2).unwrap().known_resources, 0);
    assert_eq!(directory.node_capacity(ResourceKind::Memory, NodeId([0;32]), 2), Err(ResourceError::Invalid));
}
