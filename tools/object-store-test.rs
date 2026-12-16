mod storage;
#[path="storage-metadata-fixture.rs"]mod metadata_fixture;
#[path = "../kernel/storage/spatial_path.rs"]
mod spatial_path;
#[path="../sdk/infinity-browser-core/favorites.rs"]
mod favorites;
#[path="../kernel/runtime/font_preferences.rs"]
mod font_preferences;
#[path="../kernel/runtime/generated_apps.rs"]
mod generated_apps;
#[path="../kernel/runtime/ai/hermes_profile.rs"]
mod hermes_profile;
#[path="../kernel/storage/hermes_memory_store.rs"]
mod hermes_memory_store;
#[path="../kernel/storage/editor_objects.rs"]
mod editor_objects;

struct SdkReader;
impl storage::object::ObjectCapabilityPolicy for SdkReader {
    // ------------------------=
    // FUNC: authorize
    // DESC: Grants only reads for the SDK capability-boundary regression test.
    // ------------------=
    fn authorize(&self, operation: storage::object::ObjectOperation, _: Option<storage::object::ObjectRef>) -> bool {
        matches!(operation, storage::object::ObjectOperation::Read)
    }
}

// ------------------------=
// FUNC: install_tree_access
// DESC: Compares every recursive staged file and directory against the native object store after format and remount.
// ------------------=
fn install_tree_access(store: &mut ObjectStore<MemoryDisk>, directory: &std::path::Path) {
    for item in std::fs::read_dir(directory).unwrap() {
        let path = item.unwrap().path();
        let relative = path.strip_prefix("runtime/install").unwrap().to_str().unwrap();
        let guest = format!("/{relative}");
        let id = store.resolve(guest.as_bytes()).unwrap();
        let metadata = store.metadata(id).unwrap();
        if path.is_dir() {
            assert_eq!(metadata.kind, ObjectType::NamespaceNode);
            install_tree_access(store, &path);
        } else {
            let expected = std::fs::read(&path).unwrap();
            let mut actual = vec![0; metadata.logical_size as usize];
            assert_eq!(store.read(id, None, &mut actual).unwrap(), expected.len());
            assert_eq!(actual, expected);
            assert_eq!(store.write(id, b"changed"), Err(ObjectError::Unauthorized));
            assert_eq!(store.detach(guest.as_bytes()), Err(ObjectError::Unauthorized));
        }
    }
}

// ------------------------=
// FUNC: sdk_package_access
// DESC: Exercises installed SDK discovery, owner-independent reads, readonly protection, copying and remount byte parity.
// ------------------=
fn sdk_package_access() {
    use storage::object::{ObjectId, ObjectReadRequest};
    let sectors = STORE_RELATIVE_LBA as usize + 32768;
    let disk = MemoryDisk::new(sectors);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0xa7; 16]).unwrap();
    install_tree_access(&mut store, std::path::Path::new("runtime/install"));
    let generation = store.generation();
    let slots = store.persistent_namespace_count();
    let root = store.resolve(b"/InfinitySDK").unwrap();
    assert_eq!(store.metadata(root).unwrap().kind, ObjectType::NamespaceNode);
    let entries: Vec<_> = (0..256).map_while(|i| store.namespace_list_nth(b"/InfinitySDK", i)).collect();
    assert!(entries.len() > 40 && entries.len() < 180);
    for entry in entries {
        let path = &entry.path[..entry.path_len as usize];
        let id = store.resolve(path).unwrap();
        assert_eq!(id, entry.object.id);
        assert!(store.object_exists(id));
        let metadata = store.metadata(id).unwrap();
        if metadata.kind == ObjectType::NamespaceNode { continue; }
        let mut bytes = vec![0; metadata.logical_size as usize];
        assert_eq!(store.read(id, None, &mut bytes).unwrap(), bytes.len());
        assert_eq!(store.read(id, Some(2), &mut bytes), Err(ObjectError::InvalidVersion));
        let relative = std::str::from_utf8(&path[b"/InfinitySDK/".len()..]).unwrap();
        let export = std::path::Path::new("build/tests/sdk-export").join(relative);
        std::fs::create_dir_all(export.parent().unwrap()).unwrap();
        std::fs::write(export, &bytes).unwrap();
        let mut chunk = [0; 127];
        let offset = bytes.len().saturating_sub(chunk.len());
        let request = ObjectReadRequest { object: entry.object, version: None,
            offset: offset as u32, length: chunk.len() as u32 };
        let result = ObjectService::new(&mut store, &SdkReader).read(request, &mut chunk).unwrap();
        assert_eq!(result.logical_size as usize, bytes.len());
        assert_eq!(&chunk[..bytes.len() - offset], &bytes[offset..]);
        assert_eq!(store.write(id, b"changed"), Err(ObjectError::Unauthorized));
        assert_eq!(store.remove(id), Err(ObjectError::Unauthorized));
        assert_eq!(store.detach(path), Err(ObjectError::Unauthorized));
    }
    assert_eq!(store.generation(), generation);
    assert_eq!(store.persistent_namespace_count(), slots);
    for (filename, expected) in [
        ("Counter.icproj", include_bytes!("../sdk/projects/examples/Counter.icproj").as_slice()),
        ("Temperature.icproj", include_bytes!("../sdk/projects/examples/Temperature.icproj").as_slice()),
        ("Greeting.icproj", include_bytes!("../sdk/projects/examples/Greeting.icproj").as_slice()),
    ] {
        let path = format!("/InfinitySDK/Examples/InfinityCode/{filename}");
        let id = store.resolve(path.as_bytes()).unwrap();
        let mut actual = vec![0; store.metadata(id).unwrap().logical_size as usize];
        assert_eq!(store.read(id, None, &mut actual).unwrap(), expected.len());
        assert_eq!(actual.as_slice(), expected);
    }
    let example = b"/InfinitySDK/Examples/Python/counter.py";
    for owner in [ObjectId([1; 16]), ObjectId([2; 16])] {
        let mut bytes = [0; 16384];
        let (length, _) = editor_objects::load(&mut store, owner, example, &mut bytes).unwrap();
        assert_eq!(&bytes[..length], include_bytes!("../sdk/python/examples/generation_counter.py"));
        assert!(editor_objects::save(&mut store, owner, example, b"changed", None).is_err());
    }
    let copy = store.copy_path_attached(example, b"/home/default/documents/counter.py").unwrap();
    store.write(copy, b"print(42)\n").unwrap();
    let owner = ObjectId([0x31; 16]);
    let home = store.ensure_user_home(owner, b"SDK Developer").unwrap();
    let documents = home.child(b"documents").unwrap();
    let destination = documents.child(b"counter.py").unwrap();
    let owned_copy = store.copy_path_attached(example, destination.as_bytes()).unwrap();
    assert_eq!(store.metadata(owned_copy).unwrap().owner, owner);
    assert!(editor_objects::load(&mut store, ObjectId([0x32; 16]), destination.as_bytes(), &mut [0; 16384]).is_err());
    assert_eq!(store.move_entry(b"/home/default/documents/counter.py", b"/InfinitySDK/new.py"), Err(ObjectError::Unauthorized));
    assert_eq!(store.copy_path_attached(b"/InfinitySDK/Examples", b"/home/default/examples"), Err(ObjectError::UnsupportedFormat));
    assert!(store.resolve(b"/InfintySDK").is_err());
    assert_eq!(store.metadata(store.resolve(b"/System").unwrap()).unwrap().kind,ObjectType::NamespaceNode);
    for (path, expected) in [
        (b"/System/wc.py".as_slice(), include_bytes!("../runtime/install/System/wc.py").as_slice()),
        (b"/System/sha256sum.py", include_bytes!("../runtime/install/System/sha256sum.py").as_slice()),
        (b"/System/jsonfmt.py", include_bytes!("../runtime/install/System/jsonfmt.py").as_slice()),
        (b"/System/grep.py".as_slice(), include_bytes!("../runtime/install/System/grep.py").as_slice()),
        (b"/System/sed.py",include_bytes!("../runtime/install/System/sed.py").as_slice()),
        (b"/System/awk.py",include_bytes!("../runtime/install/System/awk.py").as_slice()),
        (b"/System/figlet.py",include_bytes!("../runtime/install/System/figlet.py").as_slice()),
        (b"/System/standard.flf",include_bytes!("../runtime/install/System/standard.flf").as_slice()),
        (b"/System/small.flf",include_bytes!("../runtime/install/System/small.flf").as_slice()),
        (b"/System/graffiti.flf",include_bytes!("../runtime/install/System/graffiti.flf").as_slice()),
        (b"/System/Infinity-Chime.wav",include_bytes!("../runtime/install/System/Infinity-Chime.wav").as_slice()),
        (b"/System/Infinity-Melody.mp3",include_bytes!("../runtime/install/System/Infinity-Melody.mp3").as_slice()),
        (b"/System/Infinity-Motion.mp4",include_bytes!("../runtime/install/System/Infinity-Motion.mp4").as_slice()),
    ] {
        let id=store.resolve(path).unwrap();let mut data=vec![0;expected.len()];
        assert_eq!(store.read(id,None,&mut data).unwrap(),expected.len());
        assert_eq!(&data,expected);assert!(store.write(id,b"changed").is_err());
    }
    assert_eq!(store.resolve(b"/system/grep.py"),store.resolve(b"/System/grep.py"));
    let second=ObjectId([0x32;16]);
    let other_home=store.ensure_user_home(second,b"Second User").unwrap();
    for (home,user) in [(home,owner),(other_home,second)] {
        for folder in [b"documents".as_slice(),b"downloads",b"pictures",b"music",b"videos",b"media",b"projects",b"trash",b"desktop"] {
            let id=store.resolve(home.child(folder).unwrap().as_bytes()).unwrap();
            assert_eq!(store.metadata(id).unwrap().owner,user);
            assert_eq!(store.metadata(id).unwrap().kind,ObjectType::NamespaceNode);
        }
        for (folder,name,data) in [(b"music".as_slice(),b"Chime.wav".as_slice(),include_bytes!("../runtime/install/System/Infinity-Chime.wav").as_slice()),
            (b"music",b"Melody.mp3",include_bytes!("../runtime/install/System/Infinity-Melody.mp3").as_slice()),
            (b"videos",b"Motion.mp4",include_bytes!("../runtime/install/System/Infinity-Motion.mp4").as_slice())] {
            let id=store.resolve(home.child(folder).unwrap().child(name).unwrap().as_bytes()).unwrap();
            assert_eq!(store.metadata(id).unwrap().owner,user);
            assert_eq!(store.resolve(home.child(b"media").unwrap().child(name).unwrap().as_bytes()).unwrap(),id);
            let mut actual=vec![0;data.len()];store.read(id,None,&mut actual).unwrap();assert_eq!(actual,data);
        }
    }
    let pictures=home.child(b"pictures").unwrap();
    for (name,expected) in [(b"hello.c".as_slice(),include_bytes!("../sdk/user-template/documents/hello.c").as_slice()),
        (b"hello.py",include_bytes!("../sdk/user-template/documents/hello.py").as_slice()),
        (b"profile-example.json",include_bytes!("../sdk/user-template/documents/profile-example.json").as_slice())] {
        let path=home.child(b"documents").unwrap().child(name).unwrap();
        let id=store.resolve(path.as_bytes()).unwrap();
        assert_eq!(store.metadata(id).unwrap().owner,owner);
        let mut actual=vec![0;expected.len()];store.read(id,None,&mut actual).unwrap();assert_eq!(actual,expected);
    }
    let deleted=home.child(b"documents").unwrap().child(b"hello.py").unwrap();
    let trashed = home.child(b"trash").unwrap().child(b"documents").unwrap().child(b"hello.py").unwrap();
    let original = store.resolve(deleted.as_bytes()).unwrap();
    store.move_entry(deleted.as_bytes(),trashed.as_bytes()).unwrap();
    assert_eq!(store.resolve(trashed.as_bytes()).unwrap(),original);
    assert!(store.resolve(deleted.as_bytes()).is_err());
    store.move_entry(trashed.as_bytes(),deleted.as_bytes()).unwrap();
    assert_eq!(store.resolve(deleted.as_bytes()).unwrap(),original);
    store.move_entry(deleted.as_bytes(),trashed.as_bytes()).unwrap();
    store.remove_path(trashed.as_bytes()).unwrap();
    assert!(store.resolve(trashed.as_bytes()).is_err());
    store.ensure_user_home(owner,b"SDK Developer").unwrap();
    assert!(store.resolve(deleted.as_bytes()).is_err());
    assert_eq!(store.sidebar_location(owner,home,4,None).unwrap().as_bytes(),pictures.as_bytes());
    let music=home.child(b"music").unwrap();
    assert_eq!(store.sidebar_location(owner,home,4,Some(music.as_bytes())).unwrap().as_bytes(),music.as_bytes());
    assert!(store.sidebar_location(second,home,4,Some(other_home.as_bytes())).is_err());
    assert!(store.sidebar_location(owner,home,4,Some(other_home.as_bytes())).is_err());
    // Trashing a desktop reference must retain its source and remain enumerable after remount.
    let desktop_link=home.child(b"desktop").unwrap().child(b"hello.c").unwrap();
    let source=home.child(b"documents").unwrap().child(b"hello.c").unwrap();
    let trash_root=home.child(b"trash").unwrap();
    let trash_link=trash_root.child(b"desktop").unwrap().child(b"hello.c").unwrap();
    let source_id=store.resolve(source.as_bytes()).unwrap();
    store.attach(desktop_link.as_bytes(),source_id).unwrap();
    store.move_entry(desktop_link.as_bytes(),trash_link.as_bytes()).unwrap();
    assert!(store.resolve(desktop_link.as_bytes()).is_err());
    assert_eq!(store.resolve(source.as_bytes()).unwrap(),source_id);
    assert!((0..256).map_while(|i|store.namespace_list_nth(trash_root.as_bytes(),i))
        .any(|entry| &entry.path[..entry.path_len as usize]==trash_link.as_bytes()));
    let motd=store.resolve(b"/System/motd").unwrap();store.write(motd,b"Welcome\nback").unwrap();
    drop(store);
    let mut store = ObjectStore::mount(disk, 0).unwrap();
    install_tree_access(&mut store, std::path::Path::new("runtime/install"));
    assert_eq!(store.resolve(trash_link.as_bytes()).unwrap(),source_id);
    assert!(store.resolve(desktop_link.as_bytes()).is_err());
    assert!((0..256).map_while(|i|store.namespace_list_nth(trash_root.as_bytes(),i))
        .any(|entry| &entry.path[..entry.path_len as usize]==trash_link.as_bytes()));
    store.move_entry(trash_link.as_bytes(),desktop_link.as_bytes()).unwrap();
    assert_eq!(store.resolve(desktop_link.as_bytes()).unwrap(),source_id);
    assert!(store.resolve(trash_link.as_bytes()).is_err());

    assert_eq!(store.sidebar_location(owner,home,4,None).unwrap().as_bytes(),music.as_bytes());
    let mut message=[0;12];let n=store.read(motd,None,&mut message).unwrap();assert_eq!(&message[..n],b"Welcome\nback");
    assert_eq!(store.resolve(b"/InfinitySDK").unwrap(), root);
    let mut bytes = [0; 16384];
    let original = store.resolve(example).unwrap();
    let length = store.read(original, None, &mut bytes).unwrap();
    assert_eq!(&bytes[..length], include_bytes!("../sdk/python/examples/generation_counter.py"));
    let length = store.read(copy, None, &mut bytes).unwrap();
    assert_eq!(&bytes[..length], b"print(42)\n");
    assert_eq!(store.metadata(owned_copy).unwrap().owner, owner);
    println!("PASS: immutable SDK namespace, two-user access, paged reads, editable copy and installed remount");
}

// ------------------------=
// FUNC: editable_ai_dictionaries
// DESC: Saves both installed AI JSON documents through the production editor adapter and verifies edits after remount.
// ------------------=
fn editable_ai_dictionaries() {
    let sectors = STORE_RELATIVE_LBA as usize + 32_768;
    let disk = MemoryDisk::new(sectors);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0x6d; 16]).unwrap();
    let owner = storage::object::ObjectId([1; 16]);
    for path in [b"/system/service-registry.json".as_slice(), b"/system/ai/instruction-mappings.json"] {
        let mut buffer = [0u8; 16 * 1024];
        let (length, revision) = editor_objects::load(&mut store, owner, path, &mut buffer).unwrap();
        assert!(length > 0 && length + 1 <= buffer.len());
        // Exercise an editable document at the shared limit, retaining one
        // editor terminator byte. JSON whitespace preserves every action.
        buffer[length..].fill(b' ');
        let edited = buffer[..buffer.len() - 1].to_vec();
        editor_objects::save(&mut store, owner, path, &edited, revision).unwrap();
        let oversized = vec![b' '; storage::object::MAX_CONTENT + 1];
        assert_eq!(editor_objects::save(&mut store, owner, path, &oversized, None),
            Err(ObjectError::InsufficientCapacity));
        store = ObjectStore::mount(disk.clone(), 0).unwrap();
        let (length, _) = editor_objects::load(&mut store, owner, path, &mut buffer).unwrap();
        assert_eq!(&buffer[..length], edited.as_slice());
        assert_eq!(editor_objects::save(&mut store, storage::object::ObjectId([0; 16]), path,
            &edited, None), Err(ObjectError::Unauthorized));
    }
}

// ------------------------=
// FUNC: hermes_persistence
// DESC: Exercises private JSON ownership, durable replacement and disk-only reload using native object storage.
// ------------------=
fn hermes_persistence(){
    let sectors=STORE_RELATIVE_LBA as usize+32_768;
    let disk=CountingDisk{
        inner:MemoryDisk::new(sectors),
        writes:Rc::new(Cell::new(0)),
        flushes:Rc::new(Cell::new(0)),
        reject_writes:Rc::new(Cell::new(false)),
    };
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[9;16]).unwrap();
    let owner=storage::object::ObjectId([1;16]);
    let document=hermes_profile::Document::new(owner.0,b"Alex",b"Infinity").unwrap();
    let home=store.ensure_user_home(owner,b"Alex Smith").unwrap();
    assert_eq!(home.as_bytes(),b"/home/Alex.Smith");
    let path=home.child(hermes_profile::FILE_NAME).unwrap();
    let id=store.create_owned_attached(b"@hermes-memory",ObjectType::Metadata,Space::System,
        document.bytes(),b"/System/hermes-memory1.json",owner).unwrap();
    store.migrate_hermes_home(owner,path.as_bytes()).unwrap();
    assert!(store.resolve(b"/System/hermes-memory1.json").is_err());
    assert_eq!(store.ensure_user_home(storage::object::ObjectId([2;16]),b"Alex Smith"),Err(ObjectError::NameConflict));
    let second=store.ensure_user_home(storage::object::ObjectId([2;16]),b"Other User").unwrap();
    let second_path=second.child(hermes_profile::FILE_NAME).unwrap();
    let second_doc=hermes_profile::Document::new([2;16],b"Other",b"Infinity").unwrap();
    let second_id=store.create_owned_attached(b"@hermes-memory",ObjectType::Metadata,Space::Personal,
        second_doc.bytes(),second_path.as_bytes(),storage::object::ObjectId([2;16])).unwrap();
    let mut out=[0;hermes_profile::MAX_BYTES];
    assert_eq!(store.read(id,None,&mut out),Err(ObjectError::Unauthorized));
    assert_eq!(store.attach(b"/home/memory-alias",id),Err(ObjectError::Unauthorized));
    assert_eq!(store.read_hermes_memory(id,storage::object::ObjectId([2;16]),&mut out),Err(ObjectError::Unauthorized));
    assert_eq!(store.read_hermes_memory(second_id,owner,&mut out),Err(ObjectError::Unauthorized));
    // The native editor is an owner-authorized adapter, not a generic checkpoint bypass.
    let (length, revision) = editor_objects::load(&mut store, owner, path.as_bytes(), &mut out).unwrap();
    assert_eq!(&out[..length], document.bytes());
    assert_eq!(revision, Some((id, store.current_version(id).unwrap())));
    assert_eq!(editor_objects::load(&mut store, owner, second_path.as_bytes(), &mut out), Err(ObjectError::Unauthorized));
    assert_eq!(editor_objects::load(&mut store, storage::object::ObjectId([0;16]), path.as_bytes(), &mut out), Err(ObjectError::Unauthorized));
    let editor_update = document.updated(owner.0, b"favorite_color", b"grey").unwrap();
    let revision = editor_objects::save(&mut store, owner, path.as_bytes(), editor_update.bytes(), revision).unwrap();
    let n = store.read_hermes_memory(id, owner, &mut out).unwrap();
    assert_eq!(&out[..n], editor_update.bytes());
    let unchanged = (store.generation(), disk.writes.get(), disk.flushes.get());
    for invalid in [b"{".as_slice(), second_doc.bytes()] {
        assert_eq!(editor_objects::save(&mut store, owner, path.as_bytes(), invalid, revision), Err(ObjectError::CorruptContent));
        assert_eq!((store.generation(), disk.writes.get(), disk.flushes.get()), unchanged);
    }
    assert_eq!(editor_objects::save(&mut store, storage::object::ObjectId([2;16]), path.as_bytes(), second_doc.bytes(), revision), Err(ObjectError::Unauthorized));
    // A voice update arriving while the editor is open cannot be erased by a stale save.
    let live_update = editor_update.updated(owner.0, b"preferences", b"Metric units").unwrap();
    store.replace_state(id, live_update.bytes()).unwrap();
    assert_eq!(editor_objects::save(&mut store, owner, path.as_bytes(), editor_update.bytes(), revision), Err(ObjectError::InvalidVersion));
    let (_, revision) = editor_objects::load(&mut store, owner, path.as_bytes(), &mut out).unwrap();
    disk.reject_writes.set(true);
    assert!(editor_objects::save(&mut store, owner, path.as_bytes(), editor_update.bytes(), revision).is_err());
    disk.reject_writes.set(false);
    let n = store.read_hermes_memory(id, owner, &mut out).unwrap();
    assert_eq!(&out[..n], live_update.bytes());
    // UTF-8 profile facts are losslessly editable through JSON escapes in the ASCII editor.
    let unicode = live_update.updated(owner.0, b"preferences", "Café 🌍".as_bytes()).unwrap();
    store.replace_state(id, unicode.bytes()).unwrap();
    let (n, revision) = editor_objects::load(&mut store, owner, path.as_bytes(), &mut out).unwrap();
    assert!(out[..n].is_ascii());
    let editor_copy = hermes_profile::Document::parse(&out[..n], owner.0).unwrap();
    let mut fact = [0; 128];
    let n = editor_copy.get(b"preferences", &mut fact).unwrap();
    assert_eq!(&fact[..n], "Café 🌍".as_bytes());
    editor_objects::save(&mut store, owner, path.as_bytes(), editor_copy.bytes(), revision).unwrap();
    let private = store.create_attached(b"@spatial-state", ObjectType::Metadata, Space::System, b"secret", b"/system/editor-test-private").unwrap();
    assert_eq!(editor_objects::load(&mut store, owner, b"/system/editor-test-private", &mut out), Err(ObjectError::Unauthorized));
    assert_eq!(editor_objects::save(&mut store, owner, b"/system/editor-test-private", b"edited", None), Err(ObjectError::Unauthorized));
    assert_eq!(store.read(private, None, &mut out), Err(ObjectError::Unauthorized));
    let ordinary = store.create_owned_attached(b"settings.json", ObjectType::Text, Space::Personal, b"{}", b"/home/Alex.Smith/settings.json", owner).unwrap();
    let (n, ordinary_revision) = editor_objects::load(&mut store, owner, b"/home/Alex.Smith/settings.json", &mut out).unwrap();
    assert_eq!((&out[..n], ordinary_revision), (b"{}".as_slice(), None));
    editor_objects::save(&mut store, owner, b"/home/Alex.Smith/settings.json", b"{\"enabled\":true}", None).unwrap();
    let n = store.read(ordinary, None, &mut out).unwrap();
    assert_eq!(&out[..n], b"{\"enabled\":true}");
    assert_eq!(store.read(id,None,&mut out),Err(ObjectError::Unauthorized));
    let generation=store.generation();
    let version=store.current_version(id).unwrap();
    let flushes=disk.flushes.get();
    let mut updated=hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",
        Some((b"preferences",b"Use metric units"))).unwrap();
    assert_eq!(store.generation(),generation+1);
    assert_eq!(store.current_version(id).unwrap(),version+1);
    assert_eq!(disk.flushes.get(),flushes+2);
    let state=(store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get());
    for _ in 0..3{
        let repeated=hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",
            Some((b"preferences",b"Use metric units"))).unwrap();
        assert_eq!(repeated.bytes(),updated.bytes());
        assert_eq!((store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get()),state);
    }
    for input in [b"My Favorite color is grey".as_slice(),b"Set time zone to CST"]{
        let hermes_profile::conversation::Action::Set(key,value)=hermes_profile::conversation::action(input,true)else{panic!("expected typed memory edit");};
        updated=hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",Some((key,value))).unwrap();
        let mut actual=[0;1024];
        let n=updated.get(key,&mut actual).unwrap();
        assert_eq!(&actual[..n],value);
    }
    let inconsistent=updated.updated(owner.0,b"interests",b"Hiking").unwrap()
        .updated(owner.0,b"dislikes",b"hiking").unwrap()
        .updated(owner.0,b"inferred_interests",b"Possibly gardening").unwrap();
    store.replace_state(id,inconsistent.bytes()).unwrap();
    let generation=store.generation();
    updated=hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",Some((b"interests",b"Hiking"))).unwrap();
    assert_eq!(updated.get(b"dislikes",&mut out),Ok(0));
    assert_eq!(updated.get(b"inferred_interests",&mut out),Ok(0));
    assert_eq!(store.generation(),generation+1);
    let state=(store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get());
    hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",Some((b"interests",b"Hiking"))).unwrap();
    assert_eq!((store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get()),state);
    // A failing changed write preserves the prior document, while an identical edit needs no writable disk.
    disk.reject_writes.set(true);
    hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",Some((b"interests",b"Hiking"))).unwrap();
    assert!(hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",Some((b"interests",b"Painting"))).is_err());
    disk.reject_writes.set(false);
    assert_eq!(store.generation(),state.0);
    let n=store.read_hermes_memory(id,owner,&mut out).unwrap();
    assert_eq!(&out[..n],updated.bytes());
    // Semantic corruption and a foreign owner inside JSON are rejected before any idempotence decision.
    for corrupt in [b"{".as_slice(),second_doc.bytes()]{
        store.replace_state(id,corrupt).unwrap();
        let state=(store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get());
        assert_eq!(hermes_memory_store::load_or_edit(&mut store,owner.0,b"Alex Smith",b"Infinity",
            Some((b"interests",b"Hiking"))).err(),Some(ObjectError::CorruptContent));
        assert_eq!((store.generation(),store.current_version(id).unwrap(),disk.writes.get(),disk.flushes.get()),state);
    }
    store.replace_state(id,updated.bytes()).unwrap();
    let state=(store.generation(),disk.writes.get(),disk.flushes.get());
    assert_eq!(hermes_memory_store::load_or_edit(&mut store,[0;16],b"Alex Smith",b"Infinity",None).err(),Some(ObjectError::Unauthorized));
    assert_eq!((store.generation(),disk.writes.get(),disk.flushes.get()),state);
    let unchanged=hermes_memory_store::load_or_edit(&mut store,[2;16],b"Other User",b"Infinity",None).unwrap();
    assert_eq!(unchanged.bytes(),second_doc.bytes());
    drop(store);
    let mut installed=ObjectStore::mount(disk,0).unwrap();
    assert_eq!(installed.resolve(path.as_bytes()).unwrap(),id);
    let n=installed.read_hermes_memory(id,owner,&mut out).unwrap();
    assert_eq!(&out[..n],updated.bytes());
    assert!(hermes_profile::Document::parse(&out[..n],owner.0).is_ok());
}

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use storage::{
    object::{
        crc32, ContentType, ObjectCapabilityPolicy, ObjectCreateRequest, ObjectError,
        ObjectMetadataUpdateRequest, ObjectOperation, ObjectQueryRequest, ObjectRef, ObjectService,
        ObjectStore, ObjectType, RelationshipAttachRequest, RelationshipDetachRequest,
        RelationshipType, Space, BANK_A, BANK_B, FORMAT_VERSION, ROOT_A, ROOT_B,
        STORE_RELATIVE_LBA,
    },
    BlockDevice, DateTimeConfiguration,
};

#[derive(Clone)]
struct MemoryDisk(Rc<RefCell<Vec<[u8; 512]>>>, Rc<Cell<Option<u64>>>);

#[derive(Clone)]
struct CountingDisk {
    inner:MemoryDisk,
    writes:Rc<Cell<usize>>,
    flushes:Rc<Cell<usize>>,
    reject_writes:Rc<Cell<bool>>,
}
impl BlockDevice for CountingDisk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Exposes the underlying test disk geometry.
    // ------------------=
    fn block_count(&self)->u64{self.inner.block_count()}
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads persistent sectors without altering write or flush counts.
    // ------------------=
    fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool{self.inner.read_sector(lba,out)}
    // ------------------------=
    // FUNC: write_sector
    // DESC: Counts attempted writes and supports deterministic persistence failure.
    // ------------------=
    fn write_sector(&mut self,lba:u64,input:&[u8;512])->bool{
        self.writes.set(self.writes.get()+1);
        !self.reject_writes.get()&&self.inner.write_sector(lba,input)
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Counts durable boundaries exercised by the shared memory transaction.
    // ------------------=
    fn flush(&mut self)->bool{
        self.flushes.set(self.flushes.get()+1);
        self.inner.flush()
    }
}

#[derive(Clone)]
struct SparseDisk {
    sectors: u64,
    bytes: Rc<RefCell<std::collections::BTreeMap<u64, [u8; 512]>>>,
}
impl BlockDevice for SparseDisk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Exposes large install geometry without allocating every empty fixture sector.
    // ------------------=
    fn block_count(&self) -> u64 { self.sectors }
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads durable fixture bytes, with never-written valid sectors returning zeroes.
    // ------------------=
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> bool {
        if lba >= self.sectors { return false; }
        *out = self.bytes.borrow().get(&lba).copied().unwrap_or([0; 512]); true
    }
    // ------------------------=
    // FUNC: write_sector
    // DESC: Persists only in-range sectors through the production block-device contract.
    // ------------------=
    fn write_sector(&mut self, lba: u64, input: &[u8; 512]) -> bool {
        if lba >= self.sectors { return false; }
        self.bytes.borrow_mut().insert(lba, *input); true
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Completes synchronous sparse fixture writes.
    // ------------------=
    fn flush(&mut self) -> bool { true }
}
impl MemoryDisk {
    // ------------------------=
    // FUNC: new
    // DESC: Creates and initializes a new instance.
    // ------------------=
    fn new(sectors: usize) -> Self {
        Self(Rc::new(RefCell::new(vec![[0; 512]; sectors])), Rc::new(Cell::new(None)))
    }
    // ------------------------=
    // FUNC: flip
    // DESC: Implements the flip operation.
    // ------------------=
    fn flip(&self, lba: usize, offset: usize) {
        self.0.borrow_mut()[lba][offset] ^= 0x5a;
    }
    // ------------------------=
    // FUNC: table_sector
    // DESC: Locates a format-10 metadata table sector for targeted corruption checks.
    // ------------------=
    fn table_sector(&self, bank:u64, offset:u64)->usize {
        let header=self.0.borrow()[(STORE_RELATIVE_LBA+bank) as usize];
        metadata_fixture::table_sector(&header,STORE_RELATIVE_LBA,bank,offset) as usize
    }
    // ------------------------=
    // FUNC: legacy_fixture
    // DESC: Encodes current fixture tables at their genuine legacy coordinates before testing upgrade and crash recovery.
    // ------------------=
    fn legacy_fixture(&self, version:u32) {
        for bank in [BANK_A,BANK_B] {
            if self.0.borrow()[(STORE_RELATIVE_LBA+bank) as usize][..8]!=*b"INFOSTAT" {continue;}
            for i in 0..13 {let row=self.0.borrow()[self.table_sector(bank,i)];let offset=if i<6{5+i}else{25+i-6};self.0.borrow_mut()[(STORE_RELATIVE_LBA+bank+offset)as usize]=row;}
            for i in 0..8 {let row=self.0.borrow()[self.table_sector(bank,32+i)];let offset=if i<4{bank+11+i}else{72+if bank==BANK_A{0}else{4}+i-4};self.0.borrow_mut()[(STORE_RELATIVE_LBA+offset)as usize]=row;}
            for i in 0..11 {let row=self.0.borrow()[self.table_sector(bank,48+i)];let offset=if i<8{bank+15+i}else{2+if bank==BANK_A{0}else{3}+i-8};self.0.borrow_mut()[(STORE_RELATIVE_LBA+offset)as usize]=row;}
        }
        for sector in 0..80 {let at=STORE_RELATIVE_LBA as usize+sector;if self.0.borrow()[at][..4]==*b"INFO"{self.set_version_and_rechecksum(at,version);}}
    }
    // ------------------------=
    // FUNC: set_version_and_rechecksum
    // DESC: Writes or updates set version and rechecksum data.
    // ------------------=
    fn set_version_and_rechecksum(&self, lba: usize, version: u32) {
        let mut disk = self.0.borrow_mut();
        let s = &mut disk[lba];
        s[8..12].copy_from_slice(&version.to_le_bytes());
        s[508..512].fill(0);
        let sum = crc32(s);
        s[508..512].copy_from_slice(&sum.to_le_bytes());
    }
}
impl BlockDevice for MemoryDisk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Implements the block count operation.
    // ------------------=
    fn block_count(&self) -> u64 {
        self.0.borrow().len() as u64
    }
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads read sector data.
    // ------------------=
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> bool {
        let disk = self.0.borrow();
        let Some(s) = disk.get(lba as usize) else {
            return false;
        };
        *out = *s;
        self.1.set(Some(lba));
        true
    }
    // ------------------------=
    // FUNC: write_sector
    // DESC: Writes or updates write sector data.
    // ------------------=
    fn write_sector(&mut self, lba: u64, input: &[u8; 512]) -> bool {
        let mut disk = self.0.borrow_mut();
        let Some(s) = disk.get_mut(lba as usize) else {
            return false;
        };
        *s = *input;
        true
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Implements the flush operation.
    // ------------------=
    fn flush(&mut self) -> bool {
        true
    }
}

// ------------------------=
// FUNC: editor_documents_recovery
// DESC: Verifies saved document identity, collision-safe recovery, idempotence, and durable bytes after remount.
// ------------------=
fn editor_documents_recovery(sectors: usize) {
    let disk = MemoryDisk::new(sectors);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0x92;16]).unwrap();
    let legacy = b"/personal/documents/helloworld.txt";
    let canonical = b"/home/default/documents/helloworld.txt";
    let original = store.create_attached(b"helloworld.txt", ObjectType::Text, Space::Personal, b"hello world", legacy).unwrap();
    assert_eq!(store.recover_editor_documents().unwrap(), 1);
    assert_eq!(store.resolve(canonical).unwrap(), original);
    assert!(store.resolve(legacy).is_err());
    let version = store.generation();
    assert_eq!(store.recover_editor_documents().unwrap(), 0);
    assert_eq!(store.generation(), version);
    // A distinct older file with the same name must survive alongside the canonical file.
    let conflicting = store.create_attached(b"helloworld.txt", ObjectType::Text, Space::Personal, b"older text", legacy).unwrap();
    assert_eq!(store.recover_editor_documents().unwrap(), 1);
    assert_eq!(store.resolve(canonical).unwrap(), original);
    assert_eq!(store.recover_editor_documents().unwrap(), 0);
    let long_name = [b'x';63];
    let mut long_legacy = b"/personal/documents/".to_vec();
    long_legacy.extend_from_slice(&long_name);
    let mut long_canonical = b"/home/default/documents/".to_vec();
    long_canonical.extend_from_slice(&long_name);
    let long_original = store.create_attached(b"long-original", ObjectType::Text, Space::Personal, b"keep", &long_canonical).unwrap();
    store.create_attached(b"long-legacy", ObjectType::Text, Space::Personal, b"recover", &long_legacy).unwrap();
    assert_eq!(store.recover_editor_documents().unwrap(), 1);
    assert_eq!(store.resolve(&long_canonical).unwrap(), long_original);
    assert!(store.resolve(&long_legacy).is_err());
    drop(store);
    let mut store = ObjectStore::mount(disk, 0).unwrap();
    let mut ids = Vec::new();
    for index in 0..256 {
        let Some(entry) = store.namespace_list_nth(storage::object::DOCUMENTS_PATH, index) else { break; };
        if entry.path_len as usize > storage::object::DOCUMENTS_PATH.len() { ids.push(entry.object.id); }
    }
    assert!(ids.contains(&original) && ids.contains(&conflicting));
    let mut bytes = [0;32];
    assert_eq!(store.read(original, None, &mut bytes).unwrap(), 11);
    assert_eq!(&bytes[..11], b"hello world");
    assert_eq!(store.read(conflicting, None, &mut bytes).unwrap(), 10);
    assert_eq!(&bytes[..10], b"older text");
}

// ------------------------=
// FUNC: hello_document_provisioning
// DESC: Verifies the fresh-store C document is discoverable, typed as editable text, and preserves saved changes across remounts.
// ------------------=
fn hello_document_provisioning(sectors: usize) {
    let disk = MemoryDisk::new(sectors);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0x93;16]).unwrap();
    let owner=storage::object::ObjectId([0x71;16]);
    store.ensure_user_home(owner,b"SDK Developer").unwrap();
    assert!(store.resolve(b"/home/default/documents/hello.c").is_err());
    let id = store.resolve(b"/home/SDK.Developer/documents/hello.c").unwrap();
    let metadata = store.metadata(id).unwrap();
    assert_eq!(metadata.kind, ObjectType::Text);
    assert_eq!(metadata.content_type, ContentType::Utf8Text);
    assert_eq!(metadata.space, Space::Personal);
    let listed = (0..32).filter_map(|index|
        store.namespace_list_nth(b"/home/SDK.Developer/documents", index)
    ).any(|entry| entry.object.id == id);
    assert!(listed);
    let mut bytes = [0u8;1024];
    let len = store.read(id, None, &mut bytes).unwrap();
    assert_eq!(&bytes[..len], include_bytes!("../sdk/c/examples/hello.c"));
    let edited = b"int main(void) { return 23; }\n";
    let version = store.write(id, edited).unwrap();
    let owner=storage::object::ObjectId([0x71;16]);
    let generated=store.create_owned_attached(b"calculator.c",ObjectType::Text,Space::Personal,edited,
        b"/home/SDK.Developer/documents/calculator.c",owner).unwrap();
    assert_eq!(store.create_owned_attached(b"calculator.c",ObjectType::Text,Space::Personal,b"replacement",
        b"/home/SDK.Developer/documents/calculator.c",owner),Err(ObjectError::NameConflict));
    drop(store);
    let mut store = ObjectStore::mount(disk, 0).unwrap();
    assert_eq!(store.metadata(generated).unwrap().owner,owner);
    assert_eq!(store.resolve(b"/home/SDK.Developer/documents/calculator.c").unwrap(),generated);
    let length=store.read(generated,None,&mut bytes).unwrap();assert_eq!(&bytes[..length],edited);
    assert_eq!(store.resolve(b"/home/SDK.Developer/documents/hello.c").unwrap(), id);
    assert_eq!(store.metadata(id).unwrap().current_version, version);
    let len = store.read(id, None, &mut bytes).unwrap();
    assert_eq!(&bytes[..len], edited);
}

#[derive(Clone)]
struct FailingDisk {
    inner: MemoryDisk,
    remaining: Rc<Cell<Option<usize>>>,
}
impl FailingDisk {
    fn new(inner: MemoryDisk) -> Self {
        Self {
            inner,
            remaining: Rc::new(Cell::new(None)),
        }
    }
    // ------------------------=
    // FUNC: arm
    // DESC: Implements the arm operation.
    // ------------------=
    fn arm(&self, writes: usize) {
        self.remaining.set(Some(writes))
    }
    fn disarm(&self) {
        self.remaining.set(None)
    }
}
impl BlockDevice for FailingDisk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Implements the block count operation.
    // ------------------=
    fn block_count(&self) -> u64 {
        self.inner.block_count()
    }
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads read sector data.
    // ------------------=
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> bool {
        self.inner.read_sector(lba, out)
    }
    // ------------------------=
    // FUNC: write_sector
    // DESC: Writes or updates write sector data.
    // ------------------=
    fn write_sector(&mut self, lba: u64, input: &[u8; 512]) -> bool {
        if let Some(left) = self.remaining.get() {
            if left == 0 {
                return false;
            }
            self.remaining.set(Some(left - 1));
        }
        self.inner.write_sector(lba, input)
    }
    // ------------------------=
    // FUNC: flush
    // DESC: Implements the flush operation.
    // ------------------=
    fn flush(&mut self) -> bool {
        true
    }
}
// ------------------------=
// FUNC: clock_persistence
// DESC: Verifies fresh-install format, legacy compatibility, atomic failure preservation and restart-safe clock updates.
// ------------------=
fn clock_persistence() {
    let sectors = STORE_RELATIVE_LBA as usize + 32_768;
    let disk = CountingDisk { inner: MemoryDisk::new(sectors), writes: Rc::new(Cell::new(0)),
        flushes: Rc::new(Cell::new(0)), reject_writes: Rc::new(Cell::new(false)) };
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0x29; 16]).unwrap();
    let mut config = DateTimeConfiguration { year: 2026, month: 10, day: 20, hour: 15, minute: 30,
        second: 0, time_zone_id: 6, utc_offset_minutes: 0 };
    let id = store.install_date_time_configuration(config).unwrap();
    let mut bytes = [0; 32];
    assert_eq!(store.read(id, None, &mut bytes).unwrap(), 32);
    assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 2);
    assert_eq!(store.clock_correction(), Some(0));
    config.utc_offset_minutes = -360; config.time_zone_id = 3; config.hour = 9;
    store.update_clock_configuration(config, 120).unwrap();
    let state = (store.generation(), disk.writes.get(), disk.flushes.get());
    store.update_clock_configuration(config, 120).unwrap();
    assert_eq!((store.generation(), disk.writes.get(), disk.flushes.get()), state);
    disk.reject_writes.set(true);
    assert!(store.update_clock_configuration(config, 300).is_err());
    disk.reject_writes.set(false);
    drop(store);
    let mut reopened = ObjectStore::mount(disk.clone(), 0).unwrap();
    assert_eq!(reopened.date_time_configuration(), Some(config));
    assert_eq!(reopened.clock_correction(), Some(120));
    // An actual v1 binary record is upgraded without interpreting its reserved tail.
    reopened.read(id, None, &mut bytes).unwrap(); bytes[8..10].copy_from_slice(&1u16.to_le_bytes());
    bytes[24..].fill(0xaa); reopened.write(id, &bytes).unwrap();
    assert_eq!(reopened.clock_correction(), Some(0));
    reopened.update_clock_configuration(config, -60).unwrap(); drop(reopened);
    let mut reopened = ObjectStore::mount(disk, 0).unwrap();
    assert_eq!(reopened.clock_correction(), Some(-60));
    config.utc_offset_minutes = 900;
    assert_eq!(reopened.update_clock_configuration(config, 0), Err(ObjectError::InvalidObject));
    assert_eq!(reopened.clock_correction(), Some(-60));
}

struct Deny;
impl ObjectCapabilityPolicy for Deny {
    fn authorize(&self, _: ObjectOperation, _: Option<ObjectRef>) -> bool {
        false
    }
}

// ------------------------=
// FUNC: private_identity_state
// DESC: Verifies identity secrecy, immutable namespace access, trusted loading and cold-mount persistence.
// ------------------=
fn private_identity_state(sectors: usize) {
    use storage::object::{ObjectId, ObjectRef, ObjectReadRequest, ObjectMetadataUpdateRequest, ContentType};
    let disk = MemoryDisk::new(sectors);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0xa9; 16]).unwrap();
    let path = b"/system/identity/state";
    let id = store.resolve(path).unwrap();
    let mut state = [0xa7u8; 4096];
    state[..8].copy_from_slice(b"INFIDN1\0");
    store.checkpoint_identity(&state, None).unwrap();
    assert!(store.runtime_bootstrap_valid());
    let mut out = [0u8; 4096];
    assert_eq!(store.read_identity_state(id, &mut out), Ok(state.len()));
    assert_eq!(out, state);
    let generation = store.generation();
    let version = store.current_version(id).unwrap();
    for historical in [None, Some(version)] {
        assert_eq!(store.read(id, historical, &mut out), Err(ObjectError::Unauthorized));
    }
    assert_eq!(store.write(id, b"overwrite"), Err(ObjectError::Unauthorized));
    assert_eq!(store.restore(id, version), Err(ObjectError::Unauthorized));
    assert_eq!(store.remove(id), Err(ObjectError::Unauthorized));
    assert_eq!(store.remove_path(path), Err(ObjectError::Unauthorized));
    assert_eq!(store.destroy_explicit(id, true), Err(ObjectError::Unauthorized));
    assert_eq!(store.delete_namespace(path), Err(ObjectError::Unauthorized));
    assert_eq!(store.detach(path), Err(ObjectError::Unauthorized));
    assert_eq!(store.attach(b"/home/default/identity-alias", id), Err(ObjectError::Unauthorized));
    assert_eq!(store.move_entry(path, b"/home/default/moved-identity"), Err(ObjectError::Unauthorized));
    assert_eq!(store.move_entry(b"/system", b"/moved-system"), Err(ObjectError::Unauthorized));
    assert_eq!(store.copy_attached(id, b"/home/default/identity-copy"), Err(ObjectError::Unauthorized));
    assert_eq!(store.copy_path_attached(path, b"/home/default/identity-copy"), Err(ObjectError::Unauthorized));
    assert_eq!(store.update_metadata(ObjectMetadataUpdateRequest {
        object: ObjectRef { id }, owner: ObjectId([9; 16]), content_type: ContentType::Utf8Text,
        flags: 0, tags: b"public",
    }), Err(ObjectError::Unauthorized));
    let request = ObjectReadRequest { object: ObjectRef { id }, version: None, offset: 0, length: 0 };
    assert_eq!(ObjectService::new(&mut store, &SdkReader).read(request, &mut out).err(), Some(ObjectError::Unauthorized));
    let mut object_alias = b"/objects/".to_vec();
    for byte in id.0 { object_alias.extend_from_slice(format!("{byte:02x}").as_bytes()); }
    let alias_id = store.resolve(&object_alias).unwrap();
    assert_eq!(alias_id, id);
    assert_eq!(store.read(alias_id, None, &mut out), Err(ObjectError::Unauthorized));
    assert_eq!(store.generation(), generation);
    assert_eq!(store.resolve(path), Ok(id));
    assert!(store.resolve(b"/home/default/identity-copy").is_err());
    assert_eq!(store.read_identity_state(id, &mut out), Ok(state.len()));
    assert_eq!(out, state);

    // Matching only one or two metadata attributes cannot enter the trusted reader.
    for (name, kind, space) in [
        (b"wrong-name".as_slice(), ObjectType::IdentityData, Space::System),
        (b"identity-state".as_slice(), ObjectType::Blob, Space::System),
        (b"identity-state".as_slice(), ObjectType::IdentityData, Space::Personal),
    ] {
        let ordinary = store.create(name, kind, space, b"ordinary").unwrap();
        assert_eq!(store.read_identity_state(ordinary, &mut out), Err(ObjectError::Unauthorized));
        assert_eq!(store.read(ordinary, None, &mut out), Ok(8));
        store.write(ordinary, b"updated").unwrap();
    }
    state[16] ^= 1;
    store.checkpoint_identity(&state, None).unwrap();
    drop(store);
    let mut reopened = ObjectStore::mount(disk, 0).unwrap();
    assert!(reopened.runtime_bootstrap_valid());
    assert_eq!(reopened.resolve(path), Ok(id));
    assert_eq!(reopened.read_identity_state(id, &mut out), Ok(state.len()));
    assert_eq!(out, state);
    assert_eq!(reopened.read(id, None, &mut out), Err(ObjectError::Unauthorized));
}

// ------------------------=
// FUNC: disk_inspector
// DESC: Checks GPT extent sizes and FAT file listings against independently constructed sectors; inspection must never mutate any of them.
// ------------------=
fn disk_inspector() {
    let sectors=STORE_RELATIVE_LBA+32768;
    let disk=SparseDisk {sectors,bytes:Default::default()};
    let mut store=ObjectStore::format(disk.clone(),0,sectors,[0x48;16]).unwrap();
    let mut header=[0u8;512];header[..8].copy_from_slice(b"EFI PART");
    header[12..16].copy_from_slice(&92u32.to_le_bytes());
    header[24..32].copy_from_slice(&1u64.to_le_bytes());
    header[32..40].copy_from_slice(&(sectors-1).to_le_bytes());
    header[56..72].fill(0x47);header[72..80].copy_from_slice(&2u64.to_le_bytes());
    header[80..84].copy_from_slice(&4u32.to_le_bytes());header[84..88].copy_from_slice(&128u32.to_le_bytes());
    let mut table=[0u8;512];table[..16].fill(1);table[16..32].fill(2);
    table[32..40].copy_from_slice(&2048u64.to_le_bytes());
    table[40..48].copy_from_slice(&10239u64.to_le_bytes());
    for (dst,c) in table[56..62].chunks_exact_mut(2).zip(b"EFI"){dst[0]=*c;}
    header[88..92].copy_from_slice(&storage::object::crc32(&table).to_le_bytes());
    let crc=storage::object::crc32(&header[..92]);header[16..20].copy_from_slice(&crc.to_le_bytes());
    let mut boot=[0;512];boot[510..].copy_from_slice(&[0x55,0xaa]);boot[11..13].copy_from_slice(&512u16.to_le_bytes());
    boot[13]=1;boot[14]=1;boot[16]=1;boot[17]=16;boot[19..21].copy_from_slice(&8192u16.to_le_bytes());
    boot[22]=32;
    let mut directory=[0;512];directory[..11].copy_from_slice(b"BOOT    EFI");directory[11]=32;
    directory[28..32].copy_from_slice(&4321u32.to_le_bytes());
    for (lba,sector) in [(1,header),(2,table),(2048,boot),(2081,directory)]{disk.bytes.borrow_mut().insert(lba,sector);}
    let initial=disk.bytes.borrow().clone();
    let mut rows=vec![];
    assert_eq!(store.visit_partitions(|name,first,size,mount|rows.push((name.to_vec(),first,size,mount))).unwrap(),sectors*512);
    assert_eq!(rows,vec![(b"EFI".to_vec(),2048,8192*512,false)]);
    let mut files=vec![];
    store.visit_partition_files(rows[0].1,rows[0].2,|path,size|files.push((path.to_vec(),size))).unwrap();
    assert_eq!(files,vec![(b"/BOOT.EFI".to_vec(),4321)]);
    assert_eq!(&initial,&*disk.bytes.borrow());
    disk.bytes.borrow_mut().get_mut(&2).unwrap()[0]^=1;
    assert_eq!(store.visit_partitions(|_,_,_,_|{}), Err(ObjectError::ChecksumMismatch));
    assert!(store.visit_partition_files(sectors-1,8192*512,|_,_|panic!()).is_err());
}
// ------------------------=
// FUNC: editable_prompt_context
// DESC: Exercises installed defaults, authenticated edits, invalid saves, remount and upgrade seeding.
// ------------------=
fn editable_prompt_context() {
    use storage::object::{DEFAULT_PROMPT_CONTEXT, PROMPT_CONTEXT_PATH, ObjectId};
    let sectors = STORE_RELATIVE_LBA as usize + 32768;
    let disk = MemoryDisk::new(sectors);
    let owner = ObjectId([17; 16]);
    let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, owner.0).unwrap();
    let mut bytes = [0; 1536];
    let (n, _) = editor_objects::load(&mut store, owner, PROMPT_CONTEXT_PATH, &mut bytes).unwrap();
    assert_eq!(&bytes[..n], DEFAULT_PROMPT_CONTEXT);
    assert!(hermes_profile::prompt_preferences(&bytes[..n]).is_ok());
    let edited = br#"["Use metric units."]"#;
    editor_objects::save(&mut store, owner, PROMPT_CONTEXT_PATH, edited, None).unwrap();
    for invalid in [b"[42]".as_slice(), b"[\"unfinished", b"[] false", &[32; 1537]] {
        assert!(editor_objects::save(&mut store, owner, PROMPT_CONTEXT_PATH, invalid, None).is_err());
    }
    let previous = b"/System/prompt-context.json";
    let original = store.resolve(PROMPT_CONTEXT_PATH).unwrap();
    store.move_entry(PROMPT_CONTEXT_PATH, previous).unwrap();
    drop(store);
    let mut store = ObjectStore::mount(disk, 0).unwrap();
    let id = store.ensure_prompt_context().unwrap();
    assert_eq!(id, original);
    assert_eq!(store.ensure_prompt_context().unwrap(), original);
    assert!(store.resolve(previous).is_err());
    let n = store.read(id, None, &mut bytes).unwrap();
    assert_eq!(hermes_profile::prompt_preferences(&bytes[..n]).unwrap().as_bytes(), edited);
    editor_objects::save(&mut store, owner, PROMPT_CONTEXT_PATH, b"[]", None).unwrap();
    store.remove_path(PROMPT_CONTEXT_PATH).unwrap();
    let id = store.ensure_prompt_context().unwrap();
    let n = store.read(id, None, &mut bytes).unwrap();
    assert_eq!(&bytes[..n], DEFAULT_PROMPT_CONTEXT);
}

// ------------------------=
// FUNC: main
// DESC: Runs the program entry point.
// ------------------=
fn main() {
    editable_prompt_context();
    if std::env::args().any(|arg| arg == "--prompt-context-only") { return; }
    if std::env::args().any(|arg| arg == "--sdk-only") { sdk_package_access(); return; }
    audio_pipeline_logs();
    if std::env::args().any(|arg|arg=="--audio-log-only") { return; }
    disk_inspector();
    if std::env::args().any(|arg|arg=="--disk-only") { return; }
    if std::env::args().any(|arg| arg == "--identity-state-only") {
        private_identity_state(STORE_RELATIVE_LBA as usize + 32_768);
        return;
    }
    sdk_package_access();
    editable_ai_dictionaries();
    if std::env::args().any(|arg|arg=="--clock-only"){clock_persistence();return;}
    if std::env::args().any(|arg|arg=="--hermes-memory-only"){hermes_persistence();return;}
    if std::env::args().any(|arg|arg=="--generated-apps-only") {
        private_generated_app_catalog(STORE_RELATIVE_LBA as usize + 32_768);return;
    }
    if std::env::args().any(|arg|arg=="--namespace-expansion-only") {
        namespace_expansion();return;
    }
    if std::env::args().any(|arg| arg == "--large-kernel-only") {
        large_kernel_store_mount();
        legacy_store_mount(STORE_RELATIVE_LBA as usize + 32_768);
        return;
    }
    let test_sectors = STORE_RELATIVE_LBA as usize + 32_768;
    private_identity_state(test_sectors);
    clock_persistence();
    hermes_persistence();
    namespace_expansion();
    download_transaction(test_sectors);
    owned_image_download(test_sectors);
    private_spatial_checkpoint(test_sectors);
    private_browser_favorites(test_sectors);
    private_font_preferences(test_sectors);
    private_editor_preferences(test_sectors);
    private_generated_app_catalog(test_sectors);
    private_browser_settings(test_sectors);
    legacy_store_mount(test_sectors);
    large_kernel_store_mount();
    checkpoint_replacement(test_sectors);
    editor_documents_recovery(test_sectors);
    hello_document_provisioning(test_sectors);
    let disk = MemoryDisk::new(test_sectors);
    let seed = [0x41; 16];
    let mut completed_stages = Vec::new();
    let mut store = ObjectStore::format_with_progress(disk.clone(), 0, test_sectors as u64, seed,
        &mut |stage, _| completed_stages.push(stage)).expect("format");
    assert_eq!(completed_stages, [56, 57, 59, 60, 62, 64, 65, 66]);
    assert!(completed_stages.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(store.runtime_bootstrap_valid());
    let mapping=store.resolve(b"/system/ai/instruction-mappings.json").expect("AI instruction mapping");
    let registry = store.resolve(b"/system/service-registry.json").unwrap();
    let mut registry_bytes = [0u8; 16*1024];
    let registry_length = store.read(registry, None, &mut registry_bytes).unwrap();
    assert_eq!(&registry_bytes[..registry_length], include_bytes!("../system/ai/service-registry.json"));
    let mut mapping_bytes=[0u8;32*1024];
    let mapping_length=store.read(mapping,None,&mut mapping_bytes).unwrap();
    assert_eq!(&mapping_bytes[..mapping_length],include_bytes!("../system/ai/instruction-mappings.json"));
    store.write(mapping,b"user-edited mapping").unwrap();
    assert_eq!(store.ensure_ai_instruction_mapping().unwrap(),mapping);
    let preserved=store.read(mapping,None,&mut mapping_bytes).unwrap();
    assert_eq!(&mapping_bytes[..preserved],b"user-edited mapping");
    store.remove_path(b"/system/service-registry.json").unwrap();
    assert_eq!(store.ensure_ai_instruction_mapping().unwrap(), mapping);
    assert!(store.resolve(b"/system/service-registry.json").is_ok());
    // Release the alias after testing migration, retaining this fixture's namespace budget.
    store.remove_path(b"/system/service-registry.json").unwrap();
    // This fixture exercises all five free namespace slots. The independent
    // provisioning test above verifies the sample; delete it here as a user
    // may do, retaining the same namespace budget for the lifecycle tests.
    assert!(store.resolve(b"/home/default/documents/hello.c").is_err());
    assert!(store.resolve(b"/home/default/documents").is_ok());
    let documents = store
        .resolve(b"/home/default/documents")
        .expect("documents reference");
    store
        .attach(b"/home/default/desktop/documents", documents)
        .expect("desktop reference");
    let id = store
        .create(
            b"hello",
            ObjectType::Text,
            Space::Personal,
            b"Hello Infinity",
        )
        .expect("create");
    store
        .attach(b"/home/default/documents/hello", id)
        .expect("attach");
    assert_eq!(store.write(id, b"Version 2").unwrap(), 2);
    assert_eq!(store.write(id, b"Version 3").unwrap(), 3);
    store
        .attach(b"/home/default/archive/hello", id)
        .expect("second reference");
    store
        .move_entry(
            b"/home/default/documents/hello",
            b"/home/default/projects/hello",
        )
        .expect("move");
    assert_eq!(
        store.resolve(b"/home/default/documents/hello"),
        Err(ObjectError::NamespaceNotFound)
    );
    assert_eq!(store.resolve(b"/home/default/projects/hello").unwrap(), id);
    assert_eq!(store.resolve(b"/home/default/archive/hello").unwrap(), id);
    assert_eq!(store.namespace_refs(id), 2);
    assert_eq!(store.history_count(id), 3);

    let owner = store
        .create(b"owner", ObjectType::Metadata, Space::System, b"identity")
        .unwrap();
    store
        .update_metadata(ObjectMetadataUpdateRequest {
            object: ObjectRef { id },
            owner,
            content_type: ContentType::Utf8Text,
            tags: b"welcome",
            flags: 0x21,
        })
        .unwrap();
    let metadata = store.metadata(id).unwrap();
    assert_eq!(metadata.owner, owner);
    assert_eq!(metadata.tags_len, 7);
    assert_eq!(&metadata.tags[..7], b"welcome");
    assert_eq!(metadata.flags, 0x21);
    store
        .relationship_attach(RelationshipAttachRequest {
            source: ObjectRef { id },
            kind: RelationshipType::GeneratedBy,
            target: ObjectRef { id: owner },
            flags: 7,
        })
        .unwrap();
    let relation = store.relationship_nth(id, 0).unwrap();
    assert_eq!(relation.target.id, owner);
    assert_eq!(relation.kind, RelationshipType::GeneratedBy);
    assert_eq!(relation.flags, 7);
    let query = ObjectQueryRequest {
        kind: Some(ObjectType::Text),
        space: Some(Space::Personal),
        include_tombstones: false,
    };
    let matches: Vec<_> = (0..52).filter_map(|index| store.query_nth(query, index))
        .map(|entry| entry.object.id).collect();
    assert!(matches.contains(&id));

    let large = [0xA5u8; 9000];
    let large_id = store
        .create(b"large", ObjectType::Blob, Space::Applications, &large)
        .unwrap();
    let mut large_out = [0u8; 9000];
    assert_eq!(
        store.read(large_id, None, &mut large_out).unwrap(),
        large.len()
    );
    assert_eq!(large_out, large);
    assert_eq!(store.usage_by_space(Space::Applications), 3);
    assert!(store.usage_by_space(Space::Personal) >= 3);
    assert!(store.usage_by_space(Space::System) >= 2);
    assert_eq!(store.usage_by_space(Space::Recovery), 1);

    let used_before = store.usage_blocks();
    let generation_before = store.generation();
    assert_eq!(
        store.create_attached(
            b"rejected",
            ObjectType::Text,
            Space::Personal,
            b"must roll back",
            b"/home"
        ),
        Err(ObjectError::NameConflict)
    );
    assert_eq!(store.usage_blocks(), used_before);
    assert_eq!(store.generation(), generation_before);

    let disposable = store
        .create_attached(
            b"disposable",
            ObjectType::Text,
            Space::Personal,
            b"temporary",
            b"/home/default/documents/disposable",
        )
        .unwrap();
    store
        .attach(b"/home/default/archive/disposable", disposable)
        .unwrap();
    assert_eq!(
        store
            .remove_path(b"/home/default/documents/disposable")
            .unwrap(),
        disposable
    );
    assert!(store.object_exists(disposable));
    assert_eq!(store.namespace_refs(disposable), 1);
    assert_eq!(
        store
            .remove_path(b"/home/default/archive/disposable")
            .unwrap(),
        disposable
    );
    assert!(!store.object_exists(disposable));
    // Reclaim the deleted fixture before creating the later garbage-collection
    // case. CORE System Generation components intentionally consume most of the
    // compact bootstrap catalog, so tests must respect the same bounded capacity.
    assert!(store.collect().unwrap() >= 1);
    let generation = store.generation();
    drop(store);

    let mut rebooted = ObjectStore::mount(disk.clone(), 0).expect("reboot mount");
    assert_eq!(
        rebooted
            .resolve(b"/home/default/desktop/documents")
            .unwrap(),
        documents
    );
    assert_eq!(rebooted.generation(), generation);
    assert_eq!(
        rebooted.resolve(b"/home/default/archive/hello").unwrap(),
        id
    );
    let mut content = [0u8; 4096];
    let n = rebooted.read(id, None, &mut content).unwrap();
    assert_eq!(&content[..n], b"Version 3");
    assert_eq!(rebooted.restore(id, 1).unwrap(), 4);
    drop(rebooted);
    let mut rebooted = ObjectStore::mount(disk.clone(), 0).expect("restore reboot");
    let n = rebooted.read(id, None, &mut content).unwrap();
    assert_eq!(&content[..n], b"Hello Infinity");
    assert_eq!(rebooted.history_count(id), 4);
    assert_eq!(rebooted.metadata(id).unwrap().owner, owner);
    assert_eq!(rebooted.relationship_nth(id, 0).unwrap().target.id, owner);
    rebooted
        .relationship_detach(RelationshipDetachRequest {
            source: ObjectRef { id },
            kind: RelationshipType::GeneratedBy,
            target: ObjectRef { id: owner },
        })
        .unwrap();

    let garbage = rebooted
        .create(b"garbage", ObjectType::Blob, Space::Recovery, b"old")
        .unwrap();
    let before_gc = rebooted.usage_blocks();
    rebooted.remove(garbage).unwrap();
    assert!(rebooted
        .query_nth(
            ObjectQueryRequest {
                kind: None,
                space: Some(Space::Recovery),
                include_tombstones: true
            },
            0
        )
        .is_some());
    let reclaimed = rebooted.collect().unwrap();
    assert!(reclaimed >= 1);
    assert_eq!(rebooted.usage_blocks() + reclaimed, before_gc);

    let committed = rebooted.generation();
    let inactive = if committed & 1 == 1 { BANK_A } else { BANK_B };
    disk.flip(disk.table_sector(inactive,2), 100);
    drop(rebooted);
    let rebooted = ObjectStore::mount(disk.clone(), 0).expect("ignore uncommitted bank");
    assert_eq!(rebooted.generation(), committed);
    drop(rebooted);
    disk.flip(disk.table_sector(inactive,2), 100);

    let newest_root = if committed & 1 == 1 { ROOT_B } else { ROOT_A };
    disk.flip((STORE_RELATIVE_LBA + newest_root) as usize, 24);
    let fallback = ObjectStore::mount(disk.clone(), 0).expect("root fallback");
    assert!(fallback.generation() < committed);
    drop(fallback);
    disk.flip(disk.table_sector(BANK_A,0), 70);
    disk.flip(disk.table_sector(BANK_B,0), 70);
    assert!(matches!(
        ObjectStore::mount(disk.clone(), 0),
        Err(ObjectError::CorruptMetadata)
    ));

    let content_disk = MemoryDisk::new(test_sectors);
    let mut content_store =
        ObjectStore::format(content_disk.clone(), 0, test_sectors as u64, seed).unwrap();
    let content_id = content_store
        .create(
            b"corrupt",
            ObjectType::Text,
            Space::Personal,
            b"verified bytes",
        )
        .unwrap();
    let mut out = [0u8; 4096];
    assert_eq!(content_store.read(content_id, None, &mut out), Ok(14));
    assert_eq!(&out[..14], b"verified bytes");
    // Corrupt the observed content sector, independent of bootstrap allocation.
    let content_lba = content_disk.1.get().expect("content read reached the device");
    content_disk.flip(content_lba as usize, 0);
    assert_eq!(
        content_store.read(content_id, None, &mut out),
        Err(ObjectError::CorruptContent)
    );

    for (offset, label) in [
        (1u64, "allocation"),
        (5, "object"),
        (15, "namespace"),
        (23, "relationship"),
    ] {
        let corrupt = MemoryDisk::new(test_sectors);
        drop(ObjectStore::format(corrupt.clone(), 0, test_sectors as u64, seed).unwrap());
        corrupt.flip(match offset {5=>corrupt.table_sector(BANK_B,0),15=>corrupt.table_sector(BANK_B,48),_ =>(STORE_RELATIVE_LBA+BANK_B+offset)as usize},80);
        assert!(
            matches!(
                ObjectStore::mount(corrupt, 0),
                Err(ObjectError::CorruptMetadata)
            ),
            "{label}"
        );
    }

    let unsupported = MemoryDisk::new(test_sectors);
    drop(ObjectStore::format(unsupported.clone(), 0, test_sectors as u64, seed).unwrap());
    unsupported
        .set_version_and_rechecksum((STORE_RELATIVE_LBA + ROOT_B) as usize, FORMAT_VERSION + 1);
    assert!(matches!(
        ObjectStore::mount(unsupported, 0),
        Err(ObjectError::UnsupportedFormat)
    ));

    for writes in [8usize, 20, 33] {
        let backing = MemoryDisk::new(test_sectors);
        let failing = FailingDisk::new(backing.clone());
        let mut crash = ObjectStore::format(failing.clone(), 0, test_sectors as u64, seed).unwrap();
        let stable = crash
            .create(b"stable", ObjectType::Text, Space::Personal, b"before")
            .unwrap();
        let generation = crash.generation();
        failing.arm(writes);
        assert_eq!(
            crash.write(stable, b"after"),
            Err(ObjectError::TransactionFailed)
        );
        failing.disarm();
        drop(crash);
        let mut recovered = ObjectStore::mount(backing, 0).unwrap();
        let mut data = [0u8; 32];
        let n = recovered.read(stable, None, &mut data).unwrap();
        assert_eq!(&data[..n], b"before");
        assert_eq!(recovered.generation(), generation);
    }
    for writes in [5usize, 25] {
        let backing = MemoryDisk::new(test_sectors);
        let failing = FailingDisk::new(backing.clone());
        let mut crash = ObjectStore::format(failing.clone(), 0, test_sectors as u64, seed).unwrap();
        let stable = crash
            .create(b"stable", ObjectType::Text, Space::Personal, b"before")
            .unwrap();
        let generation = crash.generation();
        failing.arm(writes);
        assert_eq!(
            crash.attach(b"/home/default/documents/crash", stable),
            Err(ObjectError::TransactionFailed)
        );
        failing.disarm();
        drop(crash);
        let recovered = ObjectStore::mount(backing, 0).unwrap();
        assert_eq!(recovered.generation(), generation);
        assert_eq!(
            recovered.resolve(b"/home/default/documents/crash"),
            Err(ObjectError::NamespaceNotFound)
        );
    }

    let policy_disk = MemoryDisk::new(test_sectors);
    let mut policy_store = ObjectStore::format(policy_disk, 0, test_sectors as u64, seed).unwrap();
    let mut denied = ObjectService::new(&mut policy_store, &Deny);
    assert_eq!(
        denied.create(ObjectCreateRequest {
            name: b"blocked",
            kind: ObjectType::Text,
            space: Space::Personal,
            content: b"no"
        }),
        Err(ObjectError::Unauthorized)
    );

    let time_disk = MemoryDisk::new(test_sectors);
    let mut time_store =
        ObjectStore::format(time_disk.clone(), 0, test_sectors as u64, seed).unwrap();
    let configured_time = DateTimeConfiguration {
        year: 2026,
        month: 9,
        day: 4,
        hour: 14,
        minute: 30,
        second: 0,
        time_zone_id: 3,
        utc_offset_minutes: -360,
    };
    time_store
        .install_date_time_configuration(configured_time)
        .expect("install date/time configuration");
    assert_eq!(time_store.date_time_configuration(), Some(configured_time));
    drop(time_store);
    let mut time_rebooted = ObjectStore::mount(time_disk, 0).expect("date/time reboot mount");
    assert_eq!(
        time_rebooted.date_time_configuration(),
        Some(configured_time)
    );

    let editor_disk = MemoryDisk::new(test_sectors);
    let mut editor_store =
        ObjectStore::format(editor_disk.clone(), 0, test_sectors as u64, seed).unwrap();
    let first_document = editor_store
        .create_attached(
            b"first",
            ObjectType::Text,
            Space::Personal,
            b"alpha",
            b"/personal/documents/first",
        )
        .unwrap();
    let second_document = editor_store
        .create_attached(
            b"second",
            ObjectType::Text,
            Space::Personal,
            b"beta",
            b"/personal/documents/second",
        )
        .unwrap();
    assert_ne!(first_document, second_document);
    assert_eq!(
        editor_store
            .namespace_list_nth(b"/personal/documents/", 0)
            .unwrap()
            .object
            .id,
        first_document
    );
    assert_eq!(
        editor_store
            .namespace_list_nth(b"/personal/documents/", 1)
            .unwrap()
            .object
            .id,
        second_document
    );
    assert_eq!(
        editor_store
            .write(first_document, b"alpha revised")
            .unwrap(),
        2
    );
    drop(editor_store);
    let mut editor_rebooted = ObjectStore::mount(editor_disk, 0).unwrap();
    let mut editor_content = [0u8; 32];
    let editor_length = editor_rebooted
        .read(first_document, None, &mut editor_content)
        .unwrap();
    assert_eq!(&editor_content[..editor_length], b"alpha revised");
    assert_eq!(
        editor_rebooted
            .resolve(b"/personal/documents/second")
            .unwrap(),
        second_document
    );

    println!("PASS: native IDs, typed metadata/query, persistent date/time settings, persistent relationships, multi-extent COW, per-Space accounting, conservative GC, namespace identity, reboot/restore, five crash boundaries, format rejection, root/allocation/object/namespace/relationship/content corruption detection");
}

// ------------------------=
// FUNC: namespace_expansion
// DESC: Migrates a full format-6 namespace with cuts at every metadata write, verifies remount identity and bounded overflow rollback.
// ------------------=
fn namespace_expansion() {
    let sectors=STORE_RELATIVE_LBA as usize+32768;
    let disk=MemoryDisk::new(sectors);
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x74;16]).unwrap();
    let id=store.create_attached(b"source",ObjectType::Text,Space::Personal,b"preserve",b"/home/default/source").unwrap();
    let count=store.persistent_namespace_count();
    for i in count..32 {store.attach(format!("/home/default/alias{i}").as_bytes(),id).unwrap();}
    drop(store);
    disk.legacy_fixture(6);
    let baseline=disk.0.borrow().clone();
    for cut in 0..=90 {
        let backing=MemoryDisk(Rc::new(RefCell::new(baseline.clone())),Rc::new(Cell::new(None)));
        let failing=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::mount(failing.clone(),0).unwrap();
        assert_eq!(store.persistent_namespace_count(),32);
        let generation=store.generation();failing.arm(cut);
        let result=store.attach(b"/home/default/expanded",id);failing.disarm();drop(store);
        let mut recovered=ObjectStore::mount(backing,0).unwrap();
        assert_eq!(recovered.resolve(b"/home/default/expanded").is_ok(),result.is_ok());
        assert_eq!(recovered.generation(),generation+u64::from(result.is_ok()));
        let mut bytes=[0;16];let n=recovered.read(id,None,&mut bytes).unwrap();assert_eq!(&bytes[..n],b"preserve");
    }
    let mut store=ObjectStore::mount(disk.clone(),0).unwrap();
    for i in 32..44 {store.attach(format!("/home/default/alias{i}").as_bytes(),id).unwrap();}
    drop(store);
    disk.legacy_fixture(8);
    let mut store=ObjectStore::mount(disk.clone(),0).unwrap();
    assert_eq!(store.persistent_namespace_count(),44);
    for i in 44..storage::object::NAMESPACE_CAPACITY {store.attach(format!("/home/default/alias{i}").as_bytes(),id).unwrap();}
    let generation=store.generation();
    assert_eq!(store.attach(b"/home/default/overflow",id),Err(ObjectError::InsufficientCapacity));
    assert_eq!(store.generation(),generation);drop(store);
    let mut store=ObjectStore::mount(disk,0).unwrap();
    assert_eq!(store.persistent_namespace_count(),storage::object::NAMESPACE_CAPACITY);
    for i in 32..storage::object::NAMESPACE_CAPACITY {assert_eq!(store.resolve(format!("/home/default/alias{i}").as_bytes()).unwrap(),id);}
    let mut bytes=[0;16];let n=store.read(id,None,&mut bytes).unwrap();assert_eq!(&bytes[..n],b"preserve");
}

// ------------------------=
// FUNC: download_transaction
// DESC: Verifies downloaded bytes and MIME ownership survive remount together and failed saves expose no partial path.
// ------------------=
fn download_transaction(sectors:usize) {
    for failure in [None,Some(0),Some(1),Some(20)] {
        let backing=MemoryDisk::new(sectors);
        let disk=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x96;16]).unwrap();
        let generation=store.generation();
        let owner=storage::object::ObjectId([0x42;16]);
        let path=b"/home/default/downloads/fixture.txt";
        assert_eq!(ObjectService::new(&mut store,&Deny).create_download(storage::object::DownloadCreateRequest {
            name:b"fixture.txt",content:b"native download\n",path,media_type:b"text/plain",owner}),Err(ObjectError::Unauthorized));
        assert_eq!(store.generation(),generation);
        if let Some(writes)=failure {disk.arm(writes);}
        let result=store.create_download(b"fixture.txt",b"native download\n",path,b"text/plain",owner);
        disk.disarm();
        if failure.is_some() {
            assert!(result.is_err());
            assert_eq!(store.generation(),generation);
            assert!(store.resolve(path).is_err());
        } else {
            let id=result.unwrap();
            assert_eq!(store.create_download(b"fixture.txt",b"overwrite",path,b"text/plain",owner),Err(ObjectError::NameConflict));
            assert_eq!(store.metadata(id).unwrap().owner,owner);
        }
        drop(store);
        let mut recovered=ObjectStore::mount(backing,0).unwrap();
        if failure.is_some() {assert!(recovered.resolve(path).is_err());continue;}
        let id=recovered.resolve(path).unwrap();
        let mut bytes=[0;64];
        let length=recovered.read(id,None,&mut bytes).unwrap();
        assert_eq!(&bytes[..length],b"native download\n");
        let relationship=recovered.relationship_nth(id,0).unwrap();
        assert_eq!(relationship.kind,RelationshipType::References);
        let length=recovered.read(relationship.target.id,None,&mut bytes).unwrap();
        assert_eq!(&bytes[..length],b"text/plain");
        assert_eq!(recovered.metadata(relationship.target.id).unwrap().owner,owner);
    }
}

// ------------------------=
// FUNC: owned_image_download
// DESC: Verifies a large user-owned image and its folders survive remount without overwriting another download.
// ------------------=
fn owned_image_download(sectors:usize) {
    let disk=MemoryDisk::new(sectors);
    let owner=storage::object::ObjectId([0x42;16]);
    let path=b"/home/42424242424242424242424242424242/downloads/image.png";
    let home=b"/home/42424242424242424242424242424242";
    let folder=b"/home/42424242424242424242424242424242/downloads";
    let content:Vec<u8>=(0..256*1024).map(|n|((n*31+n/251)%256)as u8).collect();
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x97;16]).unwrap();
    let id=store.create_download(b"image.png",&content,path,b"image/png",owner).unwrap();
    assert_eq!(store.create_download(b"image.png",b"replacement",path,b"image/png",owner),Err(ObjectError::NameConflict));
    for name in [home.as_slice(),folder.as_slice()] {
        let metadata=store.metadata(store.resolve(name).unwrap()).unwrap();
        assert_eq!(metadata.owner,owner);
    }
    drop(store);
    let mut store=ObjectStore::mount(disk,0).unwrap();
    assert_eq!(store.resolve(path).unwrap(),id);
    let mut actual=vec![0;content.len()];
    assert_eq!(store.read(id,None,&mut actual).unwrap(),content.len());
    assert_eq!(actual,content);
    assert_eq!(store.metadata(id).unwrap().owner,owner);
    let mime=store.relationship_nth(id,0).unwrap().target.id;
    let mut bytes=[0;32];let n=store.read(mime,None,&mut bytes).unwrap();
    assert_eq!(&bytes[..n],b"image/png");
}

// ------------------------=
// FUNC: private_spatial_checkpoint
// DESC: Exercises fresh-store spatial persistence, alias/copy isolation, replacement and cold remount.
// ------------------=
fn private_spatial_checkpoint(sectors:usize) {
    let disk=MemoryDisk::new(sectors);
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x94;16]).unwrap();
    let checkpoint_path = spatial_path::owner_path([0x11; 16]);
    let path = checkpoint_path.as_slice();
    let id=store.create_attached(b"@spatial-state",ObjectType::Metadata,Space::System,&[7;8192],path).unwrap();
    let mut bytes=[0;8192];
    assert_eq!(store.read(id,None,&mut bytes),Err(ObjectError::Unauthorized));
    assert_eq!(store.write(id,b"replace"),Err(ObjectError::Unauthorized));
    assert_eq!(store.remove(id),Err(ObjectError::Unauthorized));
    assert_eq!(store.copy_attached(id,b"/home/default/leaked"),Err(ObjectError::Unauthorized));
    store.attach(b"/home/default/alias",id).unwrap();
    assert_eq!(store.read(store.resolve(b"/home/default/alias").unwrap(),None,&mut bytes),Err(ObjectError::Unauthorized));
    assert_eq!(store.read_spatial_state(id,&mut bytes),Ok(8192));assert_eq!(bytes,[7;8192]);
    for byte in 8..12 {store.replace_state(id,&[byte;8192]).unwrap();}
    assert_eq!(store.history_count(id),1);
    drop(store);
    let mut mounted=ObjectStore::mount(disk,0).unwrap();
    assert_eq!(mounted.resolve(path),Ok(id));
    assert_eq!(mounted.read_spatial_state(id,&mut bytes),Ok(8192));assert_eq!(bytes,[11;8192]);
    assert_eq!(mounted.read(id,None,&mut bytes),Err(ObjectError::Unauthorized));
}

// ------------------------=
// FUNC: private_browser_favorites
// DESC: Verifies private per-profile native favorites, bounded updates, failed commits and cold object-store remount.
// ------------------=
fn private_browser_favorites(sectors:usize) {
    for fail in [false,true] {
        let backing=MemoryDisk::new(sectors);let disk=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x95;16]).unwrap();
        let path=favorites::owner_path([0x11;16]);let other=favorites::owner_path([0x22;16]);
        let mut state=favorites::Favorites::new();state.add(b"https://example.com/",b"Example Domain").unwrap();
        let id=store.create_attached(b"@browser-favorites",ObjectType::Metadata,Space::System,state.bytes(),&path).unwrap();
        let other_id=store.create_attached(b"@browser-favorites",ObjectType::Metadata,Space::System,favorites::Favorites::new().bytes(),&other).unwrap();
        let mut bytes=[0;favorites::BYTES];
        assert_eq!(store.read(id,None,&mut bytes),Err(ObjectError::Unauthorized));
        assert_eq!(store.write(id,b"replace"),Err(ObjectError::Unauthorized));
        assert_eq!(store.remove(id),Err(ObjectError::Unauthorized));
        assert_eq!(store.copy_attached(id,b"/home/default/leaked"),Err(ObjectError::Unauthorized));
        for _ in 0..70 {store.checkpoint(&path,state.bytes()).unwrap();}assert_eq!(store.history_count(id),1);
        state.add(b"https://example.org/",b"Second page").unwrap();
        if fail {disk.arm(0);}
        let result=store.checkpoint(&path,state.bytes());disk.disarm();assert_eq!(result.is_err(),fail);
        drop(store);let mut mounted=ObjectStore::mount(backing,0).unwrap();
        assert_eq!(mounted.resolve(&path),Ok(id));assert_eq!(mounted.resolve(&other),Ok(other_id));
        let length=mounted.read_browser_favorites(id,&mut bytes).unwrap();
        assert_eq!(favorites::Favorites::decode(&bytes[..length]).unwrap().count(),if fail {1}else{2});
        let length=mounted.read_browser_favorites(other_id,&mut bytes).unwrap();
        assert_eq!(favorites::Favorites::decode(&bytes[..length]).unwrap().count(),0);
    }
}

// ------------------------=
// FUNC: private_font_preferences
// DESC: Verifies private font selection survives remount, write failure rolls back, and repeated changes retain bounded history.
// ------------------=
fn private_font_preferences(sectors:usize) {
    for fail in [false,true] {
        let backing=MemoryDisk::new(sectors);let disk=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x96;16]).unwrap();
        let old=font_preferences::Preferences::new();
        let id=store.create_attached(b"@font-preferences",ObjectType::Metadata,Space::System,&old.encode(),b"/system/fonts/test-user").unwrap();
        let mut bytes=[0;16];
        assert_eq!(store.read(id,None,&mut bytes),Err(ObjectError::Unauthorized));
        assert_eq!(store.write(id,b"replace"),Err(ObjectError::Unauthorized));
        assert_eq!(store.remove(id),Err(ObjectError::Unauthorized));
        assert_eq!(store.copy_attached(id,b"/home/default/leaked"),Err(ObjectError::Unauthorized));
        for _ in 0..70 {store.replace_state(id,&old.encode()).unwrap();}
        assert_eq!(store.history_count(id),1);
        let mut next=old;next.select(1).unwrap();next.remove(3).unwrap();
        if fail {disk.arm(0);}
        let result=store.replace_state(id,&next.encode());disk.disarm();assert_eq!(result.is_err(),fail);
        drop(store);let mut mounted=ObjectStore::mount(backing,0).unwrap();
        let n=mounted.read_font_preferences(id,&mut bytes).unwrap();
        assert_eq!(font_preferences::Preferences::decode(&bytes[..n]).unwrap(),if fail {old}else{next});
    }
}

// ------------------------=
// FUNC: private_editor_preferences
// DESC: Exercises editor checkpoint isolation, bounded versions, write rollback and durable remount.
// ------------------=
fn private_editor_preferences(sectors:usize) {
    for fail in [false,true] {
        let backing=MemoryDisk::new(sectors);let disk=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x97;16]).unwrap();
        let old=[b'I',b'E',b'D',1,0,0,1,0];let next=[b'I',b'E',b'D',1,9,3,5,0];
        let id=store.create_attached(b"@editor-preferences",ObjectType::Metadata,Space::System,&old,b"/system/editor/test-user").unwrap();let mut bytes=[0;8];
        assert_eq!(store.read(id,None,&mut bytes),Err(ObjectError::Unauthorized));
        assert_eq!(store.write(id,&next),Err(ObjectError::Unauthorized));
        assert_eq!(store.remove(id),Err(ObjectError::Unauthorized));
        assert_eq!(store.copy_attached(id,b"/home/default/leaked-editor"),Err(ObjectError::Unauthorized));
        for _ in 0..70 {store.replace_state(id,&old).unwrap();}assert_eq!(store.history_count(id),1);
        if fail {disk.arm(0);}let result=store.replace_state(id,&next);disk.disarm();assert_eq!(result.is_err(),fail);
        drop(store);let mut mounted=ObjectStore::mount(backing,0).unwrap();
        assert_eq!(mounted.read_editor_preferences(id,&mut bytes).unwrap(),8);assert_eq!(bytes,if fail{old}else{next});
    }
}

// ------------------------=
// FUNC: private_generated_app_catalog
// DESC: Exercises real owned app objects, private catalog persistence, remount, failed-write rollback and stale version evidence.
// ------------------=
fn private_generated_app_catalog(sectors:usize){
    use generated_apps::{Registry,Entry,Language,BYTES};
    for fail in [false,true]{
        let backing=MemoryDisk::new(sectors);let disk=FailingDisk::new(backing.clone());
        let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x98;16]).unwrap();
        let owner=storage::object::ObjectId([0x77;16]);let path=b"/home/default/documents/counter.py";
        let source=store.create_owned_attached(b"counter.py",ObjectType::Text,Space::Personal,b"print(1)\n",path,owner).unwrap();
        let old_version=store.current_version(source).unwrap();
        let entry=Entry::new(path,path,source.0,source.0,old_version,old_version,Language::Python).unwrap();
        let mut registry=Registry::new(owner.0);registry.register(owner.0,entry).unwrap();let mut old=[0;BYTES];registry.encode(&mut old).unwrap();
        let catalog=store.create_attached(b"@generated-apps",ObjectType::Metadata,Space::System,&old,b"/system/generated-apps/test-user").unwrap();
        let mut bytes=[0;BYTES];assert_eq!(store.read(catalog,None,&mut bytes),Err(ObjectError::Unauthorized));
        assert_eq!(store.write(catalog,&old),Err(ObjectError::Unauthorized));assert_eq!(store.remove(catalog),Err(ObjectError::Unauthorized));
        assert_eq!(store.copy_attached(catalog,b"/home/default/leaked-apps"),Err(ObjectError::Unauthorized));
        let version=store.write(source,b"print(2)\n").unwrap();assert_ne!(version,entry.source_version);
        let next=Entry{source_version:version,artifact_version:version,..entry};registry.register(owner.0,next).unwrap();let mut updated=[0;BYTES];registry.encode(&mut updated).unwrap();
        if fail{disk.arm(0);}let result=store.replace_state(catalog,&updated);disk.disarm();assert_eq!(result.is_err(),fail);
        drop(store);let mut mounted=ObjectStore::mount(backing,0).unwrap();
        let length=mounted.read_generated_apps(catalog,&mut bytes).unwrap();assert_eq!(length,BYTES);
        let entry=Registry::decode(owner.0,&bytes).unwrap().find(owner.0,b"counter").unwrap();
        assert_eq!(entry.source_id,mounted.resolve(path).unwrap().0);assert_eq!(mounted.metadata(source).unwrap().owner,owner);
        assert_eq!(entry.source_version,if fail{old_version}else{version});
        assert_eq!(mounted.current_version(source).unwrap(),version);
    }
}

// ------------------------=
// FUNC: private_browser_settings
// DESC: Verifies preferences upgrade the existing browser object even with every namespace slot occupied.
// ------------------=
fn private_browser_settings(sectors:usize) {
    let disk=MemoryDisk::new(sectors);
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x96;16]).unwrap();
    let path=b"/system/web/test/favorites";let mut state=favorites::Favorites::new();
    state.add(b"https://example.com/",b"Example").unwrap();
    let id=store.create_attached(b"@browser-favorites",ObjectType::Metadata,Space::System,state.bytes(),path).unwrap();
    let mut filled=false;
    for n in 0..storage::object::NAMESPACE_CAPACITY {let alias=format!("/reserved/{n}");
        match store.attach(alias.as_bytes(),id) {Ok(())=>{},Err(ObjectError::InsufficientCapacity)=>{filled=true;break;},Err(e)=>panic!("{e:?}")}
    }
    assert!(filled);
    state.set_preferences(2,false).unwrap();let saved=state.bytes();
    let mut out=[0;favorites::BYTES];
    assert_eq!(store.read(id,None,&mut out),Err(ObjectError::Unauthorized));
    assert_eq!(store.write(id,saved),Err(ObjectError::Unauthorized));
    assert_eq!(store.remove(id),Err(ObjectError::Unauthorized));
    assert_eq!(store.copy_attached(id,b"/home/default/leaked-settings"),Err(ObjectError::Unauthorized));
    store.checkpoint(path,saved).unwrap();drop(store);
    let mut mounted=ObjectStore::mount(disk,0).unwrap();
    let n=mounted.read_browser_favorites(id,&mut out).unwrap();let mut restored=favorites::Favorites::decode(&out[..n]).unwrap();
    assert_eq!(restored.preferences(),(2,false));assert_eq!(restored.get(0),state.get(0));
    restored.remove(0).unwrap();assert_eq!(restored.preferences(),(2,false));
}

// ------------------------=
// FUNC: legacy_store_mount
// DESC: Verifies reads and durable mutations at the historical store offset without migrating or overwriting it.
// ------------------=
fn legacy_store_mount(sectors: usize) {
    let disk = MemoryDisk::new(sectors);
    drop(ObjectStore::format(disk.clone(), 0, sectors as u64, [0x42; 16]).unwrap());
    let old = storage::layout::LEGACY_STORE_RELATIVE_LBA as usize;
    let new = STORE_RELATIVE_LBA as usize;
    {
        let mut data = disk.0.borrow_mut();
        data.copy_within(new..sectors, old);
        data[new..].fill([0; 512]);
    }
    let mut store = ObjectStore::mount(disk.clone(), 0).unwrap();
    assert!(store.runtime_bootstrap_valid());
    let documents = store.resolve(b"/home/default/documents").unwrap();
    store.attach(b"/home/default/legacy-link", documents).unwrap();
    drop(store);
    let mounted = ObjectStore::mount(disk.clone(), 0).unwrap();
    assert_eq!(mounted.resolve(b"/home/default/legacy-link").unwrap(), documents);
    assert_eq!(disk.0.borrow()[new], [0; 512]);
}

// ------------------------=
// FUNC: large_kernel_store_mount
// DESC: Verifies the expanded location persists ordinary objects without touching the historical kernel/store area.
// ------------------=
fn large_kernel_store_mount() {
    for offset in [storage::layout::LARGE_STORE_RELATIVE_LBA, storage::layout::BROWSER_STORE_RELATIVE_LBA,
                   storage::layout::EXTENDED_STORE_RELATIVE_LBA] {
    let sectors = offset + 32_768;
    let disk = SparseDisk { sectors, bytes: Rc::new(RefCell::new(std::collections::BTreeMap::new())) };
    let protected = [storage::layout::LEGACY_STORE_RELATIVE_LBA, STORE_RELATIVE_LBA,
        storage::layout::LARGE_STORE_RELATIVE_LBA, storage::layout::BROWSER_STORE_RELATIVE_LBA, offset - 1];
    for sector in protected.into_iter().filter(|sector| *sector < offset) {
        disk.bytes.borrow_mut().insert(sector, [0xa5; 512]);
    }
    let mut store = ObjectStore::format_with_progress_at(disk.clone(), 0, sectors, [0x71; 16],
        offset, &mut |_, _| {}).unwrap();
    let documents = store.resolve(b"/home/default/documents").unwrap();
    store.attach(b"/home/default/large-kernel-link", documents).unwrap();
    drop(store);
    let mut mounted = ObjectStore::mount(disk.clone(), 0).unwrap();
    assert!(mounted.runtime_bootstrap_valid());
    assert_eq!(mounted.resolve(b"/home/default/large-kernel-link").unwrap(), documents);
    for sector in protected.into_iter().filter(|sector| *sector < offset) {
        assert_eq!(disk.bytes.borrow().get(&sector), Some(&[0xa5; 512]));
    }
    }
}

// ------------------------=
// FUNC: checkpoint_replacement
// DESC: Verifies saturated checkpoint replacement, retained user history, and interrupted-write recovery.
// ------------------=
fn checkpoint_replacement(sectors: usize) {
    for failure in [None, Some(0usize), Some(8), Some(20), Some(33)] {
        let backing = MemoryDisk::new(sectors);
        let disk = FailingDisk::new(backing.clone());
        let mut store = ObjectStore::format(disk.clone(), 0, sectors as u64, [0x42; 16]).unwrap();
        let user = store.create(b"user", ObjectType::Text, Space::Personal, b"original").unwrap();
        store.write(user, b"edited").unwrap();
        let state = store.resolve(b"/system/security/nodes/state").unwrap();
        // Reproduce the installed failure through the existing versioned API.
        while store.write(state, b"before").is_ok() {}
        assert_eq!(store.write(state, b"after"), Err(ObjectError::InsufficientCapacity));
        let generation = store.generation();
        if let Some(writes) = failure { disk.arm(writes); }
        let result = store.replace_state(state, b"after");
        disk.disarm();
        if failure.is_some() {
            assert_eq!(result, Err(ObjectError::TransactionFailed));
            assert_eq!(store.generation(), generation);
        } else {
            result.unwrap();
            for _ in 0..64 { store.replace_state(state, b"after").unwrap(); }
            assert_eq!(store.history_count(state), 1);
        }
        drop(store);
        let mut recovered = ObjectStore::mount(backing, 0).unwrap();
        let mut data = [0u8; 32];
        let length = recovered.read(state, None, &mut data).unwrap();
        assert_eq!(&data[..length], if failure.is_some() { &b"before"[..] } else { &b"after"[..] });
        assert_eq!(recovered.history_count(user), 2);
        let length = recovered.read(user, Some(1), &mut data).unwrap();
        assert_eq!(&data[..length], b"original");
        recovered.replace_state(state, b"retry").unwrap();
        let length = recovered.read(state, None, &mut data).unwrap();
        assert_eq!(&data[..length], b"retry");
    }
}

// ------------------------=
// FUNC: audio_pipeline_logs
// DESC: Verifies fresh-store log namespaces, bounded rotation history, remount persistence and atomic recovery after a failed diagnostic write.
// ------------------=
fn audio_pipeline_logs() {
    let sectors=STORE_RELATIVE_LBA as usize+32_768;
    let backing=MemoryDisk::new(sectors);
    let disk=FailingDisk::new(backing.clone());
    let mut store=ObjectStore::format(disk.clone(),0,sectors as u64,[0x74;16]).unwrap();
    for pass in 0..64u8 {store.audio_pipeline_log_commit(pass%16,&[pass;1024]).unwrap();}
    assert_eq!(store.metadata(store.resolve(b"/Logs").unwrap()).unwrap().kind,ObjectType::NamespaceNode);
    assert_eq!(store.metadata(store.resolve(b"/Logs/ai.audiopipeline").unwrap()).unwrap().kind,ObjectType::NamespaceNode);
    assert_eq!(store.audio_pipeline_log_commit(16,b"invalid"),Err(ObjectError::InsufficientCapacity));
    assert_eq!(store.audio_pipeline_log_commit(0,&[0;16385]),Err(ObjectError::InsufficientCapacity));
    disk.arm(0);assert_eq!(store.audio_pipeline_log_commit(0,b"lost"),Err(ObjectError::TransactionFailed));disk.disarm();drop(store);
    let mut recovered=ObjectStore::mount(backing,0).unwrap();
    for slot in 0..16u8 {
        let mut path=*b"/Logs/ai.audiopipeline/pipeline-00.log";let at=path.len()-6;
        path[at]=b'0'+slot/10;path[at+1]=b'0'+slot%10;
        let id=recovered.resolve(&path).unwrap();let mut data=[0;1024];
        assert_eq!(recovered.read(id,None,&mut data).unwrap(),1024);
        assert_eq!(data,[48+slot;1024]);assert_eq!(recovered.history_count(id),1);
    }
    recovered.audio_pipeline_log_commit(0,b"recovered").unwrap();
}
